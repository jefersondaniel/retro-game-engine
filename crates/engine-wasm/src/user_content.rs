//! `user://` in the browser: player content in the origin private file
//! system (ADR 0039).
//!
//! Each game keeps its files under `rge-user-content/<storage id>/` (or
//! `default/` without an id) in `navigator.storage.getDirectory()`, so they
//! survive reloads and never reach the server. Players add files through
//! `HostEffect::ImportUserContent`, which opens a file or folder picker on
//! the next user gesture, or by dropping files on the canvas. Each finished
//! import bumps a revision that the runtime reports through
//! `Assets::user_content_revision`. Reads, ranged reads, probes, and listings
//! walk directory handles, folding case per component when the game asks.
//! Browsers without the origin private file system fail `user://` loads.

use std::cell::Cell;
use std::ops::Range;
use std::rc::Rc;

use engine_core::host::check_range_start;
use engine_core::{AssetEntry, AssetNotFound, AssetPathCase, BinaryRange, UserContentImport};
use js_sys::{Array, Reflect, Uint8Array};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    Blob, DragEvent, EventTarget, File, FileList, FileSystemDirectoryHandle, FileSystemFileHandle,
    FileSystemGetDirectoryOptions, FileSystemGetFileOptions, FileSystemHandle,
    FileSystemHandleKind, FileSystemWritableFileStream, HtmlCanvasElement, HtmlInputElement,
};

use crate::browser::{EventListener, UserGestures};

const ROOT_DIRECTORY: &str = "rge-user-content";
const OPEN_PICKER: &str = "import-user-content";

fn js(context: &str) -> impl Fn(JsValue) -> anyhow::Error + '_ {
    move |error| anyhow::anyhow!("{context}: {error:?}")
}

/// The game's `user://` directory, created on first use.
async fn game_root(game: &str) -> anyhow::Result<FileSystemDirectoryHandle> {
    let window = web_sys::window().ok_or_else(|| anyhow::anyhow!("window is unavailable"))?;
    let storage = window.navigator().storage();
    let root = JsFuture::from(storage.get_directory()).await.map_err(js(
        "this browser has no origin private file system for user:// content",
    ))?;
    let root: FileSystemDirectoryHandle = root.unchecked_into();
    let base = subdirectory(&root, ROOT_DIRECTORY, true).await?;
    subdirectory(&base, game, true).await
}

async fn subdirectory(
    parent: &FileSystemDirectoryHandle,
    name: &str,
    create: bool,
) -> anyhow::Result<FileSystemDirectoryHandle> {
    let options = FileSystemGetDirectoryOptions::new();
    options.set_create(create);
    let handle = JsFuture::from(parent.get_directory_handle_with_options(name, &options))
        .await
        .map_err(js("opening a user:// directory failed"))?;
    Ok(handle.unchecked_into())
}

/// The entries of `directory`: names and handles.
async fn entries(
    directory: &FileSystemDirectoryHandle,
) -> anyhow::Result<Vec<(String, FileSystemHandle)>> {
    let iterator = directory.entries();
    let mut entries = Vec::new();
    loop {
        let step = JsFuture::from(iterator.next().map_err(js("listing user:// failed"))?)
            .await
            .map_err(js("listing user:// failed"))?;
        if Reflect::get(&step, &"done".into())
            .ok()
            .and_then(|done| done.as_bool())
            .unwrap_or(true)
        {
            return Ok(entries);
        }
        let pair: Array = Reflect::get(&step, &"value".into())
            .map_err(js("listing user:// failed"))?
            .unchecked_into();
        if let Some(name) = pair.get(0).as_string() {
            entries.push((name, pair.get(1).unchecked_into()));
        }
    }
}

/// The child `name` of `directory`: an exact match, or under
/// `Insensitive` the single entry whose name folds to the same.
async fn child(
    directory: &FileSystemDirectoryHandle,
    name: &str,
    case: AssetPathCase,
) -> anyhow::Result<Option<FileSystemHandle>> {
    if let Ok(file) = JsFuture::from(directory.get_file_handle(name)).await {
        return Ok(Some(file.unchecked_into()));
    }
    if let Ok(dir) = JsFuture::from(directory.get_directory_handle(name)).await {
        return Ok(Some(dir.unchecked_into()));
    }
    if case == AssetPathCase::Exact {
        return Ok(None);
    }
    let folded = name.to_lowercase();
    let mut matches = entries(directory)
        .await?
        .into_iter()
        .filter(|(entry, _)| entry.to_lowercase() == folded);
    let first = matches.next();
    if let Some((second, _)) = matches.next() {
        anyhow::bail!(
            "user:// name {name:?} matches both {:?} and {second:?} when case is ignored",
            first.as_ref().map(|(name, _)| name)
        );
    }
    Ok(first.map(|(_, handle)| handle))
}

/// The handle at `path` (`""` for the root), or `None`.
async fn locate(
    root: FileSystemDirectoryHandle,
    path: &str,
    case: AssetPathCase,
) -> anyhow::Result<Option<FileSystemHandle>> {
    let mut current: FileSystemHandle = root.unchecked_into();
    if path.is_empty() {
        return Ok(Some(current));
    }
    for component in path.split('/') {
        if current.kind() != FileSystemHandleKind::Directory {
            return Ok(None);
        }
        let directory: &FileSystemDirectoryHandle = current.unchecked_ref();
        match child(directory, component, case).await? {
            Some(next) => current = next,
            None => return Ok(None),
        }
    }
    Ok(Some(current))
}

async fn file_at(game: &str, path: &str, case: AssetPathCase) -> anyhow::Result<File> {
    let handle = locate(game_root(game).await?, path, case)
        .await?
        .filter(|handle| handle.kind() == FileSystemHandleKind::File)
        .ok_or_else(|| AssetNotFound::new(path).hint("not in the browser's user:// storage"))?;
    let file: &FileSystemFileHandle = handle.unchecked_ref();
    Ok(JsFuture::from(file.get_file())
        .await
        .map_err(js("opening a user:// file failed"))?
        .unchecked_into())
}

async fn blob_bytes(blob: &Blob) -> anyhow::Result<Vec<u8>> {
    let buffer = JsFuture::from(blob.array_buffer())
        .await
        .map_err(js("reading a user:// file failed"))?;
    Ok(Uint8Array::new(&buffer).to_vec())
}

pub(crate) async fn read(game: &str, path: &str, case: AssetPathCase) -> anyhow::Result<Vec<u8>> {
    let file = file_at(game, path, case).await?;
    blob_bytes(&file).await
}

pub(crate) async fn read_range(
    game: &str,
    path: &str,
    range: Range<u64>,
    case: AssetPathCase,
) -> anyhow::Result<BinaryRange> {
    let file = file_at(game, path, case).await?;
    let size = file.size() as u64;
    check_range_start(path, &range, size)?;
    let end = range.end.min(size).max(range.start);
    let part = file
        .slice_with_f64_and_f64(range.start as f64, end as f64)
        .map_err(js("slicing a user:// file failed"))?;
    let bytes = blob_bytes(&part).await?;
    Ok(BinaryRange::new(range.start, bytes).with_file_length(size))
}

async fn entry(name: String, handle: &FileSystemHandle) -> anyhow::Result<AssetEntry> {
    if handle.kind() == FileSystemHandleKind::Directory {
        return Ok(AssetEntry::directory(name));
    }
    let file: &FileSystemFileHandle = handle.unchecked_ref();
    let file: File = JsFuture::from(file.get_file())
        .await
        .map_err(js("opening a user:// file failed"))?
        .unchecked_into();
    Ok(AssetEntry::file(name, file.size() as u64))
}

pub(crate) async fn probe(
    game: &str,
    path: &str,
    case: AssetPathCase,
) -> anyhow::Result<Option<AssetEntry>> {
    let Some(handle) = locate(game_root(game).await?, path, case).await? else {
        return Ok(None);
    };
    Ok(Some(entry(handle.name(), &handle).await?))
}

pub(crate) async fn list(
    game: &str,
    path: &str,
    case: AssetPathCase,
) -> anyhow::Result<Vec<AssetEntry>> {
    let handle = locate(game_root(game).await?, path, case)
        .await?
        .filter(|handle| handle.kind() == FileSystemHandleKind::Directory)
        .ok_or_else(|| {
            AssetNotFound::new(path).hint("no such directory in the browser's user:// storage")
        })?;
    let mut listed = Vec::new();
    for (name, handle) in entries(handle.unchecked_ref()).await? {
        listed.push(entry(name, &handle).await?);
    }
    Ok(listed)
}

/// Copy `file` to `relative` (a `/`-separated path) under the game root.
async fn write(
    root: &FileSystemDirectoryHandle,
    relative: &str,
    file: &File,
) -> anyhow::Result<()> {
    let parts: Vec<&str> = relative
        .split('/')
        .filter(|part| !part.is_empty() && *part != "." && *part != "..")
        .collect();
    let (name, directories) = parts
        .split_last()
        .ok_or_else(|| anyhow::anyhow!("imported file has no name"))?;
    let mut directory = root.clone();
    for part in directories {
        directory = subdirectory(&directory, part, true).await?;
    }
    let options = FileSystemGetFileOptions::new();
    options.set_create(true);
    let handle: FileSystemFileHandle =
        JsFuture::from(directory.get_file_handle_with_options(name, &options))
            .await
            .map_err(js("creating a user:// file failed"))?
            .unchecked_into();
    let writable: FileSystemWritableFileStream = JsFuture::from(handle.create_writable())
        .await
        .map_err(js("this browser cannot write user:// files"))?
        .unchecked_into();
    JsFuture::from(
        writable
            .write_with_blob(file)
            .map_err(js("writing a user:// file failed"))?,
    )
    .await
    .map_err(js("writing a user:// file failed"))?;
    JsFuture::from(writable.close())
        .await
        .map_err(js("finishing a user:// file failed"))?;
    Ok(())
}

/// Imports into `user://` from pickers and drops.
#[derive(Clone)]
pub(crate) struct UserContentImporter {
    game: Rc<str>,
    gestures: UserGestures,
    revision: Rc<Cell<u64>>,
}

impl UserContentImporter {
    pub(crate) fn new(game: &str, gestures: UserGestures) -> Self {
        Self {
            game: game.into(),
            gestures,
            revision: Rc::new(Cell::new(0)),
        }
    }

    /// Bumped after each finished import.
    pub(crate) fn revision(&self) -> u64 {
        self.revision.get()
    }

    /// Open a picker on the next user gesture.
    pub(crate) fn request(&self, pick: UserContentImport) {
        let importer = self.clone();
        self.gestures
            .defer(OPEN_PICKER, move || importer.open_picker(pick));
    }

    fn open_picker(&self, pick: UserContentImport) {
        let Some(document) = web_sys::window().and_then(|window| window.document()) else {
            return;
        };
        let Ok(input) = document.create_element("input") else {
            return;
        };
        let input: HtmlInputElement = input.unchecked_into();
        input.set_type("file");
        input.set_multiple(true);
        input.set_webkitdirectory(pick == UserContentImport::Folder);
        let importer = self.clone();
        let picked = input.clone();
        let on_change = Closure::once_into_js(move || {
            if let Some(files) = picked.files() {
                importer.import(files);
            }
        });
        input.set_onchange(Some(on_change.unchecked_ref()));
        input.click();
    }

    /// Accept files dropped on the canvas. Folders inside a drop are skipped.
    pub(crate) fn listen_for_drops(
        &self,
        canvas: &HtmlCanvasElement,
    ) -> anyhow::Result<[EventListener; 2]> {
        let target: &EventTarget = canvas.unchecked_ref();
        let over = EventListener::new(target, "dragover", |event| {
            // Without this the browser opens the dropped file instead.
            event.prevent_default();
        })?;
        let importer = self.clone();
        let drop = EventListener::new(target, "drop", move |event| {
            event.prevent_default();
            let event: DragEvent = event.unchecked_into();
            if let Some(files) = event.data_transfer().and_then(|data| data.files()) {
                importer.import(files);
            }
        })?;
        Ok([over, drop])
    }

    fn import(&self, files: FileList) {
        let files: Vec<File> = (0..files.length()).filter_map(|i| files.get(i)).collect();
        if files.is_empty() {
            return;
        }
        let importer = self.clone();
        spawn_local(async move {
            let root = match game_root(&importer.game).await {
                Ok(root) => root,
                Err(error) => {
                    engine_core::log::error!("importing user content failed: {error:#}");
                    return;
                }
            };
            let mut imported = 0;
            for file in &files {
                // Folder picks carry the path inside the chosen folder.
                let relative = Reflect::get(file, &"webkitRelativePath".into())
                    .ok()
                    .and_then(|path| path.as_string())
                    .filter(|path| !path.is_empty())
                    .unwrap_or_else(|| file.name());
                match write(&root, &relative, file).await {
                    Ok(()) => imported += 1,
                    Err(error) => {
                        engine_core::log::warn!("could not import {relative:?}: {error:#}")
                    }
                }
            }
            engine_core::log::info!("imported {imported} of {} files into user://", files.len());
            importer
                .revision
                .set(importer.revision.get().wrapping_add(1));
        });
    }
}
