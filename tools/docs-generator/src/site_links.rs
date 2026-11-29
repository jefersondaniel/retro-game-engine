//! Checks the links of a built site (`docs/public`) against the base URL it
//! was built for, so the site works wherever that URL puts it, a subpath
//! included.
//!
//! Zola already fails the build on a missing `@/` link. This covers what it
//! does not see: plain paths in templates, `import()` calls in inline
//! scripts, and the files the gallery and reference stages add after the
//! build. Every `href`, `src` and `import("…")` in every HTML page must either
//! leave the site (another host, `mailto:`, `data:`) or name a file of the
//! built site: a page's `index.html`, or any other file. A path from the
//! domain root that is outside the base path is an error even when such a
//! file exists, because the deployed site has nothing there.
//!
//! The base URL is read from the built `robots.txt`, whose sitemap line Zola
//! writes from the base URL of that build.
//!
//! The wasm gallery (`wasm/`) is added by `build_wasm_gallery.sh`, which the
//! ordinary docs check does not run. When a site has no `wasm/` folder, links
//! into it are skipped, and the check says so; a gallery build checks them.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Most problems printed; the count covers them all.
const REPORTED_PROBLEMS: usize = 20;

/// Where `build_wasm_gallery.sh` puts the gallery's games, in the built site.
const GALLERY: &str = "wasm";

/// Checks every HTML page under `site`.
pub fn check(site: &Path) -> Result<(), String> {
    let base = base_url(site)?;
    let mut pages = Vec::new();
    html_files(site, &mut pages)?;
    if pages.is_empty() {
        return Err(format!(
            "{}: no HTML pages; build the site first",
            site.display()
        ));
    }
    let gallery_built = site.join(GALLERY).is_dir();
    let mut problems = BTreeSet::new();
    for page in &pages {
        let html = fs::read_to_string(page)
            .map_err(|error| format!("failed to read {}: {error}", page.display()))?;
        let page_dir = page
            .parent()
            .and_then(|dir| dir.strip_prefix(site).ok())
            .unwrap_or(Path::new(""));
        for link in links(&html) {
            if let Err(problem) = check_link(site, &base, page_dir, &link, gallery_built) {
                let page = page.strip_prefix(site).unwrap_or(page).display();
                problems.insert(format!("{page}: {problem}"));
            }
        }
    }
    if problems.is_empty() {
        if !gallery_built {
            println!("site-check: no {GALLERY}/ folder; gallery links were not checked");
        }
        return Ok(());
    }
    let shown = problems
        .iter()
        .take(REPORTED_PROBLEMS)
        .cloned()
        .collect::<Vec<_>>()
        .join("\n");
    Err(format!(
        "{} broken or out-of-base links in {} (base URL {}):\n{shown}",
        problems.len(),
        site.display(),
        base.url
    ))
}

/// The base URL a site was built for, split for matching links.
struct Base {
    /// With no trailing `/`, for example `https://example.org/docs`.
    url: String,
    /// The path part, ending in `/`: `/docs/`, or `/` at a domain root.
    path: String,
}

fn base_url(site: &Path) -> Result<Base, String> {
    let robots = site.join("robots.txt");
    let text = fs::read_to_string(&robots)
        .map_err(|error| format!("failed to read {}: {error}", robots.display()))?;
    let sitemap = text
        .lines()
        .find_map(|line| line.strip_prefix("Sitemap:"))
        .map(str::trim)
        .ok_or_else(|| {
            format!(
                "{}: no Sitemap line to read the base URL from",
                robots.display()
            )
        })?;
    let url = sitemap
        .strip_suffix("/sitemap.xml")
        .ok_or_else(|| format!("{}: unexpected sitemap URL {sitemap}", robots.display()))?;
    let after_scheme = url
        .split_once("://")
        .map(|(_, rest)| rest)
        .ok_or_else(|| format!("{}: base URL {url} has no scheme", robots.display()))?;
    let path = match after_scheme.find('/') {
        Some(start) => format!("{}/", &after_scheme[start..]),
        None => "/".to_string(),
    };
    Ok(Base {
        url: url.to_string(),
        path,
    })
}

fn html_files(dir: &Path, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            html_files(&path, out)?;
        } else if path
            .extension()
            .is_some_and(|extension| extension == "html")
        {
            out.push(path);
        }
    }
    Ok(())
}

/// The values of `href="…"`, `src="…"` and `import("…")` in a page, with
/// character references decoded as a browser reads an attribute (Zola's
/// templates write `/` as `&#x2F;` there).
fn links(html: &str) -> Vec<String> {
    let mut found = Vec::new();
    for opener in [" href=\"", " src=\"", "import(\""] {
        let mut rest = html;
        while let Some(start) = rest.find(opener) {
            rest = &rest[start + opener.len()..];
            let Some(end) = rest.find('"') else { break };
            found.push(decode_references(&rest[..end]));
            rest = &rest[end..];
        }
    }
    found
}

/// `&amp;`, `&quot;`, `&lt;`, `&gt;` and numeric references; others stay as written.
fn decode_references(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = rest.find('&') {
        out.push_str(&rest[..start]);
        rest = &rest[start..];
        let decoded = rest.find(';').and_then(|end| {
            let name = &rest[1..end];
            let character = match name {
                "amp" => Some('&'),
                "quot" => Some('"'),
                "lt" => Some('<'),
                "gt" => Some('>'),
                _ => name
                    .strip_prefix("#x")
                    .or_else(|| name.strip_prefix("#X"))
                    .map(|hex| u32::from_str_radix(hex, 16))
                    .or_else(|| name.strip_prefix('#').map(str::parse::<u32>))
                    .and_then(Result::ok)
                    .and_then(char::from_u32),
            };
            character.map(|character| (character, end + 1))
        });
        match decoded {
            Some((character, length)) => {
                out.push(character);
                rest = &rest[length..];
            }
            None => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    out
}

fn check_link(
    site: &Path,
    base: &Base,
    page_dir: &Path,
    link: &str,
    gallery_built: bool,
) -> Result<(), String> {
    let target = link.split(['#', '?']).next().unwrap_or("");
    if target.is_empty() || leaves_site(target) {
        return Ok(());
    }
    let local = if let Some(rest) = target.strip_prefix(&base.url) {
        // `https://host/docs` and `https://host/docs/…`, not `https://host/docsx`.
        match rest.strip_prefix('/') {
            Some(path) => PathBuf::from(path),
            None if rest.is_empty() => PathBuf::new(),
            None => return Ok(()),
        }
    } else if target.contains("://") || target.starts_with("//") {
        return Ok(());
    } else if target.starts_with('/') {
        let Some(path) = target.strip_prefix(&base.path) else {
            return Err(format!(
                "`{link}` starts at the domain root, outside the base path {}",
                base.path
            ));
        };
        PathBuf::from(path)
    } else {
        page_dir.join(target)
    };
    let local = normalize(&PathBuf::from(percent_decode(&local.to_string_lossy())));
    if !gallery_built && local.starts_with(GALLERY) {
        return Ok(());
    }
    let file = site.join(local);
    if file.is_file() || file.join("index.html").is_file() {
        Ok(())
    } else {
        Err(format!("`{link}` names no file of the built site"))
    }
}

fn leaves_site(target: &str) -> bool {
    ["mailto:", "data:", "javascript:", "tel:"]
        .iter()
        .any(|scheme| target.starts_with(scheme))
}

/// Drops `.` and folds `..`, which `Path::join` keeps as written.
fn normalize(path: &Path) -> PathBuf {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            std::path::Component::ParentDir => {
                out.pop();
            }
            std::path::Component::Normal(part) => out.push(part),
            _ => {}
        }
    }
    out
}

/// `%20` and the like, as a browser decodes a path before asking for it.
fn percent_decode(text: &str) -> String {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut index = 0;
    while index < bytes.len() {
        let escaped = (bytes[index] == b'%')
            .then(|| text.get(index + 1..index + 3))
            .flatten()
            .and_then(|hex| u8::from_str_radix(hex, 16).ok());
        match escaped {
            Some(byte) => {
                out.push(byte);
                index += 3;
            }
            None => {
                out.push(bytes[index]);
                index += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn site(base: &str, pages: &[(&str, &str)]) -> tempdir::Dir {
        let dir = tempdir::Dir::new();
        fs::write(
            dir.path().join("robots.txt"),
            format!("Sitemap: {base}/sitemap.xml\n"),
        )
        .unwrap();
        for (path, html) in pages {
            let file = dir.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, html).unwrap();
        }
        dir
    }

    #[test]
    fn links_under_the_base_path_pass() {
        let dir = site(
            "https://example.org/docs",
            &[
                (
                    "index.html",
                    r#"<a href="https://example.org/docs/guide/">g</a> <link href="/docs/site.css">"#,
                ),
                (
                    "guide/index.html",
                    r##"<a href="../">up</a> <script src="../site.css"></script> <a href="#top">t</a>"##,
                ),
                ("site.css", ""),
            ],
        );
        check(dir.path()).unwrap();
    }

    #[test]
    fn a_root_path_outside_the_base_path_fails_even_when_the_file_exists() {
        let dir = site(
            "https://example.org/docs",
            &[
                ("index.html", r#"<a href="/guide/">g</a>"#),
                ("guide/index.html", ""),
            ],
        );
        let error = check(dir.path()).unwrap_err();
        assert!(error.contains("outside the base path /docs/"), "{error}");
    }

    #[test]
    fn a_missing_target_and_an_inline_import_are_reported() {
        let dir = site(
            "https://example.org",
            &[(
                "index.html",
                r#"<a href="/missing/">m</a> <script>import("/scripts/game.js")</script>"#,
            )],
        );
        let error = check(dir.path()).unwrap_err();
        assert!(error.starts_with("2 broken"), "{error}");
        assert!(error.contains("/scripts/game.js"), "{error}");
    }

    #[test]
    fn gallery_links_are_checked_only_once_the_gallery_is_built() {
        let page = (
            "index.html",
            r#"<script>import("/wasm/game/wasm_example.js")</script>"#,
        );
        let dir = site("https://example.org", &[page]);
        check(dir.path()).unwrap();
        let dir = site("https://example.org", &[page, ("wasm/other/x.js", "")]);
        assert!(check(dir.path()).unwrap_err().contains("wasm_example.js"));
    }

    #[test]
    fn other_hosts_and_schemes_are_not_checked() {
        let dir = site(
            "https://example.org/docs",
            &[(
                "index.html",
                r#"<a href="https://docs.rs/x">x</a> <a href="https://example.org/docsx">y</a> <a href="mailto:a@b">m</a>"#,
            )],
        );
        check(dir.path()).unwrap();
    }

    #[test]
    fn character_references_in_attributes_are_decoded() {
        let dir = site(
            "https://example.org/docs",
            &[
                (
                    "index.html",
                    r#"<a href="https:&#x2F;&#x2F;example.org&#x2F;docs&#x2F;a&amp;b/">x</a>"#,
                ),
                ("a&b/index.html", ""),
            ],
        );
        check(dir.path()).unwrap();
        assert_eq!(decode_references("&#47;&#x2f;&bogus; &"), "//&bogus; &");
    }

    #[test]
    fn percent_escapes_are_decoded() {
        assert_eq!(percent_decode("Kenney%20Pixel.ttf"), "Kenney Pixel.ttf");
        assert_eq!(percent_decode("100%"), "100%");
    }

    /// A temporary directory removed on drop; the tool has no tempfile dependency.
    mod tempdir {
        use std::path::{Path, PathBuf};
        use std::sync::atomic::{AtomicUsize, Ordering};

        pub struct Dir(PathBuf);

        impl Dir {
            pub fn new() -> Self {
                static NEXT: AtomicUsize = AtomicUsize::new(0);
                let path = std::env::temp_dir().join(format!(
                    "docs-generator-site-links-{}-{}",
                    std::process::id(),
                    NEXT.fetch_add(1, Ordering::Relaxed)
                ));
                std::fs::create_dir_all(&path).unwrap();
                Self(path)
            }

            pub fn path(&self) -> &Path {
                &self.0
            }
        }

        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}
