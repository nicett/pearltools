use pearl_system::SystemError;

#[test]
fn config_error_serializes_with_kind_and_message() {
    let err = SystemError::Config("missing field".into());
    let json = serde_json::to_string(&err).unwrap();
    assert!(json.contains("\"kind\":\"config\""), "got: {json}");
    assert!(
        json.contains("\"message\":\"missing field\""),
        "got: {json}"
    );
}

#[test]
fn io_error_serializes_with_kind_io() {
    let err = SystemError::Io(std::io::Error::new(std::io::ErrorKind::NotFound, "x"));
    let json = serde_json::to_string(&err).unwrap();
    assert!(json.contains("\"kind\":\"io\""), "got: {json}");
}
