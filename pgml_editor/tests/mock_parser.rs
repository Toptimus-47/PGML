use std::fs;
use std::path::PathBuf;

fn get_fixture_path(filename: &str) -> PathBuf {
    let mut path = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    path.push("tests");
    path.push("fixtures");
    path.push(filename);
    path
}

#[test]
fn test_load_basic_mockup() {
    let path = get_fixture_path("sample_basic.pgml");
    let content = fs::read_to_string(&path).expect("Failed to read sample_basic.pgml");
    assert!(content.contains("<pgml>"));
    assert!(content.contains("Basic PGML Mockup"));
}

#[test]
fn test_load_complex_mockup() {
    let path = get_fixture_path("sample_complex.pgml");
    let content = fs::read_to_string(&path).expect("Failed to read sample_complex.pgml");
    assert!(content.contains("<section id=\"s1\">"));
}

#[test]
fn test_load_error_mockup() {
    let path = get_fixture_path("sample_error.pgml");
    let content = fs::read_to_string(&path).expect("Failed to read sample_error.pgml");
    assert!(content.contains("Missing closing tag"));
}
