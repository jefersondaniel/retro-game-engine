//! The game a command works on: which Cargo package, where its content is,
//! and its `[package.metadata.rge]` settings (ADR 0103).
//!
//! [`Project::load`] reads `cargo metadata --no-deps` for the manifest the
//! person named (or the one Cargo finds from the current directory) and
//! selects one workspace member with [`select`]: `-p`, else the member whose
//! folder holds the current directory, else the only member that depends on
//! `rge-engine`. Every later Cargo run names that member's manifest and
//! package, so a command never builds something else than it described.
//!
//! The content root is the selected package's folder unless its metadata sets
//! `content-root`: the same folder `cargo run --features native` reads from
//! when started there. Asset directories are relative to the content root and
//! are checked by [`content_relative`]; staging them belongs to `assets.rs`.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use anyhow::{bail, Context, Result};
use cargo_metadata::{DependencyKind, MetadataCommand, Package, PackageId, TargetKind};
use serde::Deserialize;

use crate::android::settings::AndroidSettings;
use crate::ios::settings::IosSettings;

/// The facade crate a game depends on; members that depend on it are games.
pub(crate) const ENGINE_PACKAGE: &str = "rge-engine";

/// The asset directory used when a game's metadata names none and the
/// folder exists, as Bevy and LÖVE projects keep theirs.
const DEFAULT_ASSET_DIR: &str = "assets";

/// The folder of the content that Android and iOS reserve for `app://`
/// files (ADR 0074), so no asset directory may claim it.
pub(crate) const APP_FOLDER: &str = "app";

/// How the person chose the game: `--manifest-path` and `-p`.
#[derive(Debug, Default, Clone)]
pub(crate) struct PackageChoice {
    pub(crate) manifest_path: Option<PathBuf>,
    pub(crate) package: Option<String>,
}

/// `[package.metadata.rge]`. Paths are strings so that a manifest written on
/// one system reads the same on another; `/` separates folders.
#[derive(Debug, Default, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub(crate) struct Settings {
    /// The directory asset paths are relative to, relative to the manifest's
    /// folder. Default: the manifest's folder.
    pub(crate) content_root: Option<String>,
    /// Content-root-relative directories to bundle. Default: `assets`, when
    /// it exists.
    pub(crate) assets: Option<Vec<String>>,
    /// The folder of `app://` files, relative to the manifest's folder.
    pub(crate) app_dir: Option<String>,
    /// `[package.metadata.rge.android]`, read by `cargo rge apk`.
    pub(crate) android: Option<AndroidSettings>,
    /// `[package.metadata.rge.ios]`, read by `cargo rge ios`.
    pub(crate) ios: Option<IosSettings>,
    /// `[package.metadata.rge.vita]`, read by `scripts/vita/settings.py` in the
    /// engine's repository: known here only so that it is no typo (ADR 0106).
    pub(crate) vita: Option<serde_json::Value>,
    /// Keys this version does not know, reported once so a typo is visible.
    #[serde(flatten)]
    pub(crate) unknown: BTreeMap<String, serde_json::Value>,
}

impl Settings {
    /// The settings in a package's `metadata` value (`null` when the
    /// manifest has no `[package.metadata]`).
    pub(crate) fn from_package_metadata(metadata: &serde_json::Value) -> Result<Self> {
        match metadata.get("rge") {
            None | Some(serde_json::Value::Null) => Ok(Self::default()),
            Some(value) => Settings::deserialize(value)
                .context("reading [package.metadata.rge] in the game's Cargo.toml"),
        }
    }
}

/// The selected game package.
#[derive(Debug, Clone)]
pub(crate) struct Project {
    pub(crate) name: String,
    /// The package version, as Cargo.toml writes it.
    pub(crate) version: String,
    pub(crate) id: PackageId,
    pub(crate) manifest_path: PathBuf,
    pub(crate) manifest_dir: PathBuf,
    /// Absolute and canonical.
    pub(crate) content_root: PathBuf,
    /// Cargo's target directory (honours `CARGO_TARGET_DIR` and config).
    pub(crate) target_dir: PathBuf,
    pub(crate) settings: Settings,
    /// The names of the package's `[[bin]]` targets, sorted.
    pub(crate) bins: Vec<String>,
    /// `default-run` in `[package]`.
    pub(crate) default_run: Option<String>,
}

impl Project {
    /// Reads Cargo's metadata and selects the game.
    pub(crate) fn load(choice: &PackageChoice) -> Result<Self> {
        let mut command = MetadataCommand::new();
        command.no_deps();
        if let Some(path) = &choice.manifest_path {
            command.manifest_path(path);
        }
        let metadata = command.exec().context("running `cargo metadata`")?;
        let members: Vec<&Package> = metadata.workspace_packages();
        let cwd = std::env::current_dir()
            .and_then(dunce::canonicalize)
            .context("reading the current directory")?;
        let dirs: Vec<PathBuf> = members
            .iter()
            .map(|package| canonical_or_given(manifest_dir(package.manifest_path.as_std_path())))
            .collect();
        let candidates: Vec<Candidate<'_>> = members
            .iter()
            .zip(&dirs)
            .map(|(package, dir)| Candidate {
                name: package.name.as_str(),
                manifest_dir: dir,
                uses_engine: depends_on_engine(package),
            })
            .collect();
        // A manifest named on the command line chooses its own package, from
        // wherever the command runs.
        let named_dir = choice
            .manifest_path
            .as_deref()
            .map(|path| canonical_or_given(manifest_dir(path)));
        let chosen = select(
            &candidates,
            choice.package.as_deref(),
            named_dir.as_deref(),
            &cwd,
        )?;
        let package = members[chosen];
        let settings = Settings::from_package_metadata(&package.metadata)?;
        for key in settings.unknown.keys() {
            eprintln!(
                "warning: ignoring unknown key `{key}` in [package.metadata.rge] of {}",
                package.name
            );
        }
        for key in settings
            .android
            .iter()
            .flat_map(|android| android.unknown.keys())
        {
            eprintln!(
                "warning: ignoring unknown key `{key}` in [package.metadata.rge.android] of {}",
                package.name
            );
        }
        for key in settings.ios.iter().flat_map(|ios| ios.unknown.keys()) {
            eprintln!(
                "warning: ignoring unknown key `{key}` in [package.metadata.rge.ios] of {}",
                package.name
            );
        }
        let manifest_dir = dirs[chosen].clone();
        let content_root = resolve_content_root(&manifest_dir, settings.content_root.as_deref())?;
        let mut bins: Vec<String> = package
            .targets
            .iter()
            .filter(|target| target.kind.contains(&TargetKind::Bin))
            .map(|target| target.name.clone())
            .collect();
        bins.sort_unstable();
        Ok(Self {
            name: package.name.to_string(),
            version: package.version.to_string(),
            id: package.id.clone(),
            manifest_path: package.manifest_path.clone().into_std_path_buf(),
            manifest_dir,
            content_root,
            target_dir: metadata.target_directory.clone().into_std_path_buf(),
            settings,
            bins,
            default_run: package.default_run.clone(),
        })
    }

    /// The asset directories to bundle: `overrides` (`--assets`) when any,
    /// else the metadata's `assets`, else `assets` when it exists. Each is
    /// checked and must be a directory under the content root.
    pub(crate) fn asset_dirs(&self, overrides: &[String]) -> Result<Vec<AssetDir>> {
        let listed: Vec<String> = if !overrides.is_empty() {
            overrides.to_vec()
        } else if let Some(assets) = &self.settings.assets {
            assets.clone()
        } else if self.content_root.join(DEFAULT_ASSET_DIR).is_dir() {
            vec![DEFAULT_ASSET_DIR.to_string()]
        } else {
            Vec::new()
        };
        asset_dirs_under(&self.content_root, &listed)
    }

    /// The folder default discovery would bundle (`<content root>/assets`)
    /// when neither `--assets` nor the metadata lists folders, whether or
    /// not it exists yet: an export written inside it would turn into an
    /// input on the next run.
    pub(crate) fn default_asset_path(&self, overrides: &[String]) -> Option<PathBuf> {
        (overrides.is_empty() && self.settings.assets.is_none())
            .then(|| self.content_root.join(DEFAULT_ASSET_DIR))
    }

    /// The binary to package as the app's executable: `bin` (`--bin`) when
    /// given, else the package's `default-run`, else its only `[[bin]]`.
    pub(crate) fn executable(&self, bin: Option<&str>) -> Result<String> {
        choose_bin(&self.name, &self.bins, self.default_run.as_deref(), bin)
    }

    /// The `app://` folder, when the metadata names one.
    pub(crate) fn app_dir(&self) -> Result<Option<PathBuf>> {
        let Some(dir) = &self.settings.app_dir else {
            return Ok(None);
        };
        let relative = content_relative(dir, "app-dir")?;
        let path = self.manifest_dir.join(&relative);
        if !path.is_dir() {
            bail!(
                "app-dir {dir:?} in [package.metadata.rge] is not a directory under {}",
                self.manifest_dir.display()
            );
        }
        Ok(Some(path))
    }
}

/// See [`Project::executable`].
fn choose_bin(
    package: &str,
    bins: &[String],
    default_run: Option<&str>,
    bin: Option<&str>,
) -> Result<String> {
    let listed = || bins.join(", ");
    if let Some(name) = bin.or(default_run) {
        if !bins.iter().any(|candidate| candidate == name) {
            bail!(
                "{package} has no binary named {name:?}; binaries: {}",
                if bins.is_empty() {
                    "none".to_string()
                } else {
                    listed()
                }
            );
        }
        return Ok(name.to_string());
    }
    match bins {
        [only] => Ok(only.clone()),
        [] => bail!(
            "{package} has no binary; add src/main.rs with `engine::run!(MyGame);`, which the app runs"
        ),
        _ => bail!(
            "{package} has several binaries ({}); pass --bin, or set default-run in [package]",
            listed()
        ),
    }
}

/// One asset directory: where it is, and the path it keeps in a bundle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct AssetDir {
    /// Content-root-relative, `/`-separated, without `.` or trailing `/`.
    pub(crate) relative: String,
    pub(crate) source: PathBuf,
}

/// Checks `listed` against `content_root`. A directory inside another listed
/// one is already bundled with it, so it is dropped.
pub(crate) fn asset_dirs_under(content_root: &Path, listed: &[String]) -> Result<Vec<AssetDir>> {
    let mut dirs: Vec<AssetDir> = Vec::new();
    for entry in listed {
        let relative = content_relative(entry, "asset directory")?;
        // Case-insensitive: on such a volume `App/` would be the app folder.
        if relative
            .split('/')
            .next()
            .is_some_and(|top| top.eq_ignore_ascii_case(APP_FOLDER))
        {
            bail!(
                "asset directory {entry:?}: `{APP_FOLDER}/` is reserved for app:// files; set app-dir in [package.metadata.rge] instead"
            );
        }
        let source = content_root.join(&relative);
        if !source.is_dir() {
            bail!(
                "asset directory {entry:?} is not a directory under the content root {}",
                content_root.display()
            );
        }
        dirs.push(AssetDir { relative, source });
    }
    dirs.sort_by(|a, b| a.relative.cmp(&b.relative));
    dirs.dedup_by(|later, earlier| later.relative == earlier.relative);
    let outermost = dirs
        .iter()
        .filter(|dir| {
            !dirs.iter().any(|other| {
                other.relative != dir.relative && contains(&other.relative, &dir.relative)
            })
        })
        .cloned()
        .collect();
    Ok(outermost)
}

/// Whether `/`-separated `inner` is `outer` or below it.
fn contains(outer: &str, inner: &str) -> bool {
    inner == outer
        || inner
            .strip_prefix(outer)
            .is_some_and(|rest| rest.starts_with('/'))
}

/// `path` as a relative, `/`-separated path without `.` components, or an
/// error naming `what`. Absolute paths and `..` are refused: a bundle keeps
/// the path, so it must stay inside the root it is relative to.
pub(crate) fn content_relative(path: &str, what: &str) -> Result<String> {
    let trimmed = path.trim_end_matches(['/', '\\']);
    let as_path = Path::new(trimmed);
    if trimmed.starts_with(['/', '\\'])
        || as_path.is_absolute()
        || as_path.has_root()
        || matches!(as_path.components().next(), Some(Component::Prefix(_)))
    {
        bail!("{what} {path:?} must be a relative path");
    }
    let mut parts = Vec::new();
    for part in trimmed.split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => bail!("{what} {path:?} may not contain `..`"),
            part => parts.push(part),
        }
    }
    if parts.is_empty() {
        bail!("{what} {path:?} must name a folder below the root, not the root itself");
    }
    Ok(parts.join("/"))
}

/// The content root: the manifest's folder, or `content_root` relative to
/// it. Unlike asset directories it may climb with `..`: the repository's
/// examples point it at the workspace root.
pub(crate) fn resolve_content_root(
    manifest_dir: &Path,
    content_root: Option<&str>,
) -> Result<PathBuf> {
    let Some(content_root) = content_root else {
        return dunce::canonicalize(manifest_dir)
            .with_context(|| format!("reading {}", manifest_dir.display()));
    };
    let as_path = Path::new(content_root);
    if as_path.is_absolute() || as_path.has_root() {
        bail!("content-root {content_root:?} in [package.metadata.rge] must be relative to the manifest's folder");
    }
    let root = manifest_dir.join(as_path);
    dunce::canonicalize(&root).with_context(|| {
        format!(
            "content-root {content_root:?} in [package.metadata.rge]: {} is not a directory",
            root.display()
        )
    })
}

/// A workspace member as [`select`] sees it.
#[derive(Debug, Clone)]
pub(crate) struct Candidate<'a> {
    pub(crate) name: &'a str,
    /// Canonical, so it compares with the canonical current directory.
    pub(crate) manifest_dir: &'a Path,
    pub(crate) uses_engine: bool,
}

/// The index of the member a command works on: the one named by `package`;
/// else the member whose manifest `--manifest-path` named (`named_dir` is
/// that manifest's canonical folder); else, for a virtual manifest or none,
/// the innermost member whose folder holds `cwd`; else the only member that
/// depends on `rge-engine`.
pub(crate) fn select(
    candidates: &[Candidate<'_>],
    package: Option<&str>,
    named_dir: Option<&Path>,
    cwd: &Path,
) -> Result<usize> {
    if let Some(name) = package {
        return candidates
            .iter()
            .position(|candidate| candidate.name == name)
            .with_context(|| {
                format!(
                    "no workspace member is named {name:?}; members: {}",
                    names(candidates.iter())
                )
            });
    }
    if let Some(named_dir) = named_dir {
        if let Some(index) = candidates
            .iter()
            .position(|candidate| candidate.manifest_dir == named_dir)
        {
            return Ok(index);
        }
    }
    let enclosing = candidates
        .iter()
        .enumerate()
        .filter(|(_, candidate)| cwd.starts_with(candidate.manifest_dir))
        .max_by_key(|(_, candidate)| candidate.manifest_dir.components().count());
    if let Some((index, _)) = enclosing {
        return Ok(index);
    }
    let games: Vec<usize> = (0..candidates.len())
        .filter(|&index| candidates[index].uses_engine)
        .collect();
    match games.as_slice() {
        [only] => Ok(*only),
        [] => bail!(
            "no workspace member depends on {ENGINE_PACKAGE}; pass -p with one of: {}",
            names(candidates.iter())
        ),
        _ => bail!(
            "several workspace members depend on {ENGINE_PACKAGE}; pass -p with one of: {}",
            names(games.iter().map(|&index| &candidates[index]))
        ),
    }
}

fn names<'a>(candidates: impl Iterator<Item = &'a Candidate<'a>>) -> String {
    let mut names: Vec<&str> = candidates.map(|candidate| candidate.name).collect();
    names.sort_unstable();
    names.join(", ")
}

fn depends_on_engine(package: &Package) -> bool {
    package.dependencies.iter().any(|dependency| {
        dependency.name == ENGINE_PACKAGE && dependency.kind == DependencyKind::Normal
    })
}

/// The folder of a manifest; `.` for a bare `Cargo.toml`.
fn manifest_dir(manifest_path: &Path) -> PathBuf {
    match manifest_path.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn canonical_or_given(path: PathBuf) -> PathBuf {
    dunce::canonicalize(&path).unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    fn candidate<'a>(name: &'a str, dir: &'a Path, uses_engine: bool) -> Candidate<'a> {
        Candidate {
            name,
            manifest_dir: dir,
            uses_engine,
        }
    }

    #[test]
    fn a_standalone_game_is_selected_from_anywhere() {
        let dir = PathBuf::from("/work/my-game");
        let members = [candidate("my-game", &dir, true)];
        assert_eq!(
            select(&members, None, None, Path::new("/elsewhere")).unwrap(),
            0
        );
        assert_eq!(
            select(&members, None, None, Path::new("/work/my-game/src")).unwrap(),
            0
        );
    }

    #[test]
    fn the_member_holding_the_current_directory_wins() {
        let root = PathBuf::from("/work");
        let a = PathBuf::from("/work/games/a");
        let b = PathBuf::from("/work/games/b");
        let members = [
            candidate("root", &root, true),
            candidate("a", &a, true),
            candidate("b", &b, true),
        ];
        assert_eq!(
            select(&members, None, None, Path::new("/work/games/b/src")).unwrap(),
            2
        );
        assert_eq!(
            select(&members, None, None, Path::new("/work/games")).unwrap(),
            0
        );
        // A folder that only shares a name prefix is not inside it.
        let ab = PathBuf::from("/work/games/ab");
        let members = [candidate("a", &a, true), candidate("ab", &ab, true)];
        assert_eq!(
            select(&members, None, None, Path::new("/work/games/ab")).unwrap(),
            1
        );
    }

    #[test]
    fn a_named_member_manifest_wins_over_the_current_directory() {
        let root = PathBuf::from("/work");
        let a = PathBuf::from("/work/games/a");
        let b = PathBuf::from("/work/games/b");
        let members = [candidate("a", &a, true), candidate("b", &b, true)];
        // From inside a, `--manifest-path ../b/Cargo.toml` is b.
        let inside_a = Path::new("/work/games/a/src");
        assert_eq!(select(&members, None, Some(&b), inside_a).unwrap(), 1);
        // `-p` still wins, and a virtual manifest falls back to the cwd.
        assert_eq!(select(&members, Some("a"), Some(&b), inside_a).unwrap(), 0);
        assert_eq!(select(&members, None, Some(&root), inside_a).unwrap(), 0);
    }

    #[test]
    fn the_only_game_member_is_chosen_from_a_virtual_root() {
        let game = PathBuf::from("/work/game");
        let tool = PathBuf::from("/work/tool");
        let members = [
            candidate("tool", &tool, false),
            candidate("game", &game, true),
        ];
        assert_eq!(select(&members, None, None, Path::new("/work")).unwrap(), 1);
    }

    #[test]
    fn several_games_ask_for_a_package_and_list_them() {
        let a = PathBuf::from("/work/a");
        let b = PathBuf::from("/work/b");
        let tool = PathBuf::from("/work/tool");
        let members = [
            candidate("b", &b, true),
            candidate("tool", &tool, false),
            candidate("a", &a, true),
        ];
        let error = select(&members, None, None, Path::new("/work"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("pass -p with one of: a, b"), "{error}");
        assert_eq!(
            select(&members, Some("a"), None, Path::new("/work")).unwrap(),
            2
        );
        let error = select(&members, Some("c"), None, Path::new("/work"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("members: a, b, tool"), "{error}");
    }

    #[test]
    fn no_game_member_is_an_error() {
        let tool = PathBuf::from("/work/tool");
        let members = [candidate("tool", &tool, false)];
        let error = select(&members, None, None, Path::new("/work"))
            .unwrap_err()
            .to_string();
        assert!(error.contains("depends on rge-engine"), "{error}");
    }

    #[test]
    fn relative_paths_are_normalized_and_escapes_refused() {
        assert_eq!(content_relative("assets", "x").unwrap(), "assets");
        assert_eq!(
            content_relative("./examples/assets/", "x").unwrap(),
            "examples/assets"
        );
        assert_eq!(content_relative("a\\b", "x").unwrap(), "a/b");
        assert!(content_relative("/abs", "x").is_err());
        assert!(content_relative("\\abs", "x").is_err());
        assert!(content_relative("a/../b", "x").is_err());
        assert!(content_relative("..", "x").is_err());
        assert!(content_relative(".", "x").is_err());
        assert!(content_relative("", "x").is_err());
        #[cfg(windows)]
        assert!(content_relative("C:\\abs", "x").is_err());
    }

    #[test]
    fn settings_read_known_keys_and_keep_unknown_ones() {
        let metadata = serde_json::json!({
            "rge": {
                "content-root": "../..",
                "assets": ["examples/assets"],
                "app-dir": "app-files",
                "android": { "app-id": "x" },
                "ios": { "bundle-id": "dev.example.game" },
                "vita": { "icon": "vita-icon.png" }
            },
            "example": { "name": "Other tool's table" }
        });
        let settings = Settings::from_package_metadata(&metadata).unwrap();
        assert_eq!(settings.content_root.as_deref(), Some("../.."));
        assert_eq!(settings.assets, Some(vec!["examples/assets".to_string()]));
        assert_eq!(settings.app_dir.as_deref(), Some("app-files"));
        assert_eq!(
            settings
                .android
                .as_ref()
                .and_then(|android| android.app_id.as_deref()),
            Some("x")
        );
        assert_eq!(
            settings
                .ios
                .as_ref()
                .and_then(|ios| ios.bundle_id.as_deref()),
            Some("dev.example.game")
        );
        assert!(settings.unknown.is_empty());
        assert_eq!(
            Settings::from_package_metadata(&serde_json::Value::Null).unwrap(),
            Settings::default()
        );
        let wrong = serde_json::json!({ "rge": { "assets": "assets" } });
        assert!(Settings::from_package_metadata(&wrong).is_err());
    }

    #[test]
    fn content_root_defaults_to_the_manifest_folder_and_can_be_moved() {
        let dir = TestDir::new("content-root");
        let member = dir.path().join("games/a");
        std::fs::create_dir_all(&member).unwrap();
        let canonical_member = dunce::canonicalize(&member).unwrap();
        assert_eq!(
            resolve_content_root(&member, None).unwrap(),
            canonical_member
        );
        assert_eq!(
            resolve_content_root(&member, Some("../..")).unwrap(),
            dunce::canonicalize(dir.path()).unwrap()
        );
        assert!(resolve_content_root(&member, Some("missing")).is_err());
        assert!(resolve_content_root(&member, Some("/")).is_err());
    }

    #[test]
    fn default_assets_are_reserved_only_when_discovery_applies() {
        let mut project = Project {
            name: "game".into(),
            version: "0.1.0".into(),
            id: cargo_metadata::PackageId {
                repr: "game".into(),
            },
            manifest_path: PathBuf::from("/w/game/Cargo.toml"),
            manifest_dir: PathBuf::from("/w/game"),
            content_root: PathBuf::from("/w/game"),
            target_dir: PathBuf::from("/w/target"),
            settings: Settings::default(),
            bins: Vec::new(),
            default_run: None,
        };
        // No assets/ folder needed: it is reserved before it exists.
        assert_eq!(
            project.default_asset_path(&[]),
            Some(PathBuf::from("/w/game/assets"))
        );
        assert_eq!(project.default_asset_path(&["art".into()]), None);
        project.settings.assets = Some(vec!["art".into()]);
        assert_eq!(project.default_asset_path(&[]), None);
    }

    #[test]
    fn the_executable_is_the_named_the_default_or_the_only_binary() {
        let one = ["game".to_string()];
        let several = ["editor".to_string(), "game".to_string()];
        assert_eq!(choose_bin("p", &one, None, None).unwrap(), "game");
        assert_eq!(
            choose_bin("p", &several, None, Some("editor")).unwrap(),
            "editor"
        );
        assert_eq!(
            choose_bin("p", &several, Some("game"), None).unwrap(),
            "game"
        );
        // --bin wins over default-run.
        assert_eq!(
            choose_bin("p", &several, Some("game"), Some("editor")).unwrap(),
            "editor"
        );
        let error = choose_bin("p", &several, None, None)
            .unwrap_err()
            .to_string();
        assert!(
            error.contains("pass --bin") && error.contains("editor, game"),
            "{error}"
        );
        let error = choose_bin("p", &[], None, None).unwrap_err().to_string();
        assert!(error.contains("no binary"), "{error}");
        let error = choose_bin("p", &one, Some("tool"), None)
            .unwrap_err()
            .to_string();
        assert!(error.contains("no binary named \"tool\""), "{error}");
    }

    #[test]
    fn asset_dirs_must_exist_and_nested_ones_are_merged() {
        let dir = TestDir::new("asset-dirs");
        for folder in ["assets/sprites", "music", "app"] {
            std::fs::create_dir_all(dir.path().join(folder)).unwrap();
        }
        std::fs::create_dir_all(dir.path().join("assets-x")).unwrap();
        let listed = ["music/", "assets/sprites", "assets-x", "assets", "music"].map(String::from);
        let dirs = asset_dirs_under(dir.path(), &listed).unwrap();
        let relative: Vec<&str> = dirs.iter().map(|dir| dir.relative.as_str()).collect();
        assert_eq!(relative, ["assets", "assets-x", "music"]);
        assert!(asset_dirs_under(dir.path(), &["missing".to_string()]).is_err());
        assert!(asset_dirs_under(dir.path(), &["../x".to_string()]).is_err());
        let error = asset_dirs_under(dir.path(), &["app".to_string()]).unwrap_err();
        assert!(error.to_string().contains("reserved"), "{error}");
        std::fs::create_dir_all(dir.path().join("App/x")).unwrap();
        assert!(asset_dirs_under(dir.path(), &["App/x".to_string()]).is_err());
    }
}
