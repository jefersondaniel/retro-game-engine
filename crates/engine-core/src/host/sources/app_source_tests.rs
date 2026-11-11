//! `app://`: files shipped with the program, apart from its content
//! (ADR 0074).

use super::*;
use crate::host::{serve_request, RuntimeBuilder, ServedSources};
use crate::{
    AssetNotFound, AssetSourceUnavailable, Assets, LoadChannels, LoadDeps, ResourceStatus,
};

struct TempDir(std::path::PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let path =
            std::env::temp_dir().join(format!("rge-app-source-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&path);
        std::fs::create_dir_all(path.join("content/fonts")).unwrap();
        std::fs::create_dir_all(path.join("app/fonts")).unwrap();
        std::fs::write(path.join("content/fonts/face.ttf"), b"content").unwrap();
        std::fs::write(path.join("app/fonts/face.ttf"), b"app").unwrap();
        Self(path)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pump(assets: &mut Assets, channels: &LoadChannels, sources: ServedSources<'_>) {
    while let Ok(request) = channels.requests.try_recv() {
        let deps = LoadDeps::new(request.path.clone(), assets.dependency_requester());
        channels
            .completions
            .send(serve_request(&request, sources, deps))
            .unwrap();
    }
    assets.prepare().unwrap();
}

#[test]
fn app_files_load_from_their_own_root_not_the_contents() -> anyhow::Result<()> {
    let dir = TempDir::new("roots");
    let content = DirectorySource::new(dir.0.join("content"), AssetPathCase::Exact);
    let app = DirectorySource::new(dir.0.join("app"), AssetPathCase::Exact);
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let channels = assets.load_channels().unwrap();
    let from_app = assets.load_binary("app://fonts/face.ttf");
    let from_content = assets.load_binary("fonts/face.ttf");
    let missing = assets.load_binary("app://fonts/other.ttf");
    let sources = ServedSources {
        content: &content,
        user: None,
        app: Some(&app),
    };
    pump(&mut assets, &channels, sources);

    assert_eq!(assets.take_binary(from_app)?, b"app");
    assert_eq!(assets.take_binary(from_content)?, b"content");
    let error = assets.binary_error(missing)?.expect("failed");
    let not_found = error.downcast_ref::<AssetNotFound>().expect("not found");
    assert_eq!(not_found.path, "app://fonts/other.ttf");
    Ok(())
}

#[test]
fn a_host_without_app_files_says_so_instead_of_a_missing_file() -> anyhow::Result<()> {
    let dir = TempDir::new("unavailable");
    let content = DirectorySource::new(dir.0.join("content"), AssetPathCase::Exact);
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let channels = assets.load_channels().unwrap();
    let font = assets.load_binary("app://fonts/face.ttf");
    pump(&mut assets, &channels, ServedSources::content(&content));

    assert_eq!(assets.binary_status(font)?, ResourceStatus::Failed);
    let error = assets.binary_error(font)?.expect("failed");
    let unavailable = error
        .downcast_ref::<AssetSourceUnavailable>()
        .expect("unavailable source");
    assert_eq!(unavailable.path, "app://fonts/face.ttf");
    assert_eq!(unavailable.source_name, "app");
    assert!(!error.is::<AssetNotFound>());
    Ok(())
}

#[test]
fn a_game_cannot_mount_its_own_app_source() -> anyhow::Result<()> {
    let dir = TempDir::new("mount");
    let mut builder = RuntimeBuilder::new()?;
    let mut assets = builder.take_assets()?;
    let error = assets
        .mount("app", DirectorySource::new(&dir.0, AssetPathCase::Exact))
        .unwrap_err();
    assert!(error.to_string().contains("reserved"), "{error}");
    Ok(())
}
