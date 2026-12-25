use crate::project_memory::documents::{Link, link, table_cells};
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use std::{
    collections::{BTreeSet, HashSet},
    path::Path,
};

pub(super) struct Heading<'a> {
    pub line: &'a str,
    pub id: &'a str,
}

#[derive(Clone, Copy)]
pub enum Catalog {
    Decisions,
    Invariants,
}

impl Catalog {
    pub const ALL: [Self; 2] = [Self::Decisions, Self::Invariants];

    pub fn directory(self) -> &'static str {
        match self {
            Self::Decisions => "Decisions",
            Self::Invariants => "Invariants",
        }
    }
    pub fn index(self) -> String {
        format!("{}.md", self.directory())
    }
    fn prefix(self) -> char {
        match self {
            Self::Decisions => 'D',
            Self::Invariants => 'I',
        }
    }
    pub fn columns(self) -> &'static [&'static str] {
        match self {
            Self::Decisions => &["ID", "Решение", "Область", "Мотив"],
            Self::Invariants => &["ID", "Invariant", "Enforced by"],
        }
    }
    pub fn id(self, number: u32) -> String {
        format!("{}{number:03}", self.prefix())
    }
    pub fn number(self, id: &str) -> Option<u32> {
        let digits = id.strip_prefix(self.prefix())?;
        let numbered = digits.len() >= 3 && digits.bytes().all(|byte| byte.is_ascii_digit());
        numbered.then(|| digits.parse().ok()).flatten()
    }
    pub fn detail(self, id: &str) -> String {
        let digits = id.trim_prefix(self.prefix());
        format!("{}/{digits}.md", self.directory())
    }
    pub fn recorded(self, file: &str) -> Option<String> {
        let digits = file.strip_suffix(".md")?;
        let id = format!("{}{digits}", self.prefix());
        self.number(&id).map(|_| id)
    }
    pub(super) fn heads(self, heading: Heading<'_>) -> bool {
        let written = heading.line.strip_prefix("# ");
        let title = written.and_then(|written| written.strip_prefix(heading.id));
        title.is_some_and(|title| match self {
            Self::Decisions => title.is_empty(),
            Self::Invariants => title.is_empty() || title.starts_with(" — "),
        })
    }
}

pub const NEXT: &str = "Next: ";

pub(super) struct Row {
    pub id: String,
    pub detail: String,
    pub cells: Vec<String>,
}

pub(super) struct Index {
    pub rows: Vec<Row>,
    pub next: u32,
}

fn recorded_next(source: &str, catalog: Catalog) -> Option<u32> {
    source
        .lines()
        .find_map(|line| line.strip_prefix(NEXT))
        .and_then(|id| catalog.number(id.trim()))
}

pub(super) fn index(memory: &Path, catalog: Catalog) -> Result<Index> {
    let path = memory.join(catalog.index());
    let source = fs::read_to_string(&path)?;
    let rows = table(&source, &path, catalog)?;
    let shown = path.display();
    let Some(next) = recorded_next(&source, catalog) else {
        anyhow::bail!(
            "{shown}: a line `{NEXT}{}` must name the next number",
            catalog.id(1)
        );
    };
    let unissued = rows
        .iter()
        .find(|row| catalog.number(&row.id).is_some_and(|number| number >= next));
    if let Some(row) = unissued {
        anyhow::bail!(
            "{shown}: {id} is not below the next number {next}",
            id = row.id,
            next = catalog.id(next)
        );
    }
    Ok(Index { rows, next })
}

pub fn next_decision(memory: &Path) -> Result<String> {
    let catalog = Catalog::Decisions;
    Ok(catalog.id(index(memory, catalog)?.next))
}

pub fn invariants(memory: &Path) -> Result<BTreeSet<String>> {
    let rows = index(memory, Catalog::Invariants)?.rows;
    Ok(rows.into_iter().map(|row| row.id).collect())
}

fn table(source: &str, path: &Path, catalog: Catalog) -> Result<Vec<Row>> {
    let expected = catalog.columns();
    let columns = expected.len();
    let mut ids = HashSet::new();
    let mut rows = Vec::new();
    let mut header = false;
    for line in source
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
    {
        let cells = table_cells(line);
        ensure!(
            cells.len() == columns,
            "{}: expected {columns} columns",
            path.display()
        );
        let header_row = cells[0] == "ID";
        if header_row {
            let known = cells == expected;
            ensure!(known, "{}: invalid table header", path.display());
            header = true;
            continue;
        }
        let separator = rules(&cells);
        if separator {
            continue;
        }
        let row = row(cells, catalog)?;
        ensure!(
            ids.insert(row.id.clone()),
            "{}: invalid or duplicate ID {id}",
            path.display(),
            id = row.id
        );
        rows.push(row);
    }
    ensure!(header, "{}: missing table header", path.display());
    Ok(rows)
}

fn rules(cells: &[String]) -> bool {
    cells
        .iter()
        .all(|cell| !cell.is_empty() && cell.chars().all(|c| matches!(c, '-' | ':' | ' ')))
}

fn row(cells: Vec<String>, catalog: Catalog) -> Result<Row> {
    let Link {
        name: id,
        path: detail,
    } = match catalog {
        Catalog::Decisions => Link {
            name: cells[0].clone(),
            path: catalog.detail(&cells[0]),
        },
        Catalog::Invariants => link(&cells[0])?,
    };
    ensure!(
        catalog.number(&id).is_some(),
        "invalid or duplicate ID {id}"
    );
    ensure!(
        cells.iter().all(|s| !s.trim().is_empty()),
        "{id}: empty table cell"
    );
    Ok(Row { id, detail, cells })
}

pub(super) struct Entry {
    pub id: String,
    pub phrase: String,
}

pub(super) struct Earlier {
    pub entries: Vec<Entry>,
    pub next: u32,
}

pub(super) fn earlier(source: &str, catalog: Catalog) -> Earlier {
    let entries: Vec<Entry> = source
        .lines()
        .filter(|line| line.trim_start().starts_with('|'))
        .filter_map(|line| {
            let mut cells = table_cells(line).into_iter();
            let first = cells.next()?;
            let id = link(&first).map_or(first, |link| link.name);
            catalog.number(&id)?;
            let phrase = cells.next()?;
            Some(Entry { id, phrase })
        })
        .collect();
    let after_last = entries
        .iter()
        .filter_map(|entry| catalog.number(&entry.id))
        .max()
        .map_or(1, |last| last.saturating_add(1));
    Earlier {
        next: recorded_next(source, catalog).unwrap_or(after_last),
        entries,
    }
}

pub(super) fn exception_links(section: &str) -> Vec<Link> {
    section
        .split("[exception ")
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
