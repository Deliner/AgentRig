use super::catalog::{self, Catalog, Row};
use super::mentions::mentioned;
use super::record::{self, Record};
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result};
use std::{collections::BTreeSet, path::Path};

struct Recorded {
    row: Row,
    detail: String,
}

impl Recorded {
    fn stands_on(&self) -> BTreeSet<&str> {
        Record(&self.detail)
            .section(record::WHY)
            .flat_map(mentioned)
            .filter(|id| *id != self.row.id)
            .collect()
    }
}

fn records(memory: &Path, catalog: Catalog) -> Result<Vec<Recorded>> {
    catalog::index(memory, catalog)?
        .rows
        .into_iter()
        .map(|row| {
            let detail = fs::read_to_string(memory.join(&row.detail))?;
            Ok(Recorded { row, detail })
        })
        .collect()
}

pub fn lookup(memory: &Path, catalog: Catalog, id: &str) -> Result<String> {
    let mut all = records(memory, Catalog::Decisions)?;
    all.extend(records(memory, Catalog::Invariants)?);
    let found = all
        .iter()
        .find(|recorded| recorded.row.id == id && catalog.number(id).is_some())
        .with_context(|| format!("{id} is not recorded in {}", catalog.index()))?;
    let mut text = match catalog {
        Catalog::Decisions => found.detail.trim_end().to_owned(),
        Catalog::Invariants => format!(
            "{rule}\nTest: {test}\n\n{detail}",
            rule = found.row.cells[1],
            test = found.row.cells[2],
            detail = found.detail.trim_end()
        ),
    };
    let on: Vec<&str> = found.stands_on().into_iter().collect();
    let borne: Vec<&str> = all
        .iter()
        .filter(|other| other.stands_on().contains(id))
        .map(|other| other.row.id.as_str())
        .collect();
    for (relation, ids) in [("стоит на", on), ("на нём стоит", borne)] {
        let related = !ids.is_empty();
        if related {
            text = format!("{text}\n\n{relation} {}", ids.join(", "));
        }
    }
    Ok(text)
}
