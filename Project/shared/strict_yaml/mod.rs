// DECISION: D026
#[cfg(test)]
mod tests;
use anyhow::{Context, Result, ensure};
use serde::{Serialize, de::DeserializeOwned};
use serde_yaml_ng::Value;
use std::path::Path;
use yaml_rust2::scanner::{Scanner, Token, TokenType};

pub fn read<T, E>(path: &Path, source: impl FnOnce(&Path) -> Result<String, E>) -> Result<T>
where
    T: DeserializeOwned,
    E: std::error::Error + Send + Sync + 'static,
{
    let legacy = path
        .extension()
        .is_some_and(|extension| extension == "toml");
    ensure!(
        !legacy,
        "YAML configuration required: explicitly migrate legacy TOML {} to YAML; no format fallback is supported",
        path.display()
    );
    let source = source(path)?;
    decode(&source).with_context(|| format!("YAML configuration {}", path.display()))
}

pub fn decode<T: DeserializeOwned>(source: &str) -> Result<T> {
    syntax(source)?;
    let value: Value = serde_yaml_ng::from_str(source)?;
    values(&value)?;
    let value = serde_json::to_value(value)?;
    Ok(serde_path_to_error::deserialize(value)?)
}

pub fn encode<T: Serialize>(value: &T) -> Result<String> {
    Ok(serde_yaml_ng::to_string(value)?)
}

fn syntax(source: &str) -> Result<()> {
    let mut scanner = Scanner::new(source.chars());
    for Token(location, token) in scanner.by_ref() {
        ensure!(
            !unsupported(&token),
            "YAML anchors, aliases and tags are unsupported at line {}, column {}; use explicit configuration packages",
            location.line(),
            location.col() + 1
        );
    }
    if let Some(error) = scanner.get_error() {
        return Err(error.into());
    }
    Ok(())
}

fn unsupported(token: &TokenType) -> bool {
    match token {
        TokenType::Alias(_)
        | TokenType::Anchor(_)
        | TokenType::Tag(_, _)
        | TokenType::TagDirective(_, _) => true,
        TokenType::StreamStart(_)
        | TokenType::StreamEnd
        | TokenType::VersionDirective(_, _)
        | TokenType::DocumentStart
        | TokenType::DocumentEnd
        | TokenType::BlockSequenceStart
        | TokenType::BlockMappingStart
        | TokenType::BlockEnd
        | TokenType::FlowSequenceStart
        | TokenType::FlowSequenceEnd
        | TokenType::FlowMappingStart
        | TokenType::FlowMappingEnd
        | TokenType::BlockEntry
        | TokenType::FlowEntry
        | TokenType::Key
        | TokenType::Value
        | TokenType::Scalar(_, _) => false,
    }
}

fn values(root: &Value) -> Result<()> {
    let mut pending = vec![root];
    while let Some(value) = pending.pop() {
        match value {
            Value::Mapping(mapping) => {
                for (key, child) in mapping {
                    let key = key
                        .as_str()
                        .context("YAML configuration keys must be strings")?;
                    ensure!(
                        key != "<<",
                        "YAML merge keys are unsupported; use explicit overrides"
                    );
                    pending.push(child);
                }
            }
            Value::Sequence(items) => pending.extend(items),
            Value::Number(number) => ensure!(
                number.as_f64().is_some_and(f64::is_finite),
                "YAML configuration numbers must be finite"
            ),
            Value::Null | Value::Bool(_) | Value::String(_) | Value::Tagged(_) => {}
        }
    }
    Ok(())
}
