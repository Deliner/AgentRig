use crate::shared::fs_with_context as fs;
use crate::shared::project_model::Context;
use anyhow::{Result, ensure};
use std::{
    collections::HashSet,
    path::{Path, PathBuf},
};

pub const STATE_SECTIONS: &[&str] = &[
    "Focus",
    "Workspace",
    "Progress",
    "Verification",
    "Blockers",
    "Next action",
];
// DECISION: D191
pub fn state_template() -> String {
    let sections: Vec<String> = STATE_SECTIONS
        .iter()
        .map(|heading| format!("## {heading}\n\nNot recorded.\n"))
        .collect();
    format!("# State\n\n{}", sections.join("\n"))
}
// DECISION: D191
pub fn reset_state(path: &Path) -> Result<()> {
    fs::write(path, state_template())?;
    Ok(())
}
// DECISION: D191
pub fn state_holds_notes(path: &Path, committed: &[u8]) -> Result<bool> {
    let working = fs::read(path)?;
    Ok(working != state_template().as_bytes() && working != committed)
}
#[derive(Clone, Copy)]
pub enum Catalog {
    Decisions,
    Invariants,
}
impl Catalog {
    pub fn directory(self) -> &'static str {
        match self {
            Self::Decisions => "Decisions",
            Self::Invariants => "Invariants",
        }
    }
    fn prefix(self) -> char {
        match self {
            Self::Decisions => 'D',
            Self::Invariants => 'I',
        }
    }
    pub fn columns(self) -> &'static [&'static str] {
        match self {
            Self::Decisions => &["ID", "Decision", "Applies in"],
            Self::Invariants => &["ID", "Invariant", "Enforced by"],
        }
    }
    pub fn detail_sections(self) -> &'static [&'static str] {
        match self {
            Self::Decisions => &["Decision", "Reasons", "Alternatives"],
            Self::Invariants => &["Predicate", "Oracle"],
        }
    }
}
// DECISION: D236
pub const PRIOR_DECISION_SECTIONS: &[&str] =
    &["Context", "Chosen", "Rejected", "Rationale", "Consequences"];

pub struct Row {
    pub id: String,
    pub detail: String,
    pub cells: Vec<String>,
}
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
// DECISION: D219
pub fn exception_links(cell: &str) -> Vec<Link> {
    cell.split("[exception ")
        .skip(1)
        .filter_map(|tail| {
            let (name, rest) = tail.split_once("](")?;
            let (path, _) = rest.split_once(')')?;
            Some(Link {
                name: name.into(),
                path: path.into(),
            })
        })
        .collect()
}
pub fn links(cell: &str) -> Vec<String> {
    let mut remaining = cell;
    let mut output = Vec::new();
    while let Some((_, tail)) = remaining.split_once("](") {
        let Some((path, rest)) = tail.split_once(')') else {
            break;
        };
        output.push(path.to_owned());
        remaining = rest;
    }
    output
}
pub fn table(path: &Path, catalog: Catalog) -> Result<Vec<Row>> {
    let source = fs::read_to_string(path)?;
    parse_table(&source, path, catalog)
}
pub fn parse_table(source: &str, path: &Path, catalog: Catalog) -> Result<Vec<Row>> {
    let expected = catalog.columns();
    let columns = expected.len();
    let mut ids = HashSet::new();
    let mut rows = Vec::new();
    let mut header = false;
    for line in source
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
    {
        let cells = table_cells(line, path, columns)?;
        let header_row = cells[0] == "ID";
        if header_row {
            ensure!(
                cells == expected,
                "{}: invalid table header",
                path.display()
            );
            header = true;
            continue;
        }
        let separator = cells
            .iter()
            .all(|cell| !cell.is_empty() && cell.chars().all(|c| matches!(c, '-' | ':' | ' ')));
        if separator {
            continue;
        }
        rows.push(parse_row(cells, path, catalog, &mut ids)?);
    }
    ensure!(header, "{}: missing table header", path.display());
    Ok(rows)
}
fn table_cells(line: &str, path: &Path, columns: usize) -> Result<Vec<String>> {
    let cells: Vec<String> = line
        .trim()
        .trim_matches('|')
        .split('|')
        .map(|cell| cell.trim().to_owned())
        .collect();
    ensure!(
        cells.len() == columns,
        "{}: expected {columns} columns",
        path.display()
    );
    Ok(cells)
}
fn parse_row(
    cells: Vec<String>,
    path: &Path,
    catalog: Catalog,
    ids: &mut HashSet<String>,
) -> Result<Row> {
    let Link {
        name: id,
        path: detail,
    } = link(&cells[0])?;
    ensure!(
        id.strip_prefix(catalog.prefix())
            .is_some_and(|number| !number.is_empty() && number.chars().all(|c| c.is_ascii_digit()))
            && ids.insert(id.clone()),
        "{}: invalid or duplicate ID {id}",
        path.display()
    );
    ensure!(
        cells.iter().all(|s| !s.trim().is_empty()),
        "{id}: empty table cell"
    );
    Ok(Row { id, detail, cells })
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
    ensure!(
        body && headings == required,
        "{}: sections must be {:?}",
        path.display(),
        required
    );
    Ok(())
}
pub fn number(digits: &str) -> Option<u32> {
    let number: u32 = digits.parse().ok()?;
    let canonical = number.to_string() == digits;
    canonical.then_some(number)
}
pub fn target(context: &Context, memory: &Path, value: &str) -> Result<PathBuf> {
    ensure!(
        !Path::new(value).is_absolute(),
        "memory link must be relative: {value}"
    );
    let path = crate::shared::fs_with_context::resolve(&memory.join(value))?;
    ensure!(
        path.starts_with(&context.root) && path.is_file(),
        "missing or escaping memory link: {value}"
    );
    Ok(path)
}
