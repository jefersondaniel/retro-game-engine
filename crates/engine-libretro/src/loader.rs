//! Libretro asset sources.
//!
//! Loads run on the shared `engine_core::host::load_workers` threads (ADR
//! 0039), so a large read or decode never stalls `retro_run`; the session
//! joins them on unload. The game's content is the directory holding the
//! `.rge` marker (or the frontend's system directory without content),
//! served by `DirectorySource`, which maps files for `load_binary_mapped`
//! (`engine_files`, ADR 0098). `user://` is `<system dir>/<storage id>/`,
//! where players put their own content; games without a storage id have
//! none. A core is one library with nothing shipped beside it, so there is
//! no `app://` (ADR 0074): such a request fails with
//! `AssetSourceUnavailable`, and a game compiles those files in instead.

use std::path::PathBuf;
use std::sync::Arc;

use engine_core::host::load_workers::HostSources;
use engine_core::AssetPathCase;
use engine_files::directory_source;

pub(crate) fn host_sources(
    root: PathBuf,
    user_root: Option<PathBuf>,
    case: AssetPathCase,
) -> HostSources {
    HostSources {
        content: Arc::new(directory_source(root, case)),
        user: user_root.map(|root| {
            Arc::new(directory_source(root, case)) as Arc<dyn engine_core::AssetSource>
        }),
        app: None,
    }
}

#[cfg(test)]
mod conformance_tests {
    use super::*;
    use engine_core::host::load_workers::LoadWorkerPool;
    use engine_core::{
        host::RuntimeBuilder, Asset, AssetPath, Assets, BinaryAsset, Image, ImageData, LoadDeps,
        Loader, RendererConfig, ResourceStatus, StreamPayload,
    };
    use std::io::Read;
    use std::time::{Duration, Instant};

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
                binary: deps.load_binary(AssetPath::relative("../scene/child.bin"))?,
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

    /// Run frames until `done` or a generous timeout; loads are on threads.
    fn frames_until(assets: &mut Assets, mut done: impl FnMut(&mut Assets) -> bool) {
        let deadline = Instant::now() + Duration::from_secs(10);
        while !done(assets) {
            assert!(Instant::now() < deadline, "loads did not finish");
            std::thread::sleep(Duration::from_millis(5));
            assets.prepare().unwrap();
        }
    }

    #[test]
    fn threaded_composite_load_reserves_children_on_owner_thread() -> anyhow::Result<()> {
        let root = FixtureRoot::new();
        std::fs::write(root.0.join("scene/Parent.scene"), [])?;
        std::fs::write(root.0.join("scene/child.pixel"), [255, 0, 0, 255])?;
        std::fs::write(root.0.join("scene/child.bin"), b"dependency")?;
        let mut builder = RuntimeBuilder::new()?;
        let mut assets = builder.take_assets()?;
        let mut renderer = builder.take_renderer(RendererConfig::default())?;
        assets.set_path_case(AssetPathCase::Insensitive);
        assets.register_loader(CompositeLoader)?;
        assets.register_loader(PixelLoader)?;
        let channels = assets.load_channels().unwrap();
        let handle = assets.load::<Composite>("SCENE/parent.scene");
        let _pool = LoadWorkerPool::start(
            "test",
            channels.requests,
            channels.completions,
            assets.dependency_requester(),
            host_sources(root.0.clone(), None, AssetPathCase::Insensitive),
        )?;
        frames_until(&mut assets, |assets| {
            assets.status(handle).unwrap() != ResourceStatus::Loading
        });
        let (image, binary) = {
            let parent = assets.get(handle)?.expect("parent completed");
            (parent.image, parent.binary)
        };
        frames_until(&mut assets, |assets| {
            assets.binary_status(binary).unwrap() == ResourceStatus::Ready
        });
        assets.prepare_renderer(&mut renderer)?;
        renderer.prepare()?;
        assert_eq!(renderer.image_status(image)?, ResourceStatus::Ready);
        assert_eq!(assets.take_binary(binary)?, b"dependency");
        Ok(())
    }

    #[test]
    fn mapped_loads_of_content_and_user_files_are_mappings() -> anyhow::Result<()> {
        let root = FixtureRoot::new();
        let user = FixtureRoot::new();
        std::fs::write(root.0.join("scene/archive.bin"), b"content")?;
        std::fs::write(user.0.join("scene/archive.bin"), b"player")?;
        let mut builder = RuntimeBuilder::new()?;
        let mut assets = builder.take_assets()?;
        let channels = assets.load_channels().unwrap();
        let content = assets.load_binary_mapped("scene/archive.bin");
        let players = assets.load_binary_mapped("user://scene/archive.bin");
        let _pool = LoadWorkerPool::start(
            "test",
            channels.requests,
            channels.completions,
            assets.dependency_requester(),
            host_sources(root.0.clone(), Some(user.0.clone()), AssetPathCase::Exact),
        )?;
        frames_until(&mut assets, |assets| {
            [content, players]
                .iter()
                .all(|binary| assets.binary_status(*binary).unwrap() == ResourceStatus::Ready)
        });
        let content = assets.take_binary_mapped(content)?;
        let players = assets.take_binary_mapped(players)?;
        assert!(content.is_mapped() && players.is_mapped());
        assert_eq!(
            (&content[..], &players[..]),
            (&b"content"[..], &b"player"[..])
        );
        Ok(())
    }

    #[test]
    fn missing_files_fail_their_handles() -> anyhow::Result<()> {
        let root = FixtureRoot::new();
        let mut builder = RuntimeBuilder::new()?;
        let mut assets = builder.take_assets()?;
        let channels = assets.load_channels().unwrap();
        let handles: Vec<_> = (0..9)
            .map(|n| assets.load_binary(&format!("missing-{n}.bin")))
            .collect();
        let _pool = LoadWorkerPool::start(
            "test",
            channels.requests,
            channels.completions,
            assets.dependency_requester(),
            host_sources(root.0.clone(), None, AssetPathCase::Exact),
        )?;
        frames_until(&mut assets, |assets| {
            handles
                .iter()
                .all(|handle| assets.binary_status(*handle).unwrap() == ResourceStatus::Failed)
        });
        assert!(assets.binary_error(handles[8])?.is_some());
        Ok(())
    }
}
