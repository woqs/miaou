use crate::domain::LocalDocument;
use std::error::Error;
use std::fmt;
use std::path::{Path, PathBuf};

#[derive(Debug)]
pub struct LoadError {
    pub path: PathBuf,
    pub source: std::io::Error,
}

impl fmt::Display for LoadError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let message = if self.source.kind() == std::io::ErrorKind::NotFound {
            "local HTML file not found"
        } else {
            "unable to read local HTML file"
        };

        write!(
            formatter,
            "{} '{}': {}",
            message,
            self.path.display(),
            self.source
        )
    }
}

impl Error for LoadError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(&self.source)
    }
}

pub trait DocumentLoader {
    fn load(&self, path: &Path) -> Result<LocalDocument, LoadError>;
}

pub fn open_local_file(
    loader: &impl DocumentLoader,
    path: &Path,
) -> Result<LocalDocument, LoadError> {
    loader.load(path)
}
