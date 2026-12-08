// DECISION: D236
use super::catalog::Row;
use super::mentions::mentioned;
use crate::project_memory::documents::sections_of;
use crate::shared::fs_with_context as fs;
use anyhow::{Result, bail, ensure};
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
pub const WHY: &str = "Почему";
pub const EXCEPTIONS: &str = "Исключения";

pub struct Line<'a> {
    pub number: usize,
    pub section: &'a str,
    pub text: &'a str,
}

pub fn lines(source: &str) -> impl Iterator<Item = Line<'_>> {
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
pub struct Record<'a>(pub &'a str);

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

pub fn check(path: &Path, row: &Row) -> Result<()> {
    let source = fs::read_to_string(path)?;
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
