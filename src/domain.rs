use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LocalDocument {
    path: PathBuf,
    html: String,
}

impl LocalDocument {
    pub fn new(path: PathBuf, html: String) -> Self {
        Self { path, html }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    pub fn html(&self) -> &str {
        &self.html
    }
}
