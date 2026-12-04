use super::input::text;
use crate::shared::fs_with_context as fs;
use anyhow::Result;
use serde_json::Value;
use std::{
    io::{BufRead, BufReader, Seek, SeekFrom},
    path::{Path, PathBuf},
};

// DECISION: D015
pub fn tokens(path: &Path, offset: u64) -> Result<(Vec<u64>, u64)> {
    let mut tokens = Vec::new();
    let offset = records(path, offset, |record| tokens.extend(observation(&record)))?;
    Ok((tokens, offset))
}

// DECISION: D249
pub fn recording(event: &Value) -> Option<PathBuf> {
    let session = text(event, "transcript_path");
    let missing = session.is_empty();
    if missing {
        return None;
    }
    let session = PathBuf::from(session);
    let subagent = session
        .with_extension("")
        .join("subagents")
        .join(format!("agent-{}.jsonl", text(event, "agent_id")));
    let separate = subagent.is_file();
    Some(if separate { subagent } else { session })
}

pub fn length(path: &Path) -> Result<u64> {
    Ok(fs::metadata(path)?.len())
}

struct Message {
    identifier: String,
    said: Vec<String>,
    calls: Vec<String>,
}

// DECISION: D249
pub fn last_said(path: &Path, offset: u64, stopped: &str) -> Result<Option<String>> {
    let mut messages: Vec<Message> = Vec::new();
    records(path, offset, |record| {
        let Some(part) = utterance(&record) else {
            return;
        };
        match messages.last_mut() {
            Some(last) if last.identifier == part.identifier => {
                last.said.extend(part.said);
                last.calls.extend(part.calls);
            }
            _ => messages.push(part),
        }
    })?;
    let last = messages.into_iter().rev().find(|message| {
        let made_the_stopped_call = message.calls.iter().any(|call| call == stopped);
        !made_the_stopped_call && !message.said.is_empty()
    });
    Ok(last.map(|message| message.said.join("\n")))
}

fn utterance(record: &Value) -> Option<Message> {
    match record["type"].as_str()? {
        "assistant" => Some(message(&record["message"], "text")),
        "response_item" => {
            let payload = &record["payload"];
            let spoken = payload["type"] == "message" && payload["role"] == "assistant";
            spoken.then(|| message(payload, "output_text"))
        }
        _ => None,
    }
}

fn message(source: &Value, kind: &str) -> Message {
    let mut found = Message {
        identifier: text(source, "id").to_owned(),
        said: Vec::new(),
        calls: Vec::new(),
    };
    for block in source["content"].as_array().into_iter().flatten() {
        let words = block["type"] == kind;
        if words {
            found.said.push(text(block, "text").to_owned());
        }
        let call = block["type"] == "tool_use";
        if call {
            found.calls.push(text(block, "id").to_owned());
        }
    }
    found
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
        "assistant" => {
            let usage = &record["message"]["usage"];
            let input = usage["input_tokens"].as_u64()?;
            let created = usage["cache_creation_input_tokens"].as_u64().unwrap_or(0);
            let cached = usage["cache_read_input_tokens"].as_u64().unwrap_or(0);
            input.checked_add(created)?.checked_add(cached)
        }
        _ => None,
    }
}
