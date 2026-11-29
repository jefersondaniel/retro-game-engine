//! Checks a built site (`docs/public`) against the base URL it was built
//! for, so the site works wherever that URL puts it, a subpath included.
//!
//! Zola already fails the build on a missing `@/` link. This covers what it
//! does not see: plain paths in templates, `import()` calls in inline
//! scripts, and the files the gallery and reference stages add after the
//! build.
//!
//! - Every `href`, `src` and `import("…")` in every HTML page is resolved
//!   against the page's URL as a browser does. It must either leave the site
//!   (another host, `mailto:`, `data:`) or stay under the base URL and name
//!   a file of the built site: a page's `index.html`, or any other file. A
//!   URL on the site's host outside the base path is an error even when the
//!   built site has such a file, because the deployed site has nothing there.
//! - A page that imports a gallery game (`import()` of a file under `wasm/`)
//!   must set `rge-asset-base` to the base URL in its first such `<meta>`, the
//!   one the web host reads: the game fetches its content from there, and
//!   from the domain root without it.
//! - The site's own scripts (`docs/static/*.js`) must not name a path from
//!   the domain root (a string starting with one `/`): they find files
//!   relative to themselves.
//!
//! HTML comments are dropped before reading a page, as a browser ignores
//! them.
//!
//! The base URL is read from the built `robots.txt`, whose sitemap line Zola
//! writes from the base URL of that build.
//!
//! The gallery's games (`wasm/`) are added by `build_wasm_gallery.sh`, which
//! the ordinary docs check does not run. When a site has no `wasm/` folder,
//! links into it are not looked up, and the check says so; a full gallery
//! build checks them.

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

/// Most problems printed; the count covers them all.
const REPORTED_PROBLEMS: usize = 20;

/// Where `build_wasm_gallery.sh` puts the gallery's games, in the built site.
const GALLERY: &str = "wasm";

/// The `<meta>` a gallery page sets for its game's content base; the web
/// host reads it (`engine-wasm`, `loader/web_root.rs`).
const ASSET_BASE_META: &str = "rge-asset-base";

/// Checks every HTML page under `site`, and the site's own scripts in
/// `static_scripts`.
pub fn check(site: &Path, static_scripts: &Path) -> Result<(), String> {
    let base = base_url(site)?;
    let mut pages = Vec::new();
    files_with_extension(site, "html", &mut pages)?;
    if pages.is_empty() {
        return Err(format!(
            "{}: no HTML pages; build the site first",
            site.display()
        ));
    }
    let gallery_built = site.join(GALLERY).is_dir();
    let mut problems = BTreeSet::new();
    for page in &pages {
        let html = without_comments(&read(page)?);
        let relative = page.strip_prefix(site).unwrap_or(page);
        let dir_url = page_dir_url(&base, relative);
        let mut imports_game = false;
        for (link, kind) in links(&html) {
            let problem = match resolve(&base, &dir_url, &link) {
                Resolved::Elsewhere => None,
                Resolved::Outside => Some(format!(
                    "`{link}` leaves the base path {} on the site's host",
                    base.path
                )),
                Resolved::Local(path) => {
                    let in_gallery = path.starts_with(&format!("{GALLERY}/"));
                    imports_game |= in_gallery && kind == LinkKind::Import;
                    let found = (!gallery_built && in_gallery) || names_file(site, &path);
                    (!found).then(|| format!("`{link}` names no file of the built site"))
                }
            };
            if let Some(problem) = problem {
                problems.insert(format!("{}: {problem}", relative.display()));
            }
        }
        if imports_game && !sets_asset_base(&base, &dir_url, &html) {
            problems.insert(format!(
                "{}: imports a gallery game but does not set `{ASSET_BASE_META}` to {}/",
                relative.display(),
                base.url
            ));
        }
    }
    let mut scripts = Vec::new();
    files_with_extension(static_scripts, "js", &mut scripts)?;
    for script in &scripts {
        for literal in root_path_literals(&read(script)?) {
            problems.insert(format!(
                "{}: names `{literal}` from the domain root",
                script.display()
            ));
        }
    }
    if problems.is_empty() {
        if !gallery_built {
            println!("site-check: no {GALLERY}/ folder; gallery files were not looked up");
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
        "{} link problems in {} (base URL {}):\n{shown}",
        problems.len(),
        site.display(),
        base.url
    ))
}

/// The base URL a site was built for, split for resolving links.
struct Base {
    /// With no trailing `/`, for example `https://example.org/docs`.
    url: String,
    /// `scheme://host[:port]`, for example `https://example.org`.
    origin: String,
    /// The path part, ending in `/`: `/docs/`, or `/` at a domain root.
    path: String,
}

fn base_url(site: &Path) -> Result<Base, String> {
    let robots = site.join("robots.txt");
    let text = read(&robots)?;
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
    let (origin, path) = split_url(url)
        .ok_or_else(|| format!("{}: base URL {url} has no scheme", robots.display()))?;
    Ok(Base {
        url: url.to_string(),
        origin,
        path: format!("{}/", path.trim_end_matches('/')),
    })
}

/// `https://host:1/a/b` as (`https://host:1`, `/a/b`); the path is `/` when
/// the URL has none. `None` without a scheme.
fn split_url(url: &str) -> Option<(String, String)> {
    let (scheme, rest) = url.split_once("://")?;
    let (authority, path) = match rest.find('/') {
        Some(start) => (&rest[..start], &rest[start..]),
        None => (rest, "/"),
    };
    let scheme = scheme.to_ascii_lowercase();
    let authority = authority.to_ascii_lowercase();
    // `https://host:443` is `https://host`: a browser drops a scheme's own port.
    let default_port = match scheme.as_str() {
        "https" => Some(":443"),
        "http" => Some(":80"),
        _ => None,
    };
    let authority = default_port
        .and_then(|port| authority.strip_suffix(port))
        .unwrap_or(&authority);
    Some((format!("{scheme}://{authority}"), path.to_string()))
}

/// The URL path of the folder holding a page: `/docs/guide/` for
/// `guide/index.html` under base path `/docs/`.
fn page_dir_url(base: &Base, page: &Path) -> String {
    let mut url = base.path.clone();
    if let Some(dir) = page.parent() {
        for part in dir.components() {
            url.push_str(&part.as_os_str().to_string_lossy());
            url.push('/');
        }
    }
    url
}

/// Where a link goes, seen from the deployed site.
#[derive(Debug, PartialEq)]
enum Resolved {
    /// Another host, another scheme, or the page itself (`#top`).
    Elsewhere,
    /// The site's host, outside the base path.
    Outside,
    /// Under the base path: the file path below it, decoded.
    Local(String),
}

/// Resolves `link` from a page whose folder is `dir_url` (a URL path).
fn resolve(base: &Base, dir_url: &str, link: &str) -> Resolved {
    let target = link.split(['#', '?']).next().unwrap_or("");
    if target.is_empty() || leaves_site(target) {
        return Resolved::Elsewhere;
    }
    let path = if target.contains("://") {
        match split_url(target) {
            Some((origin, path)) if origin == base.origin => path,
            _ => return Resolved::Elsewhere,
        }
    } else if let Some(rest) = target.strip_prefix("//") {
        let scheme = base.origin.split("://").next().unwrap_or("https");
        match split_url(&format!("{scheme}://{rest}")) {
            Some((origin, path)) if origin == base.origin => path,
            _ => return Resolved::Elsewhere,
        }
    } else if target.starts_with('/') {
        target.to_string()
    } else {
        format!("{dir_url}{target}")
    };
    let path = normalize_url_path(&path);
    // `/docs` and `/docs/…` are under `/docs/`; `/docsx` is not.
    let below = if path == base.path.trim_end_matches('/') {
        Some("")
    } else {
        path.strip_prefix(&base.path)
    };
    match below {
        Some(below) => Resolved::Local(percent_decode(below)),
        None => Resolved::Outside,
    }
}

/// Folds `.` and `..` in a URL path as a browser does: `..` above the root
/// stays at the root. Keeps a trailing `/`.
fn normalize_url_path(path: &str) -> String {
    let segments: Vec<&str> = path.split('/').skip(1).collect();
    let mut parts: Vec<&str> = Vec::new();
    for (index, segment) in segments.iter().enumerate() {
        let last = index + 1 == segments.len();
        match *segment {
            "." => {}
            ".." => {
                parts.pop();
            }
            other => parts.push(other),
        }
        // A path ending in `.` or `..` names a folder, as one ending in `/` does.
        if last && matches!(*segment, "." | "..") {
            parts.push("");
        }
    }
    format!("/{}", parts.join("/"))
}

/// Whether a path below the base names a file: itself, or a folder's
/// `index.html`.
fn names_file(site: &Path, path: &str) -> bool {
    let file = site.join(path.trim_start_matches('/'));
    file.is_file() || file.join("index.html").is_file()
}

/// Whether the page's first `rge-asset-base` names the site's base URL.
fn sets_asset_base(base: &Base, dir_url: &str, html: &str) -> bool {
    let marker = format!("name=\"{ASSET_BASE_META}\"");
    // The web host reads the first such element, as `querySelector` does.
    html.split('<')
        .find(|tag| tag.starts_with("meta ") && tag.contains(&marker))
        .and_then(|tag| attribute(tag, "content"))
        .is_some_and(|content| resolve(base, dir_url, &content) == Resolved::Local(String::new()))
}

/// A tag's attribute value, decoded.
fn attribute(tag: &str, name: &str) -> Option<String> {
    let opener = format!(" {name}=\"");
    let start = tag.find(&opener)? + opener.len();
    let end = tag[start..].find('"')?;
    Some(decode_references(&tag[start..start + end]))
}

fn files_with_extension(dir: &Path, extension: &str, out: &mut Vec<PathBuf>) -> Result<(), String> {
    for entry in fs::read_dir(dir).map_err(|error| format!("{}: {error}", dir.display()))? {
        let path = entry.map_err(|error| error.to_string())?.path();
        if path.is_dir() {
            files_with_extension(&path, extension, out)?;
        } else if path.extension().is_some_and(|found| found == extension) {
            out.push(path);
        }
    }
    Ok(())
}

fn read(path: &Path) -> Result<String, String> {
    fs::read_to_string(path).map_err(|error| format!("failed to read {}: {error}", path.display()))
}

/// The page without `<!-- … -->` comments, which a browser does not read.
fn without_comments(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<!--") {
        out.push_str(&rest[..start]);
        match rest[start + 4..].find("-->") {
            Some(end) => rest = &rest[start + 4 + end + 3..],
            None => return out,
        }
    }
    out.push_str(rest);
    out
}

/// How a page refers to a URL.
#[derive(Clone, Copy, Debug, PartialEq)]
enum LinkKind {
    /// `href="…"` or `src="…"`.
    Attribute,
    /// `import("…")` in a script: how a gallery page loads its game.
    Import,
}

/// The values of `href="…"` and `src="…"`, with character references decoded
/// as a browser reads an attribute (Zola's templates write `/` as `&#x2F;`
/// there), and of `import("…")` as written: a script's text is not decoded.
fn links(html: &str) -> Vec<(String, LinkKind)> {
    let mut found = Vec::new();
    for (opener, kind) in [
        (" href=\"", LinkKind::Attribute),
        (" src=\"", LinkKind::Attribute),
        ("import(\"", LinkKind::Import),
    ] {
        let mut rest = html;
        while let Some(start) = rest.find(opener) {
            rest = &rest[start + opener.len()..];
            let Some(end) = rest.find('"') else { break };
            let value = &rest[..end];
            let value = match kind {
                LinkKind::Attribute => decode_references(value),
                LinkKind::Import => value.to_string(),
            };
            found.push((value, kind));
            rest = &rest[end..];
        }
    }
    found
}

/// String literals in a script that start at the domain root: `"/"`,
/// `"/x…"`, and the same in `'` or `` ` `` quotes; `"//host"` names another
/// host. Comments are not told apart; the site's scripts are small and keep
/// such strings out of them.
fn root_path_literals(script: &str) -> Vec<String> {
    let mut found = Vec::new();
    for (index, window) in script.as_bytes().windows(3).enumerate() {
        if matches!(window[0], b'"' | b'\'' | b'`') && window[1] == b'/' && window[2] != b'/' {
            let quote = window[0] as char;
            let rest = &script[index + 1..];
            let end = rest.find(quote).unwrap_or(rest.len());
            found.push(rest[..end].to_string());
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

fn leaves_site(target: &str) -> bool {
    ["mailto:", "data:", "javascript:", "tel:", "blob:"]
        .iter()
        .any(|scheme| target.starts_with(scheme))
}

/// `%20` and the like, as a server decodes a path before looking it up.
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

    /// A built site at `base` under `public/`, scripts under `static/`, and
    /// `files` written relative to both.
    fn site(base: &str, files: &[(&str, &str)]) -> tempdir::Dir {
        let dir = tempdir::Dir::new();
        fs::create_dir_all(dir.path().join("static")).unwrap();
        fs::create_dir_all(dir.path().join("public")).unwrap();
        fs::write(
            dir.path().join("public/robots.txt"),
            format!("Sitemap: {base}/sitemap.xml\n"),
        )
        .unwrap();
        for (path, text) in files {
            let file = dir.path().join(path);
            fs::create_dir_all(file.parent().unwrap()).unwrap();
            fs::write(file, text).unwrap();
        }
        dir
    }

    fn run(dir: &tempdir::Dir) -> Result<(), String> {
        check(&dir.path().join("public"), &dir.path().join("static"))
    }

    #[test]
    fn links_under_the_base_path_pass() {
        let dir = site(
            "https://example.org/docs",
            &[
                (
                    "public/index.html",
                    r#"<a href="https://example.org/docs/guide/">g</a> <link href="/docs/site.css"> <a href="//example.org/docs">h</a>"#,
                ),
                (
                    "public/guide/index.html",
                    r##"<a href="../">up</a> <script src="../site.css"></script> <a href="#top">t</a> <a href="./">self</a>"##,
                ),
                ("public/site.css", ""),
            ],
        );
        run(&dir).unwrap();
    }

    #[test]
    fn a_root_path_outside_the_base_path_fails_even_when_the_file_exists() {
        let dir = site(
            "https://example.org/docs",
            &[
                ("public/index.html", r#"<a href="/guide/">g</a>"#),
                ("public/guide/index.html", ""),
            ],
        );
        let error = run(&dir).unwrap_err();
        assert!(error.contains("leaves the base path /docs/"), "{error}");
    }

    #[test]
    fn climbing_above_the_base_or_naming_the_host_outside_it_fails() {
        let dir = site(
            "https://example.org/docs",
            &[
                (
                    "public/index.html",
                    r#"<link href="../site.css"> <link href="https://EXAMPLE.org/site.css"> <a href="//example.org/x/">x</a> <a href="https://other.org/site.css">o</a>"#,
                ),
                ("public/site.css", ""),
            ],
        );
        let error = run(&dir).unwrap_err();
        assert!(error.starts_with("3 link problems"), "{error}");
    }

    #[test]
    fn a_missing_target_and_an_inline_import_are_reported() {
        let dir = site(
            "https://example.org",
            &[(
                "public/index.html",
                r#"<a href="/missing/">m</a> <script>import("/scripts/game.js")</script>"#,
            )],
        );
        let error = run(&dir).unwrap_err();
        assert!(error.starts_with("2 link problems"), "{error}");
        assert!(error.contains("/scripts/game.js"), "{error}");
    }

    #[test]
    fn gallery_files_are_looked_up_only_once_the_gallery_is_built() {
        let page = (
            "public/index.html",
            r#"<meta name="rge-asset-base" content="https://example.org/"><script>import("/wasm/game/wasm_example.js")</script>"#,
        );
        run(&site("https://example.org", &[page])).unwrap();
        let built = site(
            "https://example.org",
            &[page, ("public/wasm/other/x.js", "")],
        );
        assert!(run(&built).unwrap_err().contains("wasm_example.js"));
    }

    #[test]
    fn a_gallery_page_must_set_the_asset_base_to_the_base_url() {
        let import =
            r#"<script>import("https://example.org/docs/wasm/game/wasm_example.js")</script>"#;
        let missing = site(
            "https://example.org/docs",
            &[("public/a/index.html", import)],
        );
        let error = run(&missing).unwrap_err();
        assert!(error.contains("does not set `rge-asset-base`"), "{error}");
        let root = format!(r#"<meta name="rge-asset-base" content="/">{import}"#);
        let root = site(
            "https://example.org/docs",
            &[("public/a/index.html", &root)],
        );
        assert!(run(&root).unwrap_err().contains("rge-asset-base"));
        let base = format!(
            r#"<meta name="rge-asset-base" content="https:&#x2F;&#x2F;example.org&#x2F;docs&#x2F;">{import}"#
        );
        let base = site(
            "https://example.org/docs",
            &[("public/a/index.html", &base)],
        );
        run(&base).unwrap();
    }

    #[test]
    fn a_commented_out_or_second_asset_base_does_not_count() {
        let import = r#"<script>import("/wasm/game/wasm_example.js")</script>"#;
        for meta in [
            r#"<!-- <meta name="rge-asset-base" content="https://example.org/"> -->"#,
            r#"<meta name="rge-asset-base" content="/x/"><meta name="rge-asset-base" content="https://example.org/">"#,
        ] {
            let page = format!("{meta}{import}");
            let dir = site("https://example.org", &[("public/index.html", &page)]);
            assert!(run(&dir).unwrap_err().contains("rge-asset-base"), "{meta}");
        }
    }

    #[test]
    fn a_plain_link_into_the_gallery_is_not_a_game() {
        let dir = site(
            "https://example.org",
            &[
                (
                    "public/index.html",
                    r#"<a href="/wasm/gallery-size-report.tsv">sizes</a>"#,
                ),
                ("public/wasm/gallery-size-report.tsv", ""),
            ],
        );
        run(&dir).unwrap();
    }

    #[test]
    fn a_scheme_default_port_is_the_same_host() {
        let dir = site(
            "https://example.org/docs",
            &[
                (
                    "public/index.html",
                    r#"<link href="https://example.org:443/site.css"><a href="https://example.org:443/docs/">d</a>"#,
                ),
                ("public/site.css", ""),
            ],
        );
        let error = run(&dir).unwrap_err();
        assert!(error.starts_with("1 link problems"), "{error}");
        assert!(error.contains(":443/site.css"), "{error}");
    }

    #[test]
    fn the_sites_own_scripts_name_no_root_path() {
        let dir = site(
            "https://example.org",
            &[
                ("public/index.html", ""),
                (
                    "static/search.js",
                    r#"load(new URL("index.js", root)); load("/index.js");"#,
                ),
            ],
        );
        let error = run(&dir).unwrap_err();
        assert!(
            error.contains("names `/index.js` from the domain root"),
            "{error}"
        );
        assert!(root_path_literals("a / b; '//x';").is_empty());
        assert_eq!(root_path_literals(r#"new URL("/", s)"#), vec!["/"]);
    }

    #[test]
    fn character_references_are_decoded_in_attributes_only() {
        let dir = site(
            "https://example.org/docs",
            &[
                (
                    "public/index.html",
                    r#"<a href="https:&#x2F;&#x2F;example.org&#x2F;docs&#x2F;a&amp;b/">x</a>"#,
                ),
                ("public/a&b/index.html", ""),
            ],
        );
        run(&dir).unwrap();
        assert_eq!(decode_references("&#47;&#x2f;&bogus; &"), "//&bogus; &");
        assert_eq!(
            links(r#"import("&#x2F;x.js")"#),
            vec![("&#x2F;x.js".to_string(), LinkKind::Import)]
        );
    }

    #[test]
    fn url_paths_fold_like_a_browser() {
        assert_eq!(normalize_url_path("/docs/../../x"), "/x");
        assert_eq!(normalize_url_path("/docs/a/./b/.."), "/docs/a/");
        assert_eq!(normalize_url_path("/docs/a/"), "/docs/a/");
        assert_eq!(normalize_url_path("/docs/a/."), "/docs/a/");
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
