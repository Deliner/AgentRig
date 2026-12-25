use crate::system_access::fs_with_context as fs;
use crate::system_access::fs_with_context::resolve;
use serde_json::Value;
use std::path::{Path, PathBuf};

// DECISION: D015
pub fn object(path: &Path) -> fs::Result<Value> {
    Ok(fs::present(fs::read(path))?
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| serde_json::json!({})))
}
pub fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value.get(key).and_then(Value::as_str).unwrap_or("")
}
pub fn paths(event: &Value) -> Vec<String> {
    let payload = &event["tool_input"];
    let mut paths = Vec::new();
    for key in ["file_path", "path", "notebook_path"] {
        if let Some(path) = payload[key].as_str() {
            paths.push(path.into());
        }
    }
    for patch in patches(payload) {
        for line in patch.lines() {
            for prefix in [
                "*** Add File: ",
                "*** Update File: ",
                "*** Delete File: ",
                "*** Move to: ",
            ] {
                if let Some(path) = line.strip_prefix(prefix) {
                    paths.push(path.into());
                }
            }
        }
    }
    paths
}
pub(super) fn patches(payload: &Value) -> impl Iterator<Item = &str> {
    let patches = [
        payload.as_str(),
        payload["patch"].as_str(),
        payload["command"].as_str(),
        payload["input"].as_str(),
        payload["patch_text"].as_str(),
    ];
    patches.into_iter().flatten()
}
pub fn target(root: &Path, event: &Value, path: &str) -> Option<PathBuf> {
    let cwd = root.join(text(event, "cwd"));
    let resolved = resolve(&cwd.join(path)).ok()?;
    resolved.strip_prefix(root).ok().map(Path::to_owned)
}

#[derive(Clone, Copy)]
pub struct Received<'a> {
    pub raw: &'a str,
    pub event: &'a Value,
}
