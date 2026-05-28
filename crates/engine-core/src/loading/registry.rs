//! Custom loader trait objects and extension/type dispatch registry.
//!
//! This module owns only game/plugin supplied loaders: type erasure,
//! `(extension, output TypeId)` duplicate checks, and lookup for request
//! construction. It does not fetch bytes, normalize asset paths, or settle
//! completions into asset stores.

use std::any::{Any, TypeId};
use std::collections::HashMap;
use std::sync::{Arc, RwLock};

use super::{LoadDeps, StreamPayload};
use crate::{Asset, Result};

pub trait Loader: Send + Sync + 'static {
    type Output: Asset;

    fn extensions(&self) -> &'static [&'static str];
    fn load(&self, stream: StreamPayload, deps: &LoadDeps) -> Result<Self::Output>;
}

trait ErasedLoader: Send + Sync {
    fn load_erased(
        &self,
        stream: StreamPayload,
        deps: &LoadDeps,
    ) -> Result<Box<dyn Any + Send + Sync>>;
}

impl<L: Loader> ErasedLoader for L {
    fn load_erased(
        &self,
        stream: StreamPayload,
        deps: &LoadDeps,
    ) -> Result<Box<dyn Any + Send + Sync>> {
        Ok(Box::new(self.load(stream, deps)?))
    }
}

#[derive(Clone)]
pub struct BoxedLoader {
    inner: Arc<dyn ErasedLoader>,
    output_type: TypeId,
    output_name: &'static str,
    loader_name: &'static str,
    extensions: &'static [&'static str],
}

impl BoxedLoader {
    pub fn new<L: Loader>(loader: L) -> Self {
        let extensions = loader.extensions();
        Self {
            inner: Arc::new(loader),
            output_type: TypeId::of::<L::Output>(),
            output_name: std::any::type_name::<L::Output>(),
            loader_name: std::any::type_name::<L>(),
            extensions,
        }
    }

    pub fn extensions(&self) -> &'static [&'static str] {
        self.extensions
    }

    pub fn output_type(&self) -> TypeId {
        self.output_type
    }

    pub fn output_name(&self) -> &'static str {
        self.output_name
    }

    pub fn loader_name(&self) -> &'static str {
        self.loader_name
    }

    pub(super) fn load(
        &self,
        stream: StreamPayload,
        deps: &LoadDeps,
    ) -> Result<Box<dyn Any + Send + Sync>> {
        self.inner.load_erased(stream, deps)
    }
}

impl std::fmt::Debug for BoxedLoader {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BoxedLoader")
            .field("loader_name", &self.loader_name)
            .field("output_name", &self.output_name)
            .field("extensions", &self.extensions)
            .finish()
    }
}

#[derive(Clone, Default)]
pub struct DecoderRegistry {
    loaders: Arc<RwLock<HashMap<LoaderKey, BoxedLoader>>>,
}

impl DecoderRegistry {
    pub fn register_boxed(&self, loader: BoxedLoader) -> Result<()> {
        let mut keys = Vec::new();
        for extension in loader.extensions() {
            keys.push(LoaderKey {
                extension: normalize_extension(extension)?,
                output_type: loader.output_type(),
            });
        }
        let mut loaders = self.loaders.write().expect("decoder registry poisoned");
        for key in &keys {
            if loaders.contains_key(&key) {
                anyhow::bail!(DuplicateLoaderRegistration {
                    extension: key.extension.clone(),
                    output: loader.output_name(),
                });
            }
        }
        for key in keys {
            loaders.insert(key, loader.clone());
        }
        Ok(())
    }

    pub fn loader_for<T: Asset>(&self, path: &str) -> Result<BoxedLoader> {
        self.loader_for_type(path, TypeId::of::<T>(), std::any::type_name::<T>())
    }

    pub fn loader_for_type(
        &self,
        path: &str,
        output_type: TypeId,
        output_name: &'static str,
    ) -> Result<BoxedLoader> {
        let extension = path_extension(path)?;
        let loaders = self.loaders.read().expect("decoder registry poisoned");
        loaders
            .get(&LoaderKey {
                extension: extension.clone(),
                output_type,
            })
            .cloned()
            .ok_or_else(|| {
                MissingLoader {
                    path: path.to_string(),
                    extension,
                    output: output_name,
                }
                .into()
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
struct LoaderKey {
    extension: String,
    output_type: TypeId,
}

#[derive(Debug, thiserror::Error)]
#[error("loader already registered for .{extension} as {output}")]
pub struct DuplicateLoaderRegistration {
    pub extension: String,
    pub output: &'static str,
}

#[derive(Debug, thiserror::Error)]
#[error("no loader registered for {path:?} (extension .{extension}) as {output}")]
pub struct MissingLoader {
    pub path: String,
    pub extension: String,
    pub output: &'static str,
}

fn normalize_extension(extension: &str) -> Result<String> {
    let extension = extension.trim_start_matches('.').to_ascii_lowercase();
    if extension.is_empty() || extension.contains('/') || extension.contains('\\') {
        anyhow::bail!("invalid loader extension {extension:?}");
    }
    Ok(extension)
}

fn path_extension(path: &str) -> Result<String> {
    let extension = path
        .rsplit('/')
        .next()
        .and_then(|name| name.rsplit_once('.').map(|(_, extension)| extension))
        .unwrap_or_default();
    normalize_extension(extension)
}
