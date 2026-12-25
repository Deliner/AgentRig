use crate::project_memory::documents::{number, sections_of};
use anyhow::{Context as _, Result, bail, ensure};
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
const DEFECT: &str = "Defect";
const REQUIRED: [&str; 3] = ["Goal", CRITERIA, "Out of scope"];
const OPTIONAL: [&str; 4] = ["Constraints", MATERIALS, OPEN, DEFECT];
const PRIOR: [&str; 3] = ["Context", "Proposal", "Expected benefit"];
const LABEL: &str = "AC";
const SCENARIO: [&str; 3] = ["Given", "When", "Then"];
const INVARIANT: &str = "Invariant:";
const MANUAL: &str = "Check: manual";
const ITEM: &str = "- ";
const KIND: &str = " — ";
const KINDS: [&str; 2] = ["requirement", "reference"];

pub(super) struct Layout<'a> {
    file: &'a Path,
    criteria: BTreeMap<u32, Criterion<'a>>,
    open: Option<usize>,
    materials: BTreeSet<&'a str>,
    listed: usize,
    ruled: usize,
}
struct Criterion<'a> {
    scenarios: usize,
    invariants: Vec<&'a str>,
    manual: bool,
    line: usize,
}
struct Block<'a> {
    heading: &'a str,
    line: usize,
    lines: Vec<&'a str>,
}

pub(super) fn prior(text: &str, file: &Path) -> bool {
    sections_of(text, file, &PRIOR).is_ok()
}
pub(super) fn parse<'a>(text: &'a str, file: &'a Path) -> Result<Layout<'a>> {
    let lines: Vec<&str> = text.lines().collect();
    let sections = blocks(&lines, SECTION);
    ordered(&sections, file)?;
    complete(&sections, file)?;
    let find = |name: &str| sections.iter().find(|section| section.heading == name);
    let body = |name: &str| find(name).map_or(&[][..], |section| section.lines.as_slice());
    let place = |name: &str| find(name).map(|section| section.line);
    let ruled = place(CRITERIA).unwrap_or(1);
    Ok(Layout {
        file,
        criteria: criteria(body(CRITERIA), ruled, file)?,
        open: place(OPEN),
        materials: body(MATERIALS).iter().copied().filter_map(entry).collect(),
        listed: place(MATERIALS).unwrap_or(1),
        ruled,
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
                "{file}: {MATERIALS} names no {asset}; list it as {} (line {})",
                forms.join(" or "),
                self.listed
            );
        }
        Ok(())
    }
    pub(super) fn ready(&self, moved: &BTreeMap<u32, usize>, shelf: &str) -> Result<()> {
        let file = self.file.display();
        if let Some(line) = self.open {
            bail!("{file}: a card enters {shelf}/ only without the section {OPEN} (line {line})");
        }
        let ruled = !self.criteria.is_empty();
        ensure!(
            ruled,
            "{file}: a card enters {shelf}/ only with a criterion headed {CRITERION}{LABEL}1. followed by its rule (line {})",
            self.ruled
        );
        for (criterion, stated) in &self.criteria {
            let scenarios = stated.scenarios + moved.get(criterion).copied().unwrap_or_default();
            ensure!(
                scenarios > 0,
                "{file}: {LABEL}{criterion} has no scenario; a card enters {shelf}/ only with a {} row under each criterion or under {SECTION}{LABEL}{criterion} in its {SCENARIOS} (line {})",
                SCENARIO.join(", "),
                stated.line
            );
        }
        Ok(())
    }
    pub(super) fn confirmed(&self, evidence: &str) -> Result<()> {
        let named: BTreeSet<u32> = evidence
            .split(|part: char| !part.is_alphanumeric())
            .filter_map(|word| number(word.strip_prefix(LABEL)?))
            .collect();
        for (criterion, stated) in &self.criteria {
            ensure!(
                named.contains(criterion),
                "{}: {LABEL}{criterion} has no evidence; a file in results/ names each criterion and what confirms it (line {})",
                self.file.display(),
                stated.line
            );
        }
        Ok(())
    }
    pub(super) fn bound(&self, recorded: &BTreeSet<String>) -> Result<()> {
        let file = self.file.display();
        for (criterion, stated) in &self.criteria {
            let line = stated.line;
            match (stated.invariants.is_empty(), stated.manual) {
                (true, false) => bail!(
                    "{file}: {LABEL}{criterion} has neither `{INVARIANT} INNN` nor `{MANUAL}`; record what it demands as an invariant and name it under the heading, by the skill edit-invariants; only the user agrees to `{MANUAL}` (line {line})"
                ),
                (false, true) => bail!(
                    "{file}: {LABEL}{criterion} has both `{INVARIANT} INNN` and `{MANUAL}`; a criterion that no program can check is no invariant (line {line})"
                ),
                (true, true) | (false, false) => {}
            }
            let unrecorded = stated.invariants.iter().find(|id| !recorded.contains(**id));
            if let Some(id) = unrecorded {
                bail!(
                    "{file}: {LABEL}{criterion} names the invariant {id}, which Invariants.md does not hold; each line `{INVARIANT} INNN` names one recorded invariant (line {line})"
                );
            }
        }
        Ok(())
    }
}
fn blocks<'a>(lines: &[&'a str], prefix: &str) -> Vec<Block<'a>> {
    let mut blocks: Vec<Block<'a>> = Vec::new();
    for (index, &line) in lines.iter().enumerate() {
        if let Some(heading) = line.strip_prefix(prefix) {
            let heading = heading.trim();
            blocks.push(Block {
                heading,
                line: index.saturating_add(1),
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
            .with_context(|| {
                let line = section.line;
                format!(
                    "{file}: {name} is no card section; {} (line {line})",
                    order()
                )
            })?;
        let follows = last.is_none_or(|previous| position > previous);
        ensure!(
            follows,
            "{file}: the section {name} comes twice or out of order; {} (line {})",
            order(),
            section.line
        );
        let filled = section.lines.iter().any(|line| !line.trim().is_empty());
        ensure!(
            filled,
            "{file}: the section {name} is empty (line {})",
            section.line
        );
        last = Some(position);
    }
    Ok(())
}
fn complete(sections: &[Block<'_>], file: &Path) -> Result<()> {
    let file = file.display();
    for required in REQUIRED {
        let present = sections.iter().any(|section| section.heading == required);
        ensure!(
            present,
            "{file}: a card needs the section {required}; {} (line 1)",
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
fn criteria<'a>(
    lines: &[&'a str],
    section: usize,
    file: &Path,
) -> Result<BTreeMap<u32, Criterion<'a>>> {
    let file = file.display();
    let mut criteria = BTreeMap::new();
    for block in blocks(lines, CRITERION) {
        let heading = block.heading;
        let line = section.saturating_add(block.line);
        let numbered = criterion(heading).with_context(|| {
            format!(
                "{file}: {CRITERION}{heading} is no criterion; a criterion is headed {CRITERION}{LABEL}1. followed by its rule (line {line})"
            )
        })?;
        let invariants = block.lines.iter();
        let invariants = invariants.filter_map(|line| line.strip_prefix(INVARIANT));
        let stated = Criterion {
            scenarios: scenarios(&block.lines),
            invariants: invariants.map(str::trim).collect(),
            manual: block.lines.iter().any(|line| line.trim_end() == MANUAL),
            line,
        };
        let first = criteria.insert(numbered, stated).is_none();
        ensure!(
            first,
            "{file}: {LABEL}{numbered} heads two criteria; each criterion of a card has its own number (line {line})"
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
