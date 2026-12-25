use super::catalog::{Catalog, Heading, Row, exception_links};
use super::mentions::mentioned;
use crate::project_memory::documents::sections_of;
use crate::system_access::fs_with_context as fs;
use anyhow::{Context as _, Result, bail, ensure};
use std::path::Path;

const AREAS: [&str; 8] = [
    "структура",
    "модель данных",
    "алгоритм",
    "исполнение",
    "хранение",
    "обмен",
    "зависимость",
    "сборка",
];
const MOTIVES: [&str; 8] = [
    "производительность",
    "безопасность",
    "корректность",
    "цена для агента",
    "простота",
    "кроссплатформенность",
    "качество результата",
    "внешнее ограничение",
];
const AREA: &str = "Область";
const MOTIVE: &str = "Мотив";
pub(super) const WHY: &str = "Почему";
pub(super) const EXCEPTIONS: &str = "Исключения";

pub(super) struct Line<'a> {
    pub number: usize,
    pub section: &'a str,
    pub text: &'a str,
}

pub(super) fn lines(source: &str) -> impl Iterator<Item = Line<'_>> {
    source
        .lines()
        .enumerate()
        .scan("", |section, (index, text)| {
            if let Some(heading) = text.strip_prefix("## ") {
                *section = heading;
            }
            Some(Line {
                number: index + 1,
                section,
                text,
            })
        })
}

#[derive(Clone, Copy)]
pub(super) struct Record<'a>(pub &'a str);

impl<'a> Record<'a> {
    pub fn section(self, name: &'a str) -> impl Iterator<Item = &'a str> {
        lines(self.0)
            .filter(move |line| line.section == name && !line.text.starts_with("## "))
            .map(|line| line.text)
    }

    fn value(self, name: &'a str) -> &'a str {
        let mut body = self.section(name).map(str::trim);
        body.find(|text| !text.is_empty()).unwrap_or_default()
    }
}

fn layout(source: &str) -> Vec<&'static str> {
    let mut required = vec![AREA, MOTIVE];
    required.extend(match Record(source).value(MOTIVE) {
        "производительность" => Some("Замер"),
        "безопасность" => Some("Граница доверия"),
        _ => None,
    });
    required.extend(["Решение", WHY, "Отвергнуто"]);
    let excepting = lines(source).any(|line| line.section == EXCEPTIONS);
    required.extend(excepting.then_some(EXCEPTIONS));
    required
}

pub(super) fn headed(source: &str, row: &Row, catalog: Catalog) -> Result<()> {
    let id = &row.id;
    let mut preamble = lines(source)
        .take_while(|line| line.section.is_empty())
        .map(|line| line.text);
    let named = preamble
        .next()
        .is_some_and(|line| catalog.heads(Heading { line, id }));
    ensure!(
        named,
        "{id}: the first line of {} must be `# {id}`",
        row.detail
    );
    if let Some(stray) = preamble.find(|text| !text.trim().is_empty()) {
        bail!(
            "{id}: only empty lines stand between the heading of {} and its first section, not «{stray}»",
            row.detail
        );
    }
    Ok(())
}

fn excepting(source: &str) -> Result<()> {
    let mut listed = Record(source)
        .section(EXCEPTIONS)
        .map(|line| line.trim().trim_prefix("- "))
        .filter(|line| !line.is_empty());
    let prose = listed.find(|line| {
        let links = exception_links(line);
        let mut written = links.iter().map(|link| {
            format!(
                "[exception {name}]({path})",
                name = link.name,
                path = link.path
            )
        });
        !written.any(|link| link == *line)
    });
    if let Some(prose) = prose {
        bail!("«{EXCEPTIONS}» holds only lines `[exception RULE](FILE)`, not «{prose}»");
    }
    Ok(())
}

pub(super) fn check(path: &Path, row: &Row) -> Result<()> {
    let source = fs::read_to_string(path)?;
    headed(&source, row, Catalog::Decisions)?;
    let shown = path.display();
    for (name, known, indexed) in [
        (AREA, AREAS, &row.cells[2]),
        (MOTIVE, MOTIVES, &row.cells[3]),
    ] {
        let named = Record(&source).value(name);
        let unknown = !named.is_empty() && !known.contains(&named);
        if unknown {
            bail!(
                "{shown}: {name} «{named}» is not one of: {all}",
                all = known.join(", ")
            );
        }
        let agreed = named.is_empty() || named == indexed;
        ensure!(
            agreed,
            "{id}: the index gives {name} «{indexed}», the record «{named}»",
            id = row.id
        );
    }
    sections_of(&source, path, &layout(&source))?;
    excepting(&source).with_context(|| row.id.clone())?;
    let outside = lines(&source)
        .filter(|line| !line.section.is_empty() && line.section != WHY)
        .find(|line| mentioned(line.text).next().is_some());
    if let Some(line) = outside {
        bail!(
            "{shown}:{number}: a link to a decision or invariant belongs in «{WHY}», not in «{section}»",
            number = line.number,
            section = line.section
        );
    }
    Ok(())
}
