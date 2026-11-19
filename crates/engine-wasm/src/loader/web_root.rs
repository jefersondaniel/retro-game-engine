//! Where a browser load fetches from: the game's content, or the files
//! shipped with the program (`app://`, ADR 0074).
//!
//! Each root has a base URL a page can set with a `<meta>` tag. The content
//! defaults to the origin root; the program's files default to the page's
//! own directory, where a build keeps its `pkg/` folder.

/// One of the roots a browser load fetches from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum WebRoot {
    /// The game's content: `<meta name="rge-asset-base">`, else `/`.
    Content,
    /// `app://`: `<meta name="rge-app-base">`, else the page's directory.
    App,
}

impl WebRoot {
    /// The URL `path` is fetched from under this root.
    pub(crate) fn url(self, path: &str) -> anyhow::Result<String> {
        url_under(self.base(), path)
    }

    /// The base URL, ending in `/` unless it is empty (the page's own
    /// directory, as a relative URL resolves). Read once per root.
    fn base(self) -> String {
        thread_local! {
            static CONTENT_BASE: String =
                page_base(CONTENT_BASE_META).unwrap_or_else(|| "/".to_string());
            static APP_BASE: String = page_base(APP_BASE_META).unwrap_or_default();
        }
        match self {
            Self::Content => CONTENT_BASE.with(String::clone),
            Self::App => APP_BASE.with(String::clone),
        }
    }
}

/// The `<meta>` name that moves the game's content, for a game under a URL
/// subpath or on another host.
const CONTENT_BASE_META: &str = "rge-asset-base";
/// The `<meta>` name that moves the program's files.
const APP_BASE_META: &str = "rge-app-base";

/// The `content` of `<meta name="{name}">`, ending in `/`; `None` when the
/// page has none or it is empty.
fn page_base(name: &str) -> Option<String> {
    let document = web_sys::window()?.document()?;
    let meta = document
        .query_selector(&format!("meta[name=\"{name}\"]"))
        .ok()??;
    let base = meta
        .get_attribute("content")
        .filter(|base| !base.is_empty())?;
    Some(if base.ends_with('/') {
        base
    } else {
        format!("{base}/")
    })
}

pub(super) fn url_under(base: String, path: &str) -> anyhow::Result<String> {
    if path.starts_with('/') || path.contains("://") {
        anyhow::bail!("asset paths must be workspace-relative, got {path:?}");
    }
    if path.split('/').any(|segment| segment == "..") {
        anyhow::bail!("asset paths may not contain '..', got {path:?}");
    }
    // Virtual names are literal filenames, not pre-escaped URLs. Encode UTF-8
    // bytes while preserving only path separators and URI-unreserved bytes.
    let mut url = base;
    for byte in path.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'/' | b'-' | b'_' | b'.' | b'~') {
            url.push(char::from(byte));
        } else {
            use std::fmt::Write;
            write!(&mut url, "%{byte:02X}").expect("writing to String cannot fail");
        }
    }
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asset_urls_preserve_literal_virtual_names() {
        assert_eq!(
            url_under("/".into(), "assets/icon#1?.png").unwrap(),
            "/assets/icon%231%3F.png"
        );
        assert_eq!(
            url_under("/".into(), "assets/100% café.png").unwrap(),
            "/assets/100%25%20caf%C3%A9.png"
        );
        assert_eq!(
            url_under("/".into(), "assets/%2e%2e/x.bin").unwrap(),
            "/assets/%252e%252e/x.bin"
        );
        assert_eq!(
            url_under("/".into(), "assets/a-b_c.~.png").unwrap(),
            "/assets/a-b_c.~.png"
        );
        assert!(url_under("/".into(), "../escape.png").is_err());
        assert_eq!(
            url_under("/games/castle/".into(), "mods/a.json").unwrap(),
            "/games/castle/mods/a.json"
        );
    }

    #[test]
    fn program_files_default_to_the_pages_directory() {
        assert_eq!(
            url_under(String::new(), "fonts/face.ttf").unwrap(),
            "fonts/face.ttf"
        );
        assert_eq!(
            url_under("pkg/".into(), "fonts/face.ttf").unwrap(),
            "pkg/fonts/face.ttf"
        );
    }
}
