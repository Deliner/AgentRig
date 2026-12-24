use crate::system_access::fs_with_context as fs;
use anyhow::Result;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::Path,
};

// DECISION: D015
pub fn tokens(path: &Path, offset: u64) -> Result<(Vec<u64>, u64)> {
    let mut tokens = Vec::new();
    let offset = records(path, offset, |record| tokens.extend(observation(&record)))?;
    Ok((tokens, offset))
}

fn records(path: &Path, mut offset: u64, mut visit: impl FnMut(Value)) -> Result<u64> {
    let file = fs::open(path)?;
    let truncated = offset > fs::file_metadata(&file, path)?.len();
    if truncated {
        offset = 0;
    }
    let mut reader = BufReader::new(file);
    reader.seek(SeekFrom::Start(offset))?;
    loop {
        let mut line = Vec::new();
        let count = reader.read_until(b'\n', &mut line)?;
        let end_of_file = count == 0;
        if end_of_file {
            break;
        }
        let consumed = u64::try_from(count)?;
        let record: Value = match serde_json::from_slice(&line) {
            Ok(value) => value,
            Err(_) if !line.ends_with(b"\n") => break,
            Err(_) => {
                offset += consumed;
                continue;
            }
        };
        offset += consumed;
        visit(record);
    }
    Ok(offset)
}

fn observation(record: &Value) -> Option<u64> {
    match record["type"].as_str()? {
        "event_msg" => {
            let token_record = record["payload"]["type"] == "token_count";
            token_record
                .then(|| record["payload"]["info"]["last_token_usage"]["input_tokens"].as_u64())
                .flatten()
        }
        "assistant" => context_size(own_request(&record["message"]["usage"])),
        _ => None,
    }
}

// DECISION: D274
fn own_request(usage: &Value) -> &Value {
    let requests = usage["iterations"].as_array();
    let last = requests.and_then(|requests| {
        let mut latest = requests.iter().rev();
        latest.find(|request| request["type"] == "message")
    });
    last.unwrap_or(usage)
}

fn context_size(usage: &Value) -> Option<u64> {
    let input = usage["input_tokens"].as_u64()?;
    let created = usage["cache_creation_input_tokens"].as_u64().unwrap_or(0);
    let cached = usage["cache_read_input_tokens"].as_u64().unwrap_or(0);
    input.checked_add(created)?.checked_add(cached)
}
