//! A mapped load is file-backed memory, not heap (ADR 0098), measured on
//! Linux from `/proc/self/status`: loading and reading a 48 MiB file with
//! `load_binary_mapped` through the load workers raises `RssFile` by about
//! the file and leaves `RssAnon` where it was, and `load_binary` of the same
//! file raises `RssAnon` instead.
//!
//! One test in its own binary, so no other test's allocations move the
//! numbers. The file is written under Cargo's target directory, not the
//! system temporary directory, which can itself be memory. Run with
//! `--nocapture` to see the numbers.

#![cfg(target_os = "linux")]

use std::time::{Duration, Instant};

use engine_core::host::load_workers::{HostSources, LoadWorkerPool};
use engine_core::host::RuntimeBuilder;
use engine_core::{AssetPathCase, Assets, BinaryAsset, ResourceStatus};

const MIB: u64 = 1 << 20;
const FILE_BYTES: usize = 48 << 20;

/// `RssAnon` and `RssFile` of this process, in bytes.
fn resident() -> (u64, u64) {
    let status = std::fs::read_to_string("/proc/self/status").unwrap();
    let field = |name: &str| {
        let line = status
            .lines()
            .find(|line| line.starts_with(name))
            .unwrap_or_else(|| panic!("no {name} in /proc/self/status"));
        let kib: u64 = line.split_whitespace().nth(1).unwrap().parse().unwrap();
        kib * 1024
    };
    (field("RssAnon:"), field("RssFile:"))
}

fn wait_ready(assets: &mut Assets, binary: BinaryAsset) {
    let deadline = Instant::now() + Duration::from_secs(20);
    while assets.binary_status(binary).unwrap() == ResourceStatus::Loading {
        assert!(Instant::now() < deadline, "the load did not finish");
        std::thread::sleep(Duration::from_millis(2));
        assets.prepare().unwrap();
    }
    assert_eq!(assets.binary_status(binary).unwrap(), ResourceStatus::Ready);
}

/// Touch every page, as a game decoding from the file would.
fn read_all(bytes: &[u8]) -> u64 {
    bytes
        .iter()
        .step_by(4096)
        .map(|&byte| u64::from(byte))
        .sum()
}

#[test]
fn a_mapped_load_is_file_backed_and_a_whole_load_is_heap() {
    let root = std::path::Path::new(env!("CARGO_TARGET_TMPDIR")).join("resident-memory");
    std::fs::create_dir_all(&root).unwrap();
    let contents: Vec<u8> = (0..FILE_BYTES).map(|n| (n % 251) as u8 + 1).collect();
    std::fs::write(root.join("large.pak"), &contents).unwrap();
    drop(contents);

    let mut builder = RuntimeBuilder::new().unwrap();
    let mut assets = builder.take_assets().unwrap();
    let channels = assets.load_channels().unwrap();
    let _pool = LoadWorkerPool::start(
        "resident-memory",
        channels.requests,
        channels.completions,
        assets.dependency_requester(),
        HostSources {
            content: std::sync::Arc::new(engine_files::directory_source(
                &root,
                AssetPathCase::Exact,
            )),
            user: None,
            app: None,
        },
    )
    .unwrap();

    let (anon_before, file_before) = resident();
    let mapped = assets.load_binary_mapped("large.pak");
    wait_ready(&mut assets, mapped);
    let bytes = assets.take_binary_mapped(mapped).unwrap();
    assert!(bytes.is_mapped());
    assert!(read_all(&bytes) > 0);
    let (anon_mapped, file_mapped) = resident();
    let anon_growth = anon_mapped.saturating_sub(anon_before);
    let file_growth = file_mapped.saturating_sub(file_before);
    println!(
        "mapped {} MiB: RssAnon +{:.1} MiB, RssFile +{:.1} MiB",
        FILE_BYTES as u64 / MIB,
        anon_growth as f64 / MIB as f64,
        file_growth as f64 / MIB as f64
    );
    assert!(
        file_growth >= FILE_BYTES as u64 * 9 / 10,
        "the file's pages are file-backed: +{file_growth} bytes"
    );
    assert!(
        anon_growth < 4 * MIB,
        "the heap did not take the file: +{anon_growth} bytes"
    );
    drop(bytes);
    assets.unload_binary(mapped).unwrap();
    let (_, file_released) = resident();
    println!(
        "released: RssFile {:+.1} MiB from before the load",
        (file_released as f64 - file_before as f64) / MIB as f64
    );
    assert!(
        file_released < file_before + 4 * MIB,
        "the mapping was released"
    );

    let (anon_before, _) = resident();
    let whole = assets.load_binary("large.pak");
    wait_ready(&mut assets, whole);
    let heap = assets.take_binary(whole).unwrap();
    assert!(read_all(&heap) > 0);
    let (anon_whole, _) = resident();
    let anon_growth = anon_whole.saturating_sub(anon_before);
    println!(
        "load_binary {} MiB: RssAnon +{:.1} MiB",
        FILE_BYTES as u64 / MIB,
        anon_growth as f64 / MIB as f64
    );
    assert!(
        anon_growth >= FILE_BYTES as u64 * 9 / 10,
        "a whole read is heap"
    );
    drop(heap);
    let _ = std::fs::remove_dir_all(&root);
}
