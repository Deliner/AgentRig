use crate::agent_hooks::client_protocol::{object, text};
use serde_json::json;
use std::fs;

#[test]
fn missing_invalid_and_non_object_state_start_empty() {
    let directory = tempfile::tempdir().unwrap();
    let path = directory.path().join("state.json");
    assert_eq!(object(&path).unwrap(), json!({}));
    for contents in ["invalid", "null", "[]", "42", "\"text\""] {
        fs::write(&path, contents).unwrap();
        assert_eq!(object(&path).unwrap(), json!({}));
    }
    fs::write(&path, r#"{"session_id":"abc","offset":3}"#).unwrap();
    let state = json!({"session_id": "abc", "offset": 3});
    assert_eq!(object(&path).unwrap(), state);
}

#[test]
fn unreadable_state_is_an_error() {
    let directory = tempfile::tempdir().unwrap();
    let error = object(directory.path()).unwrap_err().to_string();
    assert!(
        error.contains(directory.path().to_str().unwrap()),
        "{error}"
    );
}

#[test]
fn event_text_preserves_strings_and_defaults_other_values() {
    let event = json!({"session_id": "  abc  ", "offset": 3, "empty": null});
    assert_eq!(text(&event, "session_id"), "  abc  ");
    for key in ["offset", "empty", "missing"] {
        assert_eq!(text(&event, key), "");
    }
    assert_eq!(text(&json!([]), "session_id"), "");
}
