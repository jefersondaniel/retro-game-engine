//! `cargo rge web`: a browser build of the game in one self-contained
//! directory (ADR 0103).
//!
//! The export, by default `<target dir>/rge-web/<package>/`:
//!
//! ```text
//! index.html          the default page, or the game's own web/index.html
//! pkg/game.js         wasm-bindgen's glue, with game_bg.wasm and snippets/
//! assets/…            each asset directory at its content-root-relative path
//! asset-index.txt     the staged assets only (ADR 0039)
//! app/…               app:// files, with their own asset-index.txt (ADR 0074)
//! ```
//!
//! The page sets `rge-asset-base` to `./` and `rge-app-base` to `./app/`, so
//! the directory works at any URL path. A game's own `web/` folder is copied
//! into the export root as it is, so its page can load its own styles and
//! icons; its `web/index.html` replaces the default page and must import
//! `./pkg/game.js` and set both `<meta>` tags the same way (a page missing
//! either gets a warning). A `web/` file may not take a name the export
//! already uses.
//!
//! Order matters for predictability: the export folder and the wasm-bindgen
//! version are checked before the slow build, and the export is assembled in
//! the folder's `.rge-stage/`, whose contents replace the old export only
//! when it is complete (`export_dir.rs`; the tool owns the export folder).
//! The build lock is held from before the build until wasm-bindgen has read
//! the artifact, so concurrent runs cannot export each other's code
//! (`lock.rs`). The names the export generates are reserved, without regard
//! to case, since a case-insensitive volume would merge them.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::artifact::{CargoBuild, TargetSelection};
use crate::assets::{CopyPolicy, Hidden};
use crate::export_dir::{ExportDir, EXPORT_MARKER, LOCK_FILE, STAGE_FOLDER};
use crate::lock::BuildLock;

use crate::project::{AssetDir, PackageChoice, Project, APP_FOLDER};
use crate::{asset_index, assets, serve, wasm_bindgen};

/// The web command's folder of Cargo's target directory, where its exports
/// go by default.
pub(crate) const WEB_FOLDER_IN_TARGET: &str = "rge-web";

/// The folder of wasm-bindgen's output in an export.
const GLUE_FOLDER: &str = "pkg";
/// wasm-bindgen's `--out-name`: the page imports `./pkg/game.js`.
const GLUE_NAME: &str = "game";
/// The page in an export, and the game's own one under `web/`.
const PAGE: &str = "index.html";
/// The folder of a game's own page, beside its manifest.
const WEB_FOLDER: &str = "web";
/// The top-level names an export generates, compared without case.
const GENERATED: [&str; 7] = [
    GLUE_FOLDER,
    APP_FOLDER,
    PAGE,
    asset_index::FILE_NAME,
    EXPORT_MARKER,
    LOCK_FILE,
    STAGE_FOLDER,
];
/// The default page; `{{title}}` becomes the package name.
const DEFAULT_PAGE: &str = include_str!("../templates/index.html");

/// What `cargo rge web` was asked for.
#[derive(Debug, Clone)]
pub(crate) struct WebOptions {
    pub(crate) package: PackageChoice,
    pub(crate) release: bool,
    pub(crate) features: Vec<String>,
    pub(crate) out: Option<PathBuf>,
    pub(crate) assets: Vec<String>,
    pub(crate) wasm_bindgen: Option<PathBuf>,
    /// `Some((host, port))` to serve the export afterwards.
    pub(crate) serve: Option<(String, u16)>,
}

pub(crate) fn run(options: &WebOptions) -> Result<()> {
    let project = Project::load(&options.package)?;
    let asset_dirs = project.asset_dirs(&options.assets)?;
    check_reserved(&asset_dirs)?;
    let app_dir = project.app_dir()?;
    eprintln!(
        "{}: content root {}; assets: {}",
        project.name,
        project.content_root.display(),
        if asset_dirs.is_empty() {
            "none".to_string()
        } else {
            asset_dirs
                .iter()
                .map(|dir| dir.relative.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        }
    );

    // `web/` is reserved even before it exists, so `--out web/dist` is
    // refused on every run, not only until the first export creates it.
    let web_path = project.manifest_dir.join(WEB_FOLDER);
    let web_dir = Some(web_path.clone()).filter(|dir| dir.is_dir());
    let out = options
        .out
        .clone()
        .unwrap_or_else(|| project.target_dir.join("rge-web").join(&project.name));
    // Likewise the default `assets/`, when discovery would pick it up.
    let default_assets = project.default_asset_path(&options.assets);
    let mut sources: Vec<&Path> = asset_dirs.iter().map(|dir| dir.source.as_path()).collect();
    sources.extend(app_dir.as_deref());
    sources.extend(default_assets.as_deref());
    sources.push(&web_path);
    // Before compiling, and before anything is written: a wrong folder or
    // executable should not cost a build or leave a folder behind.
    let out = ExportDir::check(
        &out,
        &sources,
        Some(&project.target_dir),
        WEB_FOLDER_IN_TARGET,
    )?;
    let required = wasm_bindgen::required_version(&project, &options.features)?;
    let bindgen = wasm_bindgen::find(options.wasm_bindgen.as_deref(), &required)?;

    // Held until wasm-bindgen has read the artifact, which another run's
    // build would overwrite; always before the export folder's lock.
    let build_lock = BuildLock::acquire(&project.target_dir)?;
    let files = CargoBuild {
        project: &project,
        target: Some(wasm_bindgen::WASM_TARGET),
        release: options.release,
        features: &options.features,
        selection: TargetSelection::Lib,
        env: &[],
        rustc_flags: &[],
    }
    .run()?;
    let wasm = files
        .iter()
        .find(|file| file.extension().is_some_and(|extension| extension == "wasm"))
        .with_context(|| {
            format!(
                "the build of {} produced no .wasm; its [lib] needs crate-type = [\"cdylib\", \"rlib\"]",
                project.name
            )
        })?;

    let export = ExportDir::open(out)?;
    let avoid = export.avoid();
    export.replace_with(|stage| {
        wasm_bindgen::generate(&bindgen, wasm, &stage.join(GLUE_FOLDER), GLUE_NAME)?;
        assets::stage(&asset_dirs, stage, &avoid)?;
        let folders: Vec<&str> = asset_dirs.iter().map(|dir| dir.relative.as_str()).collect();
        asset_index::write(stage, &asset_index::collect(stage, &folders)?)?;
        if let Some(app_dir) = &app_dir {
            let app_out = stage.join(APP_FOLDER);
            let policy = CopyPolicy {
                hidden: Hidden::Skip,
                avoid: &avoid,
            };
            assets::copy_tree(app_dir, &app_out, policy)?;
            asset_index::write(&app_out, &asset_index::collect(&app_out, &[""])?)?;
        }
        if let Some(web_dir) = &web_dir {
            copy_web_folder(web_dir, stage, &avoid)?;
        }
        write_page(&project, stage)
    })?;
    // The locks are for building; serving must not hold them.
    let out = export.finish();
    drop(build_lock);
    eprintln!("exported {} to {}", project.name, out.display());

    if let Some((host, port)) = &options.serve {
        let listener = serve::bind(host, *port)?;
        let address = listener
            .local_addr()
            .context("reading the server address")?;
        println!("Serving {} at {}", out.display(), serve::url(address));
        println!("Press Ctrl+C to stop.");
        serve::run(listener, &out)?;
    }
    Ok(())
}

/// Whether `name` is one the export generates, in any case.
fn is_generated(name: &str) -> bool {
    GENERATED
        .iter()
        .any(|generated| generated.eq_ignore_ascii_case(name))
}

/// Asset directories may not take the export's own top-level names.
fn check_reserved(dirs: &[AssetDir]) -> Result<()> {
    for dir in dirs {
        let top = dir.relative.split('/').next().unwrap_or_default();
        if is_generated(top) {
            bail!(
                "asset directory {:?}: `{top}` is reserved in a web export; rename the folder",
                dir.relative
            );
        }
    }
    Ok(())
}

/// Copies the game's `web/` folder, all but its page, into the export root,
/// hidden files included (`.well-known/`, `.nojekyll`). Runs after
/// everything else is staged, so a name the export already holds (an asset
/// folder) or generates (`pkg`, `app` even without an app folder, the
/// index, the marker) is refused, not overwritten, in any case.
fn copy_web_folder(web: &Path, out: &Path, avoid: &[PathBuf]) -> Result<()> {
    let taken: Vec<String> = fs::read_dir(out)
        .with_context(|| format!("listing {}", out.display()))?
        .filter_map(|item| item.ok())
        .map(|item| item.file_name().to_string_lossy().to_lowercase())
        .collect();
    let listing = fs::read_dir(web).with_context(|| format!("listing {}", web.display()))?;
    for item in listing {
        let item = item.with_context(|| format!("listing {}", web.display()))?;
        let name = item.file_name();
        if name == PAGE {
            continue;
        }
        let lossy = name.to_string_lossy();
        if is_generated(&lossy) || taken.contains(&lossy.to_lowercase()) {
            bail!(
                "{} takes a name the web export already uses; rename it",
                item.path().display()
            );
        }
        let from = item.path();
        let to = out.join(&name);
        if fs::metadata(&from)
            .with_context(|| format!("reading {}", from.display()))?
            .is_dir()
        {
            let policy = CopyPolicy {
                hidden: Hidden::Keep,
                avoid,
            };
            assets::copy_tree(&from, &to, policy)?;
        } else {
            fs::copy(&from, &to)
                .with_context(|| format!("copying {} to {}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

/// Writes `index.html`: the game's `web/index.html`, else the default page.
fn write_page(project: &Project, out: &Path) -> Result<()> {
    let own = project.manifest_dir.join(WEB_FOLDER).join(PAGE);
    let page = if own.is_file() {
        let page =
            fs::read_to_string(&own).with_context(|| format!("reading {}", own.display()))?;
        for warning in page_warnings(&page) {
            eprintln!("warning: {}: {warning}", own.display());
        }
        page
    } else {
        default_page(&project.name)
    };
    fs::write(out.join(PAGE), page).with_context(|| format!("writing {}", out.join(PAGE).display()))
}

fn default_page(title: &str) -> String {
    DEFAULT_PAGE.replace("{{title}}", &escape_html(title))
}

/// What a game's own page lacks of the export's contract.
fn page_warnings(page: &str) -> Vec<String> {
    let mut warnings = Vec::new();
    let glue = format!("./{GLUE_FOLDER}/{GLUE_NAME}.js");
    if !page.contains(&glue) {
        warnings.push(format!("it does not import {glue}, the game's glue"));
    }
    for meta in ["rge-asset-base", "rge-app-base"] {
        if !page.contains(meta) {
            warnings.push(format!(
                "it sets no <meta name=\"{meta}\">; without it the game loads from the site root"
            ));
        }
    }
    warnings
}

fn escape_html(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_dir::TestDir;

    #[test]
    fn the_default_page_imports_the_glue_relatively_and_sets_both_bases() {
        let page = default_page("my-game");
        assert!(page.contains("<title>my-game</title>"));
        assert!(page.contains(r#"import("./pkg/game.js")"#));
        assert!(page.contains(r#"<meta name="rge-asset-base" content="./" />"#));
        assert!(page.contains(r#"<meta name="rge-app-base" content="./app/" />"#));
        assert!(page_warnings(&page).is_empty());
        assert_eq!(page_warnings("<html></html>").len(), 3);
    }

    #[test]
    fn the_web_folder_is_copied_beside_the_page_without_overwriting() {
        let dir = TestDir::new("web-folder");
        dir.write("web/index.html", b"<html></html>");
        dir.write("web/style.css", b"body {}");
        dir.write("web/icons/icon.png", b"png");
        dir.write("web/.nojekyll", b"");
        dir.write("web/.well-known/security.txt", b"x");
        let out = dir.path().join("out");
        fs::create_dir_all(out.join(GLUE_FOLDER)).unwrap();
        copy_web_folder(&dir.path().join(WEB_FOLDER), &out, &[]).unwrap();
        assert_eq!(fs::read(out.join("style.css")).unwrap(), b"body {}");
        assert!(out.join("icons/icon.png").is_file());
        assert!(out.join(".nojekyll").is_file());
        assert!(out.join(".well-known/security.txt").is_file());
        // The page is written by write_page.
        assert!(!out.join(PAGE).exists());

        // A name the export holds or generates is refused in any case,
        // `app` even when the game has no app folder.
        for clash in [
            "web/PKG/extra.js",
            "web/App/x.ttf",
            "web/Asset-Index.txt",
            "web/.rge-export",
            "web/Assets/x.png",
            "web/INDEX.HTML",
        ] {
            let clash_dir = TestDir::new("web-clash");
            clash_dir.write(clash, b"");
            let fresh = clash_dir.path().join("fresh");
            fs::create_dir_all(fresh.join(GLUE_FOLDER)).unwrap();
            fs::create_dir_all(fresh.join("assets")).unwrap();
            let error = copy_web_folder(&clash_dir.path().join(WEB_FOLDER), &fresh, &[])
                .unwrap_err()
                .to_string();
            assert!(error.contains("already uses"), "{clash}: {error}");
        }
    }

    #[test]
    fn reserved_names_are_refused() {
        let dir = |relative: &str| AssetDir {
            relative: relative.to_string(),
            source: PathBuf::from(relative),
        };
        assert!(check_reserved(&[dir("assets"), dir("examples/pkg")]).is_ok());
        assert!(check_reserved(&[dir("pkg/x")]).is_err());
        assert!(check_reserved(&[dir("Pkg/x")]).is_err());
        assert!(check_reserved(&[dir("INDEX.HTML")]).is_err());
    }
}
