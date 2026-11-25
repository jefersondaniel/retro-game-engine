//! One folder of another source, served as a source of its own: `app://` on
//! hosts whose program files share a package with the content (ADR 0074).

use std::ops::Range;
use std::sync::Arc;

use crate::{
    AssetEntry, AssetNotFound, AssetRangePastEnd, AssetSource, BinaryRange, FileBytes, Result,
};

/// The files under `folder` of `inner`, by paths relative to that folder.
/// A missing file and a range past a file's end are reported with the path
/// the game asked for, as every other source reports them.
pub struct SubfolderSource {
    inner: Arc<dyn AssetSource>,
    folder: String,
}

impl SubfolderSource {
    /// `folder` is a path in `inner`, without a trailing `/`.
    pub fn new(inner: Arc<dyn AssetSource>, folder: impl Into<String>) -> Self {
        Self {
            inner,
            folder: folder.into(),
        }
    }

    fn inner_path(&self, path: &str) -> String {
        if path.is_empty() {
            self.folder.clone()
        } else {
            format!("{}/{path}", self.folder)
        }
    }

    /// `error` with the file it names as the game wrote it.
    fn as_asked(&self, path: &str, error: anyhow::Error) -> anyhow::Error {
        if let Some(missing) = error.downcast_ref::<AssetNotFound>() {
            return missing.for_path(path).into();
        }
        if let Some(past_end) = error.downcast_ref::<AssetRangePastEnd>() {
            return AssetRangePastEnd {
                path: path.to_owned(),
                ..past_end.clone()
            }
            .into();
        }
        error
    }
}

impl AssetSource for SubfolderSource {
    fn read(&self, path: &str) -> Result<Vec<u8>> {
        self.inner
            .read(&self.inner_path(path))
            .map_err(|error| self.as_asked(path, error))
    }

    fn read_range(&self, path: &str, range: Range<u64>) -> Result<BinaryRange> {
        self.inner
            .read_range(&self.inner_path(path), range)
            .map_err(|error| self.as_asked(path, error))
    }

    /// The inner source's answer, so a source that maps keeps mapping
    /// under the folder.
    fn read_mapped(&self, path: &str) -> Result<FileBytes> {
        self.inner
            .read_mapped(&self.inner_path(path))
            .map_err(|error| self.as_asked(path, error))
    }

    fn probe(&self, path: &str) -> Result<Option<AssetEntry>> {
        self.inner.probe(&self.inner_path(path))
    }

    fn list(&self, path: &str) -> Result<Vec<AssetEntry>> {
        self.inner
            .list(&self.inner_path(path))
            .map_err(|error| self.as_asked(path, error))
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    struct Files(HashMap<&'static str, &'static [u8]>);

    impl AssetSource for Files {
        fn read(&self, path: &str) -> Result<Vec<u8>> {
            self.0
                .get(path)
                .map(|bytes| bytes.to_vec())
                .ok_or_else(|| AssetNotFound::new(path).into())
        }

        fn read_range(&self, path: &str, range: Range<u64>) -> Result<BinaryRange> {
            let bytes = self
                .0
                .get(path)
                .ok_or_else(|| anyhow::Error::from(AssetNotFound::new(path)))?;
            BinaryRange::from_slice(path, bytes, range)
        }

        /// As a host that maps: the bytes, marked mapped.
        fn read_mapped(&self, path: &str) -> Result<FileBytes> {
            let bytes = self.read(path)?;
            Ok(FileBytes::from_mapping(Arc::new(Mapped(bytes))))
        }

        fn probe(&self, path: &str) -> Result<Option<AssetEntry>> {
            Ok(self
                .0
                .get(path)
                .map(|bytes| AssetEntry::file(path, bytes.len() as u64)))
        }

        fn list(&self, path: &str) -> Result<Vec<AssetEntry>> {
            Err(AssetNotFound::new(path).into())
        }
    }

    struct Mapped(Vec<u8>);

    impl crate::MappedFile for Mapped {
        fn bytes(&self) -> &[u8] {
            &self.0
        }
    }

    fn source() -> SubfolderSource {
        let files = Files(HashMap::from([
            ("app/fonts/face.ttf", b"face" as &[u8]),
            ("fonts/face.ttf", b"content" as &[u8]),
        ]));
        SubfolderSource::new(Arc::new(files), "app")
    }

    #[test]
    fn paths_are_read_inside_the_folder() {
        assert_eq!(source().read("fonts/face.ttf").unwrap(), b"face");
        assert!(source().probe("fonts/face.ttf").unwrap().is_some());
    }

    #[test]
    fn a_mapped_read_passes_through_and_stays_mapped() {
        let bytes = source().read_mapped("fonts/face.ttf").unwrap();
        assert!(bytes.is_mapped(), "not read again to the heap");
        assert_eq!(&bytes[..], b"face");
        let error = source().read_mapped("fonts/other.ttf").unwrap_err();
        let missing = error.downcast_ref::<AssetNotFound>().expect("not found");
        assert_eq!(missing.path, "fonts/other.ttf");
    }

    #[test]
    fn a_range_past_the_end_is_named_as_asked() {
        let error = source().read_range("fonts/face.ttf", 5..6).unwrap_err();
        let past_end = error
            .downcast_ref::<AssetRangePastEnd>()
            .expect("past the end");
        assert_eq!(past_end.path, "fonts/face.ttf");
        assert_eq!(past_end.range, 5..6);
        assert_eq!(past_end.file_length, Some(4));
    }

    #[test]
    fn a_missing_file_is_named_as_asked() {
        let error = source().read("fonts/other.ttf").unwrap_err();
        let missing = error.downcast_ref::<AssetNotFound>().expect("not found");
        assert_eq!(missing.path, "fonts/other.ttf");
    }
}
