// DECISION: D245
use super::documents::{number, sections_of};
use anyhow::{Context as _, Result, ensure};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

pub(super) const SCENARIOS: &str = "scenarios.md";
const SECTION: &str = "## ";
const CRITERION: &str = "### ";
const CRITERIA: &str = "Criteria";
const MATERIALS: &str = "Materials";
const OPEN: &str = "Open";
const REQUIRED: [&str; 3] = ["Goal", CRITERIA, "Out of scope"];
const OPTIONAL: [&str; 3] = ["Constraints", MATERIALS, OPEN];
const PRIOR: [&str; 3] = ["Context", "Proposal", "Expected benefit"];
const LABEL: &str = "AC";
const SCENARIO: [&str; 3] = ["Given", "When", "Then"];
const ITEM: &str = "- ";
const KIND: &str = " — ";
const KINDS: [&str; 2] = ["requirement", "reference"];

pub(super) struct Layout<'a> {
    file: &'a Path,
    criteria: BTreeMap<u32, usize>,
    open: bool,
    materials: BTreeSet<&'a str>,
}
struct Block<'a> {
    heading: &'a str,
    lines: Vec<&'a str>,
}

pub(super) fn prior(text: &str, file: &Path) -> bool {
    sections_of(text, file, &PRIOR).is_ok()
}
pub(super) fn parse<'a>(text: &'a str, file: &'a Path) -> Result<Layout<'a>> {
    let lines: Vec<&str> = text.lines().collect();
    let sections = blocks(&lines, SECTION);
    ordered(&sections, file)?;
    let body = |name: &str| {
        let section = sections.iter().find(|section| section.heading == name);
        section.map_or(&[][..], |section| section.lines.as_slice())
    };
    Ok(Layout {
        file,
        criteria: criteria(body(CRITERIA), file)?,
        open: sections.iter().any(|section| section.heading == OPEN),
        materials: body(MATERIALS).iter().copied().filter_map(entry).collect(),
    })
}
pub(super) fn moved(text: &str) -> BTreeMap<u32, usize> {
    let lines: Vec<&str> = text.lines().collect();
    let mut found = BTreeMap::new();
    for block in blocks(&lines, SECTION) {
        if let Some(criterion) = block.heading.strip_prefix(LABEL).and_then(number) {
            *found.entry(criterion).or_default() += scenarios(&block.lines);
        }
    }
    found
}
impl Layout<'_> {
    pub(super) fn names(&self, assets: &[String]) -> Result<()> {
        let file = self.file.display();
        for asset in assets {
            let named = self.materials.contains(asset.as_str());
            let forms = KINDS.map(|kind| format!("{ITEM}{asset}{KIND}{kind}"));
            ensure!(
                named,
                "{file}: {MATERIALS} names no {asset}; list it as {}",
                forms.join(" or ")
            );
        }
        Ok(())
    }
    pub(super) fn ready(&self, moved: &BTreeMap<u32, usize>, shelf: &str) -> Result<()> {
        let file = self.file.display();
        ensure!(
            !self.open,
            "{file}: a card enters {shelf}/ only without the section {OPEN}"
        );
        for (criterion, under) in &self.criteria {
            let scenarios = under + moved.get(criterion).copied().unwrap_or_default();
            ensure!(
                scenarios > 0,
                "{file}: {LABEL}{criterion} has no scenario; a card enters {shelf}/ only with a {} row under each criterion or under {SECTION}{LABEL}{criterion} in its {SCENARIOS}",
                SCENARIO.join(", ")
            );
        }
        Ok(())
    }
}
fn blocks<'a>(lines: &[&'a str], prefix: &str) -> Vec<Block<'a>> {
    let mut blocks: Vec<Block<'a>> = Vec::new();
    for &line in lines {
        if let Some(heading) = line.strip_prefix(prefix) {
            let heading = heading.trim();
            blocks.push(Block {
                heading,
                lines: Vec::new(),
            });
        } else if let Some(block) = blocks.last_mut() {
            block.lines.push(line);
        }
    }
    blocks
}
fn ordered(sections: &[Block<'_>], file: &Path) -> Result<()> {
    let file = file.display();
    let known: Vec<&str> = REQUIRED.into_iter().chain(OPTIONAL).collect();
    let mut last = None;
    for section in sections {
        let name = section.heading;
        let position = known
            .iter()
            .position(|known| *known == name)
            .with_context(|| format!("{file}: {name} is no card section; {}", order()))?;
        let follows = last.is_none_or(|previous| position > previous);
        ensure!(
            follows,
            "{file}: the section {name} comes twice or out of order; {}",
            order()
        );
        let filled = section.lines.iter().any(|line| !line.trim().is_empty());
        ensure!(filled, "{file}: the section {name} is empty");
        last = Some(position);
    }
    for required in REQUIRED {
        let present = sections.iter().any(|section| section.heading == required);
        ensure!(
            present,
            "{file}: a card needs the section {required}; {}",
            order()
        );
    }
    Ok(())
}
fn order() -> String {
    let required = REQUIRED.join(", ");
    let optional = OPTIONAL.join(", ");
    format!(
        "a card has the sections {required}, then {optional} when it needs them, each once and in this order"
    )
}
fn criteria(lines: &[&str], file: &Path) -> Result<BTreeMap<u32, usize>> {
    let file = file.display();
    let mut criteria = BTreeMap::new();
    for block in blocks(lines, CRITERION) {
        let heading = block.heading;
        let numbered = criterion(heading).with_context(|| {
            format!(
                "{file}: {CRITERION}{heading} is no criterion; a criterion is headed {CRITERION}{LABEL}1. followed by its rule"
            )
        })?;
        let first = criteria.insert(numbered, scenarios(&block.lines)).is_none();
        ensure!(
            first,
            "{file}: {LABEL}{numbered} heads two criteria; each criterion of a card has its own number"
        );
    }
    Ok(criteria)
}
fn criterion(heading: &str) -> Option<u32> {
    let (label, rule) = heading.split_once(". ")?;
    let numbered = number(label.strip_prefix(LABEL)?)?;
    let stated = !rule.trim().is_empty();
    stated.then_some(numbered)
}
fn scenarios(lines: &[&str]) -> usize {
    let tables = lines.split(|line| !line.trim_start().starts_with('|'));
    tables.map(rows).sum()
}
fn rows(table: &[&str]) -> usize {
    let [header, _, body @ ..] = table else {
        return 0;
    };
    let headed = cells(header) == SCENARIO;
    if headed {
        body.iter().filter(|row| filled(row)).count()
    } else {
        0
    }
}
fn cells(line: &str) -> Vec<&str> {
    let inner = line.trim().trim_prefix('|').trim_suffix('|');
    inner.split('|').map(str::trim).collect()
}
fn filled(row: &str) -> bool {
    let cells = cells(row);
    cells.len() == SCENARIO.len() && cells.iter().all(|cell| !cell.is_empty())
}
fn entry(line: &str) -> Option<&str> {
    let (path, kind) = line.trim().strip_prefix(ITEM)?.rsplit_once(KIND)?;
    let known = KINDS.contains(&kind.trim());
    known.then_some(path.trim())
}
