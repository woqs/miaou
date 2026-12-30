use std::path::Path;
use std::process::Command;

fn run_miaou(path: &Path) -> std::io::Result<std::process::Output> {
    Command::new(env!("CARGO_BIN_EXE_miaou")).arg(path).output()
}

#[test]
fn missing_file_reports_an_error_and_exits() {
    let file = tempfile::NamedTempFile::new().unwrap();
    let path = file.path().to_path_buf();
    drop(file);

    let output = run_miaou(&path).unwrap();

    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("local HTML file not found"));
}

#[cfg(unix)]
#[test]
fn unreadable_file_reports_an_error_and_exits() {
    use std::fs;
    use std::os::unix::fs::PermissionsExt;

    let file = tempfile::NamedTempFile::new().unwrap();
    fs::write(file.path(), "<p>unreadable</p>").unwrap();
    let original_mode = fs::metadata(file.path()).unwrap().permissions().mode();
    fs::set_permissions(file.path(), fs::Permissions::from_mode(0o000)).unwrap();

    let output = run_miaou(file.path());

    fs::set_permissions(file.path(), fs::Permissions::from_mode(original_mode)).unwrap();
    let output = output.unwrap();
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unable to read local HTML file"));
}
