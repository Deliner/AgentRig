// DECISION: D286
use super::content::Changed;
use crate::structural_lint::source_parsers::{Exception, exceptions, holds_exceptions};
use crate::system_access::vcs::Repository;
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

const WHOLE_CONSTRUCT: &str = "unsafe-justification";

#[derive(Clone, Deserialize, Serialize, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Key {
    path: String,
    decision: String,
    rule: String,
    text: String,
}
#[derive(Clone)]
pub struct Added {
    pub(super) key: Key,
    pub(super) line: usize,
}
impl Added {
    pub fn path(&self) -> &str {
        &self.key.path
    }
    pub fn describe(&self) -> String {
        let Key {
            path,
            decision,
            rule,
            text,
        } = &self.key;
        let line = self.line;
        format!("{path}:{line} {decision} {rule} above {text}")
    }
}
impl AsRef<Key> for Key {
    fn as_ref(&self) -> &Key {
        self
    }
}
impl AsRef<Key> for Added {
    fn as_ref(&self) -> &Key {
        &self.key
    }
}

struct Compared<'a> {
    changed: &'a Changed,
    before: Vec<Added>,
    after: Vec<Added>,
}

struct Request<'a> {
    path: &'a str,
    object: &'a str,
    found: &'a mut Vec<Added>,
}

pub(super) fn added(repository: &Repository<'_>, changes: &[Changed]) -> Result<Vec<Added>> {
    let mut compared: Vec<Compared<'_>> = changes
        .iter()
        .filter(|changed| holds_exceptions(Path::new(&changed.path)))
        .map(|changed| Compared {
            changed,
            before: Vec::new(),
            after: Vec::new(),
        })
        .collect();
    let requests = requests_for(&mut compared);
    let objects: Vec<&str> = requests.iter().map(|request| request.object).collect();
    let mut pending = requests.into_iter();
    repository.blobs(&objects, move |content| {
        let request = pending
            .next()
            .context("Git returned an unrequested object")?;
        *request.found = keyed(request.path, content)?;
        Ok(())
    })?;
    let added = compared
        .into_iter()
        .flat_map(|sides| beyond(sides.after, &sides.before));
    Ok(added.collect())
}
fn requests_for<'r>(compared: &'r mut [Compared<'_>]) -> Vec<Request<'r>> {
    let mut requests = Vec::new();
    for sides in compared {
        let Changed { path, change } = sides.changed;
        let contents = [
            (&change.before, &mut sides.before),
            (&change.after, &mut sides.after),
        ];
        requests.extend(contents.into_iter().filter_map(|(content, found)| {
            let object = content.file()?.object;
            Some(Request {
                path,
                object,
                found,
            })
        }));
    }
    requests
}
pub(super) fn beyond<T: AsRef<Key>>(found: Vec<T>, known: &[impl AsRef<Key>]) -> Vec<T> {
    let mut counts: BTreeMap<&Key, usize> = BTreeMap::new();
    for key in known {
        *counts.entry(key.as_ref()).or_default() += 1;
    }
    found
        .into_iter()
        .filter(|item| match counts.get_mut(item.as_ref()) {
            Some(count) if *count > 0 => {
                *count -= 1;
                false
            }
            _ => true,
        })
        .collect()
}
fn keyed(path: &str, content: Vec<u8>) -> Result<Vec<Added>> {
    let Ok(source) = String::from_utf8(content) else {
        return Ok(Vec::new());
    };
    let lines: Vec<&str> = source.lines().collect();
    Ok(exceptions(Path::new(path), &source)?
        .into_iter()
        .map(|exception| Added {
            line: exception.line,
            key: Key {
                path: path.to_owned(),
                text: lifted(&lines, &exception),
                decision: exception.decision,
                rule: exception.rule,
            },
        })
        .collect())
}
fn lifted(lines: &[&str], exception: &Exception) -> String {
    let whole = exception.rule == WHOLE_CONSTRUCT;
    let last = if whole {
        exception.last_line
    } else {
        exception.line + 1
    };
    let covered = lines.iter().take(last).skip(exception.line);
    let trimmed: Vec<&str> = covered.map(|line| line.trim()).collect();
    trimmed.join("\n")
}
