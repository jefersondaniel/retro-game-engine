//! Virtual asset paths and parent-relative dependency resolution.
//!
//! An asset path is `[source "://"] path` (ADR 0039): no prefix names the
//! game's own content, `user://` the player's, and any other prefix a source
//! the game mounted. Paths are portable names, not host filesystem paths.
//! This module rejects URLs, absolute paths, backslashes, and empty
//! components; resolves `.` and `..` (which may not leave the source); and
//! resolves loader dependencies relative to their parent, in the parent's
//! source. Hosts receive normalized paths and split off the source with
//! [`split_source`].

use crate::Result;

#[derive(Debug, thiserror::Error)]
#[error("invalid asset path {path:?}: {reason}")]
pub struct InvalidAssetPath {
    pub path: String,
    pub reason: &'static str,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AssetPath {
    Relative(String),
    Root(String),
}

impl AssetPath {
    pub fn relative(path: impl Into<String>) -> Self {
        Self::Relative(path.into())
    }

    pub fn root(path: impl Into<String>) -> Self {
        Self::Root(path.into())
    }
}

/// How hosts match path components against stored names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AssetPathCase {
    /// `Hero.png` and `hero.png` are different files.
    #[default]
    Exact,
    /// Each component matches regardless of case, as on Windows. An exact
    /// match wins; several names that differ only in case are an error.
    /// Requests for the same file in different cases share one handle.
    Insensitive,
}

/// The source prefix reserved for content the player supplies.
pub const USER_SOURCE: &str = "user";

/// The source prefix reserved for files shipped with the program, apart from
/// its content (ADR 0074).
pub const APP_SOURCE: &str = "app";

pub(crate) fn normalize_root_path(path: &str) -> Result<String> {
    normalize_virtual_path(path, None)
}

pub(crate) fn resolve_asset_path(parent_path: &str, path: AssetPath) -> Result<String> {
    match path {
        AssetPath::Root(path) => normalize_root_path(&path),
        AssetPath::Relative(path) => normalize_virtual_path(&path, Some(parent_path)),
    }
}

/// Split a normalized path into its source name (`None` for the game's
/// content) and the path inside that source.
pub fn split_source(path: &str) -> (Option<&str>, &str) {
    match path.split_once("://") {
        Some((source, rest)) => (Some(source), rest),
        None => (None, path),
    }
}

/// The deduplication key for a normalized path under `case`.
pub(crate) fn dedup_key(path: &str, case: AssetPathCase) -> String {
    match case {
        AssetPathCase::Exact => path.to_string(),
        AssetPathCase::Insensitive => path.to_lowercase(),
    }
}

fn invalid(path: &str, reason: &'static str) -> anyhow::Error {
    InvalidAssetPath {
        path: path.to_string(),
        reason,
    }
    .into()
}

fn normalize_virtual_path(path: &str, parent_path: Option<&str>) -> Result<String> {
    if path.is_empty() {
        return Err(invalid(path, "path is empty"));
    }
    if path.contains('\\') {
        return Err(invalid(path, "asset paths must use '/' separators"));
    }
    let (source, inner) = match path.split_once("://") {
        Some((source, inner)) => {
            if !valid_source_name(source) {
                return Err(invalid(
                    path,
                    "a source name is two or more lowercase letters, digits, or '-'",
                ));
            }
            (Some(source), inner)
        }
        None => (None, path),
    };
    if inner.starts_with('/') || inner.contains("://") {
        return Err(invalid(
            path,
            "host-absolute paths and URLs are not asset paths",
        ));
    }
    if inner.len() > 1 && inner.as_bytes()[1] == b':' {
        return Err(invalid(path, "Windows absolute paths are not asset paths"));
    }

    // A root path names its own source; a relative one inherits the
    // parent's source and starts from the parent's directory.
    let (source, mut parts) = match (source, parent_path) {
        (Some(source), _) => (Some(source), Vec::new()),
        (None, None) => (None, Vec::new()),
        (None, Some(parent)) => {
            let (parent_source, parent_inner) = split_source(parent);
            let mut parts = Vec::new();
            if let Some((directory, _)) = parent_inner.rsplit_once('/') {
                parts.extend(directory.split('/').filter(|part| !part.is_empty()));
            }
            (parent_source, parts)
        }
    };
    for part in inner.split('/') {
        match part {
            "" => {
                return Err(invalid(
                    path,
                    "asset paths may not contain empty components",
                ))
            }
            "." => {}
            ".." => {
                if parts.pop().is_none() {
                    return Err(invalid(path, "'..' leaves the source's root"));
                }
            }
            part => parts.push(part),
        }
    }
    if parts.is_empty() {
        return Err(invalid(path, "path resolves to nothing"));
    }
    let joined = parts.join("/");
    Ok(match source {
        Some(source) => format!("{source}://{joined}"),
        None => joined,
    })
}

/// Like a path, but the root of a source (`""` or `user://`) is allowed:
/// directory listings may name it.
pub(crate) fn normalize_directory_path(path: &str) -> Result<String> {
    let trimmed = path.trim_end_matches('/');
    if trimmed.is_empty() || trimmed == "." {
        return Ok(String::new());
    }
    if let Some(source) = trimmed.strip_suffix(':') {
        // `user://` trimmed of its slashes.
        if valid_source_name(source) {
            return Ok(format!("{source}://"));
        }
    }
    normalize_root_path(trimmed)
}

pub(crate) fn valid_source_name(name: &str) -> bool {
    name.len() >= 2
        && name
            .bytes()
            .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dot_dot_moves_up_inside_the_source() {
        assert_eq!(normalize_root_path("a/b/../c.png").unwrap(), "a/c.png");
        assert_eq!(
            normalize_root_path("user://mods/castle/../forest/forest.json").unwrap(),
            "user://mods/forest/forest.json"
        );
        assert!(normalize_root_path("../a.png").is_err());
        assert!(normalize_root_path("user://a/../../b").is_err());
    }

    #[test]
    fn relative_dependencies_stay_in_the_parent_source() {
        let resolve = |parent, path: &str| resolve_asset_path(parent, AssetPath::relative(path));
        assert_eq!(
            resolve("user://mods/castle/castle.json", "castle.pak").unwrap(),
            "user://mods/castle/castle.pak"
        );
        assert_eq!(
            resolve("user://mods/castle/castle.json", "../../data/common.ogg").unwrap(),
            "user://data/common.ogg"
        );
        assert!(resolve("user://castle.json", "../x").is_err());
        assert_eq!(resolve("data/a.json", "b.png").unwrap(), "data/b.png");
        assert_eq!(
            resolve_asset_path("user://a.json", AssetPath::root("pack://b.png")).unwrap(),
            "pack://b.png"
        );
    }

    #[test]
    fn rejects_hosts_paths_urls_and_bad_source_names() {
        for path in [
            "",
            "/abs.png",
            "C:/abs.png",
            "a\\b.png",
            "a//b.png",
            "user:///abs",
            "User://a",
            "x://a",
            "pack://a://b",
            "://example.test/a.png",
        ] {
            assert!(normalize_root_path(path).is_err(), "{path:?}");
        }
    }

    #[test]
    fn directories_may_name_a_source_root() {
        assert_eq!(normalize_directory_path("").unwrap(), "");
        assert_eq!(normalize_directory_path("user://").unwrap(), "user://");
        assert_eq!(normalize_directory_path("mods/").unwrap(), "mods");
        assert_eq!(
            normalize_directory_path("user://mods").unwrap(),
            "user://mods"
        );
    }

    #[test]
    fn insensitive_keys_fold_case() {
        assert_eq!(
            dedup_key("user://Mods/CASTLE.json", AssetPathCase::Insensitive),
            "user://mods/castle.json"
        );
        assert_eq!(dedup_key("A.png", AssetPathCase::Exact), "A.png");
    }
}
