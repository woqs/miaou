use miaou::application::open_local_file;
use miaou::cli::{CliError, parse_single_path};
use miaou::infrastructure::FileSystemDocumentLoader;
use std::path::{Path, PathBuf};

#[test]
fn accepts_exactly_one_path() {
    let path = parse_single_path(["fixtures/hello.html"]).unwrap();

    assert_eq!(path, PathBuf::from("fixtures/hello.html"));
}

#[test]
fn rejects_a_missing_path() {
    let result = parse_single_path(Vec::<String>::new());

    assert_eq!(result, Err(CliError::MissingPath));
}

#[test]
fn rejects_extra_arguments() {
    let result = parse_single_path(["fixtures/hello.html", "other.html"]);

    assert_eq!(result, Err(CliError::TooManyArguments));
}

#[test]
fn loads_the_explicit_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/hello.html");

    let document = open_local_file(&FileSystemDocumentLoader, &path).unwrap();

    assert_eq!(document.path(), path);
    assert!(document.html().contains("Hello from Miaou"));
}
