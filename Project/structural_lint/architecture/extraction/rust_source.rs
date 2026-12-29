use super::{
    parsed_text::ParsedText,
    rust::{self, RustFacts},
};
use crate::structural_lint::{architecture::contract_rules::Issue, source_reading::Code};
use anyhow::Result;
use std::path::Path;

#[derive(Default)]
pub struct RustSource {
    pub facts: RustFacts,
    pub declares_only: bool,
    pub malformed: Option<Issue>,
}

impl RustSource {
    pub fn read(path: &Path, text: &str) -> Result<Self> {
        let parsed = ParsedText::read(path, text)?;
        let Some(error) = parsed.malformed() else {
            return Ok(Self::of(path, &parsed));
        };
        let statement = format!("{text}\n;");
        let statement = ParsedText::read(path, &statement)?;
        let body = format!("const _: () = {{{text}\n}};");
        let body = ParsedText::read(path, &body)?;
        let an_expression = statement.malformed().or(body.malformed()).is_none();
        if an_expression {
            return Ok(Self::of(path, &statement));
        }
        Ok(Self {
            malformed: Some(Issue {
                path: path.into(),
                line: Some(error.start_position().row + 1),
                message: "dependency analysis incomplete: malformed source syntax".to_owned(),
            }),
            ..Self::default()
        })
    }

    fn of(path: &Path, parsed: &ParsedText<'_>) -> Self {
        let text = Code::new(path, parsed.text);
        let root = parsed.tree.root_node();
        Self {
            facts: rust::facts(root, text),
            declares_only: rust::declares_only(root),
            malformed: None,
        }
    }
}
