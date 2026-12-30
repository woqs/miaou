use crate::application::{DocumentLoader, LoadError};
use crate::domain::LocalDocument;
use std::fs;
use std::path::Path;

pub struct FileSystemDocumentLoader;

impl DocumentLoader for FileSystemDocumentLoader {
    fn load(&self, path: &Path) -> Result<LocalDocument, LoadError> {
        let html = fs::read_to_string(path).map_err(|source| LoadError {
            path: path.to_path_buf(),
            source,
        })?;

        Ok(LocalDocument::new(path.to_path_buf(), html))
    }
}
