use miaou::servo_adapter::local_file_url;
use std::path::Path;

#[test]
fn builds_a_file_url_for_the_explicit_fixture() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("fixtures/hello.html");

    let url = local_file_url(&path).unwrap();

    assert_eq!(url.scheme(), "file");
    assert_eq!(url.to_file_path().unwrap(), path.canonicalize().unwrap());
}
