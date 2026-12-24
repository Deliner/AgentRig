// DECISION: D272
use super::contents::Files;
use crate::project_config::settings_load;
use crate::settings_model::project_model::Context;
use crate::settings_model::project_model::FILE;
use crate::settings_model::strict_yaml;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, ensure};
use serde_json::{Map, Value, json};

const NESTED: [&str; 2] = ["paths", "capabilities"];
const RUNTIME: &str = "runtime";

struct Settings {
    project: bool,
    text: String,
    values: Value,
}

pub fn outdated_settings(context: &Context) -> Result<Files> {
    let mut outdated = Files::new();
    for file in settings_load::files(&context.config)? {
        let path = fs::relative(&context.root, &file.path)?;
        let installed = fs::present(fs::read_to_string(path))?.unwrap_or_default();
        let mut settings = Settings {
            project: file.path == FILE,
            values: values(&installed)?,
            text: installed.clone(),
        };
        let completed = settings
            .supply(&file.source)
            .and_then(|()| settings.verified())
            .with_context(|| file.path.clone())?;
        let changed = completed != installed;
        if changed {
            outdated.insert(file.path, completed.into_bytes());
        }
    }
    Ok(outdated)
}

fn values(text: &str) -> Result<Value> {
    let blank = text.trim().is_empty();
    if blank {
        return Ok(json!({}));
    }
    strict_yaml::decode(text)
}

impl Settings {
    fn supply(&mut self, source: &str) -> Result<()> {
        let supplied: Value = strict_yaml::decode(source)?;
        let Value::Object(supplied) = supplied else {
            return Ok(());
        };
        for (key, value) in supplied {
            let versioned = self.project && key == RUNTIME;
            let nested = self.project && NESTED.contains(&key.as_str());
            let started = nested && self.values.get(&key).is_some();
            if versioned {
                self.adopt(value)?;
            } else if started {
                self.complete(&key, value)?;
            } else {
                self.append(key, value)?;
            }
        }
        Ok(())
    }

    fn append(&mut self, key: String, value: Value) -> Result<()> {
        let values = object(&mut self.values)?;
        let kept = value.is_null() || values.contains_key(&key);
        if kept {
            return Ok(());
        }
        let addition = strict_yaml::encode(&json!({ &key: value }))?;
        let ending = line_ending(&self.text);
        let open = !self.text.is_empty() && !self.text.ends_with('\n');
        if open {
            self.text.push_str(ending);
        }
        self.text.push_str(&addition.replace('\n', ending));
        values.insert(key, value);
        Ok(())
    }

    fn complete(&mut self, section: &str, supplied: Value) -> Result<()> {
        let Value::Object(supplied) = supplied else {
            return Ok(());
        };
        for (key, value) in supplied {
            let values = object(&mut self.values[section])?;
            let kept = value.is_null() || values.contains_key(&key);
            if kept {
                continue;
            }
            values.insert(key.clone(), value.clone());
            self.insert(section, json!({ key: value }))?;
        }
        Ok(())
    }

    fn insert(&mut self, section: &str, entry: Value) -> Result<()> {
        let mut lines: Vec<&str> = self.text.split_inclusive('\n').collect();
        let header = lines.iter().position(|line| opened(line) == Some(section));
        let Some(start) = header else {
            return Ok(());
        };
        let mut children = lines.iter().skip(start + 1);
        let child = children.find(|line| holds_setting(line));
        let indent: String = child.map_or_else(
            || "  ".into(),
            |line| line.chars().take_while(|next| *next == ' ').collect(),
        );
        let ending = line_ending(&self.text);
        let addition: String = strict_yaml::encode(&entry)?
            .lines()
            .map(|line| format!("{indent}{line}{ending}"))
            .collect();
        lines.insert(start + 1, &addition);
        self.text = lines.concat();
        Ok(())
    }

    fn adopt(&mut self, version: Value) -> Result<()> {
        let values = object(&mut self.values)?;
        let current = values.get(RUNTIME) == Some(&version);
        if current {
            return Ok(());
        }
        let setting = strict_yaml::encode(&json!({ RUNTIME: &version }))?;
        values.insert(RUNTIME.into(), version);
        let lines = self.text.split_inclusive('\n');
        self.text = lines
            .map(|old| {
                let pinned = old.split_once(':').is_some_and(|(key, _)| key == RUNTIME);
                if pinned {
                    setting.trim_end().to_owned() + after_setting(old)
                } else {
                    old.to_owned()
                }
            })
            .collect();
        Ok(())
    }

    fn verified(self) -> Result<String> {
        let complete = values(&self.text).is_ok_and(|written| written == self.values);
        ensure!(
            complete,
            "cannot add the new settings to this layout; make it hold: {}",
            self.values
        );
        Ok(self.text)
    }
}

fn object(value: &mut Value) -> Result<&mut Map<String, Value>> {
    value.as_object_mut().context("expected a mapping")
}

fn line_ending(text: &str) -> &'static str {
    let carriage = text.contains("\r\n");
    if carriage { "\r\n" } else { "\n" }
}

fn after_setting(line: &str) -> &str {
    let setting = line.split_once('#').map_or(line, |(setting, _)| setting);
    line.trim_prefix(setting.trim_end())
}

fn opened(line: &str) -> Option<&str> {
    let (section, rest) = line.split_once(':')?;
    let rest = rest.trim();
    let block = rest.is_empty() || rest.starts_with('#');
    block.then_some(section)
}

fn holds_setting(line: &str) -> bool {
    let line = line.trim_start();
    !line.is_empty() && !line.starts_with('#')
}
