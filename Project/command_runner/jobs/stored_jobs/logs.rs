use super::storage;
use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use serde_json::{Value, json};
use std::{
    io::{Read, Seek, SeekFrom},
    path::Path,
};

pub fn read(runtime: &Path, id: &str) -> Result<Value> {
    storage::load(runtime, id)?;
    let directory = storage::directory(runtime).join(id);
    Ok(
        json!({"run_id": id, "stdout": tail(&directory.join("stdout.log"))?,
        "stderr": tail(&directory.join("stderr.log"))?, "launcher": tail(&directory.join("launcher.log"))?}),
    )
}
fn tail(path: &Path) -> Result<Value> {
    let mut file = match fs::open(path) {
        Ok(file) => file,
        Err(error) if error.missing() => {
            return Ok(json!({"text": "", "bytes": 0, "truncated": false}));
        }
        Err(error) => return Err(error.into()),
    };
    let size = fs::file_metadata(&file, path)?.len();
    let offset = size.saturating_sub(65536);
    file.seek(SeekFrom::Start(offset))?;
    let mut bytes = Vec::new();
    file.take(65536).read_to_end(&mut bytes)?;
    Ok(json!({"text": String::from_utf8_lossy(&bytes), "bytes": size, "truncated": offset != 0}))
}
