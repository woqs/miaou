use crate::application::{DocumentLoader, open_local_file};
use crate::domain::LocalDocument;
use std::error::Error;
use std::path::Path;

pub fn open_and_render(
    loader: &impl DocumentLoader,
    path: &Path,
    render: impl FnOnce(&LocalDocument) -> Result<(), Box<dyn Error>>,
) -> Result<(), Box<dyn Error>> {
    let document = open_local_file(loader, path)?;
    render(&document)
}
