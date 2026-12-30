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

#[test]
fn reports_a_missing_file_explicitly() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let path = file.path().to_path_buf();
    drop(file);

    let error = open_local_file(&FileSystemDocumentLoader, &path).unwrap_err();

    assert_eq!(error.path, path);
    assert_eq!(error.source.kind(), std::io::ErrorKind::NotFound);
    assert!(error.to_string().contains("local HTML file not found"));
}

#[cfg(unix)]
#[test]
fn reports_an_unreadable_file_explicitly() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let file = tempfile::NamedTempFile::new().unwrap();
    fs::write(file.path(), "<p>unreadable</p>").unwrap();
    let original_mode = fs::metadata(file.path()).unwrap().permissions().mode();
    fs::set_permissions(file.path(), fs::Permissions::from_mode(0o000)).unwrap();

    let result = open_local_file(&FileSystemDocumentLoader, file.path());

    fs::set_permissions(file.path(), fs::Permissions::from_mode(original_mode)).unwrap();
    let error = result.unwrap_err();
    assert_eq!(error.path, file.path().to_path_buf());
    assert_eq!(error.source.kind(), std::io::ErrorKind::PermissionDenied);
    assert!(error.to_string().contains("unable to read local HTML file"));
}
