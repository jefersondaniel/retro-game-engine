//! Synchronous content-root loading between frontend ticks.
//!
//! Requests are count-bounded, not time-bounded: one decode may still delay a
//! tick. Dependency reservations use the framework's owner-thread path.
use engine_core::{
    decode_load_request_with_deps, CompletedLoad, LoadChannels, LoadDependencyRequester, LoadDeps,
};
use std::{
    path::{Component, Path, PathBuf},
    sync::Arc,
};

pub(crate) struct LoadPump {
    root: PathBuf,
    channels: LoadChannels,
    deps: Arc<dyn LoadDependencyRequester>,
}
impl LoadPump {
    pub fn new(
        root: PathBuf,
        channels: LoadChannels,
        deps: Arc<dyn LoadDependencyRequester>,
    ) -> Self {
        Self {
            root,
            channels,
            deps,
        }
    }
    pub fn advance(&mut self) {
        for _ in 0..8 {
            let Ok(request) = self.channels.requests.try_recv() else {
                break;
            };
            let result =
                asset_path(&self.root, &request.path).and_then(|path| Ok(std::fs::read(path)?));
            let completed = match result {
                Ok(bytes) => decode_load_request_with_deps(
                    &request,
                    bytes,
                    LoadDeps::new(request.path.clone(), self.deps.clone()),
                ),
                Err(error) => CompletedLoad::failed_error(&request, error),
            };
            if self.channels.completions.send(completed).is_err() {
                break;
            }
        }
    }
}
fn asset_path(root: &Path, path: &str) -> anyhow::Result<PathBuf> {
    anyhow::ensure!(
        !path.is_empty() && !path.contains([':', '\\']) && !Path::new(path).is_absolute(),
        "asset path must be relative to the content root: {path}"
    );
    anyhow::ensure!(
        Path::new(path)
            .components()
            .all(|c| matches!(c, Component::Normal(_) | Component::CurDir)),
        "asset path escapes content root: {path}"
    );
    Ok(root.join(path))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn asset_paths_are_content_relative() {
        for path in [
            "../secret",
            "/secret",
            "C:\\secret",
            "https://host/file",
            "a/../../secret",
            "",
        ] {
            assert!(asset_path(Path::new("/content"), path).is_err());
        }
        assert_eq!(
            asset_path(Path::new("/content"), "images/sprite.png").unwrap(),
            Path::new("/content/images/sprite.png")
        );
    }
}

#[cfg(test)]
mod conformance_tests {
    use super::*;
    use engine_core::{
        host::RuntimeBuilder, Asset, AssetPath, BinaryAsset, Image, ImageData, Loader,
        RendererConfig, ResourceStatus, StreamPayload,
    };
    use std::io::Read;

    struct FixtureRoot(PathBuf);
    impl FixtureRoot {
        fn new() -> Self {
            static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
            let suffix = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
            let path = std::env::temp_dir()
                .join(format!("rge-libretro-load-{}-{suffix}", std::process::id()));
            std::fs::create_dir_all(path.join("scene")).unwrap();
            Self(path)
        }
    }
    impl Drop for FixtureRoot {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    struct Composite {
        image: Image,
        binary: BinaryAsset,
    }
    impl Asset for Composite {}
    struct CompositeLoader;
    impl Loader for CompositeLoader {
        type Output = Composite;
        fn extensions(&self) -> &'static [&'static str] {
            &["scene"]
        }
        fn load(&self, _: StreamPayload, deps: &LoadDeps) -> anyhow::Result<Self::Output> {
            Ok(Composite {
                image: deps.load_image(AssetPath::relative("child.pixel"))?,
                binary: deps.load_binary(AssetPath::relative("child.bin"))?,
            })
        }
    }
    struct PixelLoader;
    impl Loader for PixelLoader {
        type Output = ImageData;
        fn extensions(&self) -> &'static [&'static str] {
            &["pixel"]
        }
        fn load(&self, mut bytes: StreamPayload, _: &LoadDeps) -> anyhow::Result<ImageData> {
            let mut pixel = Vec::new();
            bytes.read_to_end(&mut pixel)?;
            ImageData::rgba8(1, 1, pixel)
        }
    }

    #[test]
    fn synchronous_composite_load_reserves_children_on_owner_thread() -> anyhow::Result<()> {
        let root = FixtureRoot::new();
        std::fs::write(root.0.join("scene/parent.scene"), [])?;
        std::fs::write(root.0.join("scene/child.pixel"), [255, 0, 0, 255])?;
        std::fs::write(root.0.join("scene/child.bin"), b"dependency")?;
        let mut builder = RuntimeBuilder::new()?;
        let mut assets = builder.take_assets()?;
        let mut renderer = builder.take_renderer(RendererConfig::default())?;
        assets.register_loader(CompositeLoader)?;
        assets.register_loader(PixelLoader)?;
        let channels = assets.load_channels().unwrap();
        let mut pump = LoadPump::new(root.0.clone(), channels, assets.dependency_requester());
        let handle = assets.load::<Composite>("scene/parent.scene");
        assert_eq!(assets.status(handle)?, ResourceStatus::Loading);
        pump.advance();
        assets.prepare()?;
        assets.prepare_renderer(&mut renderer)?;
        renderer.prepare()?;
        let parent = assets
            .get(handle)?
            .expect("parent completed without blocking on children");
        assert_eq!(renderer.image_status(parent.image)?, ResourceStatus::Ready);
        assert_eq!(assets.binary_status(parent.binary)?, ResourceStatus::Ready);
        let mut contents = String::new();
        assets
            .take_binary(parent.binary)?
            .read_to_string(&mut contents)?;
        assert_eq!(contents, "dependency");
        Ok(())
    }

    #[test]
    fn one_advance_is_request_bounded_and_missing_files_fail_their_handles() -> anyhow::Result<()> {
        let root = FixtureRoot::new();
        let mut builder = RuntimeBuilder::new()?;
        let mut assets = builder.take_assets()?;
        let channels = assets.load_channels().unwrap();
        let mut pump = LoadPump::new(root.0.clone(), channels, assets.dependency_requester());
        let handles: Vec<_> = (0..9)
            .map(|n| assets.load_binary(&format!("missing-{n}.bin")))
            .collect();
        pump.advance();
        assets.prepare()?;
        assert_eq!(
            handles
                .iter()
                .filter(|handle| assets.binary_status(**handle).unwrap() == ResourceStatus::Failed)
                .count(),
            8
        );
        assert_eq!(assets.binary_status(handles[8])?, ResourceStatus::Loading);
        pump.advance();
        assets.prepare()?;
        assert_eq!(assets.binary_status(handles[8])?, ResourceStatus::Failed);
        assert!(assets.binary_error(handles[8])?.is_some());
        Ok(())
    }
}
