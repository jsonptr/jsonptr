#![cfg(all(feature = "assign", any(feature = "json", feature = "toml")))]

use jsonptr::{
    assign::Error,
    diagnostic::{Diagnostic, Label},
    PointerBuf,
};

fn check_error(error: &Error, pointer: &PointerBuf, position: usize, offset: usize, limit: usize) {
    assert_eq!(
        error,
        &Error::ExpansionDepthExceeded {
            position,
            offset,
            limit
        }
    );
    assert_eq!(error.position(), position);
    assert_eq!(error.offset(), offset);
    assert!(error.is_expansion_depth_exceeded());
    assert!(!error.is_out_of_bounds());
    assert!(!error.is_failed_to_parse_index());
    assert_eq!(
        error.to_string(),
        format!("assign failed: expansion from json pointer token at offset {offset} would exceed container depth limit {limit}")
    );
    let token = pointer.get(position).unwrap();
    assert_eq!(
        error.labels(pointer).unwrap().collect::<Vec<_>>(),
        vec![Label::new(
            format!("expansion from this token would exceed container depth limit {limit}"),
            offset + 1,
            token.encoded().len()
        )]
    );
    #[cfg(feature = "std")]
    assert!(std::error::Error::source(error).is_none());
}

#[cfg(feature = "json")]
#[test]
fn json_error_identifies_the_first_generated_container() {
    let input = "/x".repeat(128);
    let ptr = PointerBuf::parse(input).unwrap();
    let mut value = serde_json::Value::Null;
    let error = ptr.assign(&mut value, 1).unwrap_err();
    check_error(&error, &ptr, 0, 0, 127);
    assert_eq!(value, serde_json::Value::Null);

    let input = format!("/a~1é//{}", "/x".repeat(126).trim_start_matches('/'));
    let ptr = PointerBuf::parse(input).unwrap();
    let mut value = serde_json::json!({"a/é": {}});
    let before = value.clone();
    let error = ptr.assign(&mut value, 1).unwrap_err();
    check_error(&error, &ptr, 2, "/a~1é/".len(), 127);
    assert_eq!(value, before);

    let input = format!("/-{}", "/x".repeat(127));
    let ptr = PointerBuf::parse(input).unwrap();
    let mut value = serde_json::json!([]);
    let error = ptr.assign(&mut value, 1).unwrap_err();
    check_error(&error, &ptr, 1, 2, 127);
    assert_eq!(value, serde_json::json!([]));
}

#[cfg(feature = "toml")]
#[test]
fn toml_error_identifies_the_first_generated_container() {
    let input = "/x".repeat(80);
    let ptr = PointerBuf::parse(input).unwrap();
    let mut value = toml::Value::Integer(0);
    let error = ptr.assign(&mut value, 1).unwrap_err();
    check_error(&error, &ptr, 0, 0, 79);
    assert_eq!(value, toml::Value::Integer(0));

    let input = format!("/a~1é//{}", "/x".repeat(78).trim_start_matches('/'));
    let ptr = PointerBuf::parse(input).unwrap();
    let mut value: toml::Value = toml::from_str("\"a/é\" = {}").unwrap();
    let before = value.clone();
    let error = ptr.assign(&mut value, 1).unwrap_err();
    check_error(&error, &ptr, 2, "/a~1é/".len(), 79);
    assert_eq!(value, before);

    let input = format!("/-{}", "/x".repeat(79));
    let ptr = PointerBuf::parse(input).unwrap();
    let mut value = toml::Value::Array(vec![]);
    let error = ptr.assign(&mut value, 1).unwrap_err();
    check_error(&error, &ptr, 1, 2, 79);
    assert_eq!(value, toml::Value::Array(vec![]));
}
