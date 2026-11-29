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
//! Order matters for predictability: the wasm-bindgen version is checked
//! before the slow build, and the export directory is only replaced when it
//! is empty or an earlier export (it holds [`EXPORT_MARKER`]).

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::artifact::{CargoBuild, TargetSelection};
use crate::project::{AssetDir, PackageChoice, Project, APP_FOLDER};
use crate::{asset_index, assets, serve, wasm_bindgen};

/// The folder of wasm-bindgen's output in an export.
const GLUE_FOLDER: &str = "pkg";
/// wasm-bindgen's `--out-name`: the page imports `./pkg/game.js`.
const GLUE_NAME: &str = "game";
/// The page in an export, and the game's own one under `web/`.
const PAGE: &str = "index.html";
/// The folder of a game's own page, beside its manifest.
const WEB_FOLDER: &str = "web";
/// Marks a directory as an export this tool may replace.
const EXPORT_MARKER: &str = ".rge-web-export";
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

    // Before compiling: a wrong executable should not cost a build.
    let required = wasm_bindgen::required_version(&project)?;
    let bindgen = wasm_bindgen::find(options.wasm_bindgen.as_deref(), &required)?;

    let files = CargoBuild {
        project: &project,
        target: Some(wasm_bindgen::WASM_TARGET),
        release: options.release,
        features: &options.features,
        selection: TargetSelection::Lib,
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

    let out = options
        .out
        .clone()
        .unwrap_or_else(|| project.target_dir.join("rge-web").join(&project.name));
    let mut sources: Vec<&Path> = asset_dirs.iter().map(|dir| dir.source.as_path()).collect();
    sources.extend(app_dir.as_deref());
    prepare_export_dir(&out, &sources)?;

    wasm_bindgen::generate(&bindgen, wasm, &out.join(GLUE_FOLDER), GLUE_NAME)?;
    assets::stage(&asset_dirs, &out)?;
    let folders: Vec<&str> = asset_dirs.iter().map(|dir| dir.relative.as_str()).collect();
    asset_index::write(&out, &asset_index::collect(&out, &folders)?)?;
    if let Some(app_dir) = &app_dir {
        let app_out = out.join(APP_FOLDER);
        assets::copy_tree(app_dir, &app_out)?;
        asset_index::write(&app_out, &asset_index::collect(&app_out, &[""])?)?;
    }
    copy_web_folder(&project.manifest_dir.join(WEB_FOLDER), &out)?;
    write_page(&project, &out)?;
    fs::write(out.join(EXPORT_MARKER), "")
        .with_context(|| format!("writing {}", out.join(EXPORT_MARKER).display()))?;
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

/// Asset directories may not take the export's own top-level names.
fn check_reserved(dirs: &[AssetDir]) -> Result<()> {
    for dir in dirs {
        let top = dir.relative.split('/').next().unwrap_or_default();
        if top == GLUE_FOLDER || top == PAGE || top == asset_index::FILE_NAME {
            bail!(
                "asset directory {:?}: `{top}` is reserved in a web export; rename the folder",
                dir.relative
            );
        }
    }
    Ok(())
}

/// Empties `out` for a new export. Refuses a directory that holds files but
/// no [`EXPORT_MARKER`], so `--out` can never wipe unrelated files, and one
/// that is or holds a directory the export copies from.
fn prepare_export_dir(out: &Path, sources: &[&Path]) -> Result<()> {
    let existed = out.exists();
    if !existed {
        fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))?;
    }
    let canonical = out
        .canonicalize()
        .with_context(|| format!("reading {}", out.display()))?;
    for source in sources {
        let Ok(source) = source.canonicalize() else {
            continue;
        };
        if canonical.starts_with(&source) || source.starts_with(&canonical) {
            if !existed {
                let _ = fs::remove_dir(out);
            }
            bail!(
                "the export directory {} overlaps {}, which it copies from; choose another --out",
                out.display(),
                source.display()
            );
        }
    }
    if !existed {
        return Ok(());
    }
    let empty = fs::read_dir(out)
        .with_context(|| format!("reading {}", out.display()))?
        .next()
        .is_none();
    if !empty && !out.join(EXPORT_MARKER).is_file() {
        bail!(
            "{} already holds files that are not a web export; choose an empty or new --out",
            out.display()
        );
    }
    fs::remove_dir_all(out)
        .with_context(|| format!("removing the old export {}", out.display()))?;
    fs::create_dir_all(out).with_context(|| format!("creating {}", out.display()))
}

/// Copies the game's `web/` folder, all but its page, into the export root.
/// Runs after everything else is staged, so a name the export already holds
/// (`pkg`, `app`, an asset folder, `asset-index.txt`) is refused, not
/// overwritten.
fn copy_web_folder(web: &Path, out: &Path) -> Result<()> {
    if !web.is_dir() {
        return Ok(());
    }
    let listing = fs::read_dir(web).with_context(|| format!("listing {}", web.display()))?;
    for item in listing {
        let item = item.with_context(|| format!("listing {}", web.display()))?;
        let name = item.file_name();
        if name.to_string_lossy().starts_with('.') || name == PAGE {
            continue;
        }
        let to = out.join(&name);
        if to.exists() || name == EXPORT_MARKER {
            bail!(
                "{} takes a name the web export already uses; rename it",
                item.path().display()
            );
        }
        let from = item.path();
        if fs::metadata(&from)
            .with_context(|| format!("reading {}", from.display()))?
            .is_dir()
        {
            assets::copy_tree(&from, &to)?;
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
        dir.write("web/.hidden", b"");
        let out = dir.path().join("out");
        fs::create_dir_all(out.join(GLUE_FOLDER)).unwrap();
        copy_web_folder(&dir.path().join(WEB_FOLDER), &out).unwrap();
        assert_eq!(fs::read(out.join("style.css")).unwrap(), b"body {}");
        assert!(out.join("icons/icon.png").is_file());
        // The page is written by write_page; hidden files stay behind.
        assert!(!out.join(PAGE).exists() && !out.join(".hidden").exists());

        // A web/ name the export already holds is refused, not overwritten.
        dir.write("web/pkg/extra.js", b"");
        let fresh = dir.path().join("fresh");
        fs::create_dir_all(fresh.join(GLUE_FOLDER)).unwrap();
        let error = copy_web_folder(&dir.path().join(WEB_FOLDER), &fresh)
            .unwrap_err()
            .to_string();
        assert!(error.contains("already uses"), "{error}");
        assert!(!fresh.join("pkg/extra.js").exists());
    }

    #[test]
    fn reserved_names_are_refused() {
        let dir = |relative: &str| AssetDir {
            relative: relative.to_string(),
            source: PathBuf::from(relative),
        };
        assert!(check_reserved(&[dir("assets"), dir("examples/pkg")]).is_ok());
        assert!(check_reserved(&[dir("pkg/x")]).is_err());
    }

    #[test]
    fn an_export_directory_is_replaced_only_when_it_is_one() {
        let dir = TestDir::new("export-dir");
        let out = dir.path().join("out");
        prepare_export_dir(&out, &[]).unwrap();
        fs::write(out.join("stale.js"), "").unwrap();
        fs::write(out.join(EXPORT_MARKER), "").unwrap();
        prepare_export_dir(&out, &[]).unwrap();
        assert!(!out.join("stale.js").exists());

        let other = dir.write("notes/todo.txt", b"keep me");
        let error = prepare_export_dir(&dir.path().join("notes"), &[])
            .unwrap_err()
            .to_string();
        assert!(error.contains("not a web export"), "{error}");
        assert!(other.exists());

        let assets = dir.path().join("assets");
        fs::create_dir_all(assets.join("web")).unwrap();
        let error = prepare_export_dir(&assets.join("web"), &[&assets])
            .unwrap_err()
            .to_string();
        assert!(error.contains("overlaps"), "{error}");
        // A new directory inside a source is refused too, and not left behind.
        let error = prepare_export_dir(&assets.join("new"), &[&assets])
            .unwrap_err()
            .to_string();
        assert!(error.contains("overlaps"), "{error}");
        assert!(!assets.join("new").exists());
    }
}
