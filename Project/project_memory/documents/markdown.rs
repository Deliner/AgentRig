use crate::settings_model::project_model::Context;
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use std::path::{Path, PathBuf};

pub struct Link {
    pub name: String,
    pub path: String,
}

pub fn link(cell: &str) -> Result<Link> {
    let (name, path) = cell
        .trim()
        .strip_prefix('[')
        .and_then(|s| s.split_once("]("))
        .ok_or_else(|| anyhow::anyhow!("expected Markdown link: {cell}"))?;
    let path = path
        .strip_suffix(')')
        .ok_or_else(|| anyhow::anyhow!("incomplete link: {cell}"))?;
    Ok(Link {
        name: name.into(),
        path: path.into(),
    })
}

pub fn table_cells(line: &str) -> Vec<String> {
    line.trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_owned())
        .collect()
}

pub fn sections(path: &Path, required: &[&str]) -> Result<String> {
    let source = fs::read_to_string(path)?;
    sections_of(&source, path, required)?;
    Ok(source)
}

pub fn sections_of(source: &str, path: &Path, required: &[&str]) -> Result<()> {
    let mut headings = Vec::new();
    let mut body = false;
    for line in source.lines() {
        if let Some(heading) = line.strip_prefix("## ") {
            ensure!(
                headings.is_empty() || body,
                "{}: empty section",
                path.display()
            );
            headings.push(heading);
            body = false;
        } else {
            let section_content = !headings.is_empty() && !line.trim().is_empty();
            if section_content {
                body = true;
            }
        }
    }
    let missing: String = required
        .iter()
        .filter(|heading| !headings.contains(heading))
        .map(|heading| format!("; section «{heading}» is missing"))
        .collect();
    ensure!(
        body && headings == required,
        "{}: sections must be {required:?}{missing}",
        path.display()
    );
    Ok(())
}

pub fn number(digits: &str) -> Option<u32> {
    let number: u32 = digits.parse().ok()?;
    let canonical = number.to_string() == digits;
    canonical.then_some(number)
}

pub fn target(context: &Context, base: &Path, value: &str) -> Result<PathBuf> {
    ensure!(
        !Path::new(value).is_absolute(),
        "memory link must be relative: {value}"
    );
    let path = crate::system_access::fs_with_context::resolve(&base.join(value))?;
    ensure!(
        path.starts_with(&context.root) && path.is_file(),
        "missing or escaping memory link: {value}"
    );
    Ok(path)
}
