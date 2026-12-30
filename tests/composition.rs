use miaou::application::{DocumentLoader, LoadError};
use miaou::composition::open_and_render;
use miaou::domain::LocalDocument;
use std::cell::Cell;
use std::io;
use std::path::Path;

enum StubLoader {
    Missing,
    Unreadable,
    Valid,
}

impl DocumentLoader for StubLoader {
    fn load(&self, path: &Path) -> Result<LocalDocument, LoadError> {
        match self {
            Self::Missing => Err(LoadError {
                path: path.to_path_buf(),
                source: io::Error::new(io::ErrorKind::NotFound, "stub missing file"),
            }),
            Self::Unreadable => Err(LoadError {
                path: path.to_path_buf(),
                source: io::Error::new(io::ErrorKind::PermissionDenied, "stub unreadable file"),
            }),
            Self::Valid => Ok(LocalDocument::new(
                path.to_path_buf(),
                "<p>Hello from Miaou</p>".to_owned(),
            )),
        }
    }
}

fn assert_load_error_prevents_render(
    loader: StubLoader,
    expected_message: &str,
    expected_cause: &str,
) {
    let render_called = Cell::new(false);

    let error = open_and_render(&loader, Path::new("fixture.html"), |_| {
        render_called.set(true);
        Ok(())
    })
    .unwrap_err();

    assert!(!render_called.get());
    assert!(error.to_string().contains(expected_message));
    assert!(error.to_string().contains(expected_cause));
}

#[test]
fn missing_file_does_not_call_the_renderer() {
    assert_load_error_prevents_render(
        StubLoader::Missing,
        "local HTML file not found",
        "stub missing file",
    );
}

#[test]
fn unreadable_file_does_not_call_the_renderer() {
    assert_load_error_prevents_render(
        StubLoader::Unreadable,
        "unable to read local HTML file",
        "stub unreadable file",
    );
}

#[test]
fn valid_file_calls_the_renderer() {
    let render_called = Cell::new(false);

    open_and_render(&StubLoader::Valid, Path::new("fixture.html"), |document| {
        render_called.set(true);
        assert!(document.html().contains("Hello from Miaou"));
        Ok(())
    })
    .unwrap();

    assert!(render_called.get());
}
