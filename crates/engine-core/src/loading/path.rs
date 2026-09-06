//! Virtual asset paths and parent-relative dependency resolution.
//!
//! Asset paths are portable names inside the asset root, not host filesystem
//! paths. This module rejects URLs, absolute paths, backslashes, empty
//! components, and `..`, then resolves loader dependencies relative to their
//! parent asset path.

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

pub(crate) fn normalize_root_path(path: &str) -> Result<String> {
    normalize_virtual_path(path, None)
}

pub(crate) fn resolve_asset_path(parent_path: &str, path: AssetPath) -> Result<String> {
    match path {
        AssetPath::Root(path) => normalize_root_path(&path),
        AssetPath::Relative(path) => normalize_virtual_path(&path, Some(parent_path)),
    }
}

fn normalize_virtual_path(path: &str, parent_path: Option<&str>) -> Result<String> {
    if path.is_empty() {
        return Err(InvalidAssetPath {
            path: path.to_string(),
            reason: "path is empty",
        }
        .into());
    }
    if path.contains('\\') {
        return Err(InvalidAssetPath {
            path: path.to_string(),
            reason: "asset paths must use '/' separators",
        }
        .into());
    }
    let path = path.to_string();
    if path.starts_with('/') || path.contains("://") || path.starts_with("//") {
        return Err(InvalidAssetPath {
            path,
            reason: "host-absolute paths and URLs are not asset paths",
        }
        .into());
    }
    if path.len() > 2 && path.as_bytes()[1] == b':' {
        return Err(InvalidAssetPath {
            path,
            reason: "Windows absolute paths are not asset paths",
        }
        .into());
    }

    let mut parts = Vec::new();
    if let Some(parent) = parent_path {
        if let Some((directory, _)) = parent.rsplit_once('/') {
            parts.extend(directory.split('/').filter(|part| !part.is_empty()));
        }
    }
    for part in path.split('/') {
        match part {
            "" => {
                return Err(InvalidAssetPath {
                    path: path.clone(),
                    reason: "asset paths may not contain empty components",
                }
                .into())
            }
            "." => {}
            ".." => {
                return Err(InvalidAssetPath {
                    path: path.clone(),
                    reason: "asset paths may not contain '..'",
                }
                .into())
            }
            part => parts.push(part),
        }
    }
    if parts.is_empty() {
        return Err(InvalidAssetPath {
            path,
            reason: "path resolves to nothing",
        }
        .into());
    }
    Ok(parts.join("/"))
}
