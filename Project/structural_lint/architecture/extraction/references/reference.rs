use super::macro_rule::{MacroBody, MacroCall, PlacedCall};
use super::namespace::Namespace;
use crate::structural_lint::architecture::contract_rules::{Issue, Relation};

#[derive(Default, Debug)]
pub struct References {
    pub items: Vec<Reference>,
    pub issues: Vec<Issue>,
    pub rust_conditions: Vec<String>,
    pub rust_items: Vec<RustItem>,
    pub rust_variants: Vec<RustVariant>,
    pub rust_imports: Vec<RustImport>,
    pub rust_crates: Vec<RustImport>,
    pub bare_names: Vec<BareName>,
    pub rust_macros: Vec<RustItem>,
    pub rust_generated: Vec<Generated>,
    pub macro_bodies: Vec<MacroBody>,
    pub macro_calls: Vec<PlacedCall>,
    pub propagated_calls: Vec<PropagatedCall>,
    pub path_visibilities: Vec<PathVisibility>,
    pub declares_only: bool,
}

#[derive(Debug)]
pub struct BareName {
    pub name: String,
    pub namespace: Namespace,
    pub scope: Vec<String>,
    pub at: usize,
    pub within: Vec<MacroCall>,
    pub blocks: Vec<BlockNames>,
    pub bound: bool,
    pub line: usize,
}

// DECISION: D105
#[derive(Debug)]
pub struct BlockNames {
    pub calls: Vec<MacroCall>,
    pub lines: Vec<Brought>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Opening {
    Named,
    Wildcard,
}

impl Opening {
    pub fn wildcard(self) -> bool {
        match self {
            Self::Wildcard => true,
            Self::Named => false,
        }
    }
}

pub fn both_conditions(mut inner: Vec<String>, outer: &[String]) -> Vec<String> {
    for condition in outer {
        let new = !inner.contains(condition);
        inner.extend(new.then(|| condition.clone()));
    }
    inner
}

// DECISION: D136
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Brought {
    pub named: String,
    pub rest: String,
    pub opening: Opening,
    pub conditions: Vec<String>,
    pub level: usize,
}

impl Brought {
    pub fn own() -> Self {
        Self {
            named: "self".into(),
            rest: String::new(),
            opening: Opening::Named,
            conditions: Vec::new(),
            level: 0,
        }
    }

    pub fn under(self, conditions: &[String]) -> Self {
        let conditions = both_conditions(self.conditions, conditions);
        Self { conditions, ..self }
    }

    pub fn itself(&self) -> bool {
        self.named == "self"
    }

    pub fn path(&self) -> String {
        match self.rest.is_empty() {
            true => self.named.clone(),
            false => format!("{named}::{rest}", named = self.named, rest = self.rest),
        }
    }

    pub fn owner(&self) -> &str {
        self.named.rsplit_once("::").map_or("", |(owner, _)| owner)
    }
}

#[derive(Debug)]
pub struct Generated {
    pub scope: Vec<String>,
}

#[derive(Debug)]
pub struct RustVariant {
    pub scope: Vec<String>,
    pub owner: String,
    pub name: String,
}

#[derive(Debug)]
pub struct PropagatedCall {
    pub method: String,
    pub line: usize,
}

#[derive(Debug)]
pub struct PathVisibility {
    pub written: String,
    pub line: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Access {
    Public,
    Limited,
    Private,
}

impl Access {
    pub fn narrowed(self, other: Self) -> Self {
        match (self, other) {
            (Self::Private, _) | (_, Self::Private) => Self::Private,
            (Self::Limited, _) | (_, Self::Limited) => Self::Limited,
            (Self::Public, Self::Public) => Self::Public,
        }
    }

    pub fn widened(self, other: Self) -> Self {
        match (self, other) {
            (Self::Public, _) | (_, Self::Public) => Self::Public,
            (Self::Limited, _) | (_, Self::Limited) => Self::Limited,
            (Self::Private, Self::Private) => Self::Private,
        }
    }

    pub fn public(self) -> bool {
        match self {
            Self::Public => true,
            Self::Limited | Self::Private => false,
        }
    }

    pub fn private(self) -> bool {
        match self {
            Self::Private => true,
            Self::Public | Self::Limited => false,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PathEnd {
    Module,
    TypeFirst,
    Type,
    Name,
    Unwritten,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WrittenIn {
    Module,
    UseLine,
    MacroRule,
}

#[derive(Debug)]
pub struct RustItem {
    pub name: String,
    pub scope: Vec<String>,
    pub access: Access,
    pub conditions: Vec<String>,
    pub offered: Option<usize>,
    pub namespace: Namespace,
}

#[derive(Debug)]
pub struct RustImport {
    pub name: String,
    pub path: String,
    pub end: PathEnd,
    pub scope: Vec<String>,
    pub access: Access,
    pub conditions: Vec<String>,
    pub test: bool,
}

impl RustImport {
    pub fn excludes(&self, item: &RustItem) -> bool {
        !self.test && self.conditions != item.conditions
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    RustPath {
        path: String,
        end: PathEnd,
        scope: Vec<String>,
        brought: Vec<Brought>,
        written_in: WrittenIn,
    },
    RustMacro(RustMacro),
    RustDerive {
        path: String,
        scope: Vec<String>,
    },
    RustModule {
        path: Vec<String>,
        inline: bool,
        access: Access,
        conditions: Vec<String>,
        file: Option<String>,
    },
    // DECISION: D136
    RustInclude {
        file: String,
        scope: Vec<String>,
        conditions: Vec<String>,
    },
    PythonModule(String),
    PythonFrom {
        module: String,
        names: Vec<String>,
    },
}
impl Target {
    pub fn relation(&self) -> Relation {
        match self {
            Self::RustModule { .. } | Self::RustInclude { .. } => Relation::Declaration,
            Self::RustPath { .. }
            | Self::RustMacro(_)
            | Self::RustDerive { .. }
            | Self::PythonModule(_)
            | Self::PythonFrom { .. } => Relation::Use,
        }
    }
    pub fn expansion(&self) -> bool {
        match self {
            Self::RustMacro(_) | Self::RustDerive { .. } => true,
            Self::RustPath { .. }
            | Self::RustModule { .. }
            | Self::RustInclude { .. }
            | Self::PythonModule(_)
            | Self::PythonFrom { .. } => false,
        }
    }
    pub fn end(&self) -> PathEnd {
        match self {
            Self::RustPath { end, .. } => *end,
            Self::RustMacro(_)
            | Self::RustDerive { .. }
            | Self::RustModule { .. }
            | Self::RustInclude { .. }
            | Self::PythonModule(_)
            | Self::PythonFrom { .. } => PathEnd::Name,
        }
    }
    pub(super) fn repeatable(&self) -> bool {
        match self {
            Self::RustModule { .. } => true,
            Self::RustPath { .. }
            | Self::RustMacro(_)
            | Self::RustDerive { .. }
            | Self::RustInclude { .. }
            | Self::PythonModule(_)
            | Self::PythonFrom { .. } => false,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RustMacro {
    pub path: String,
    pub scope: Vec<String>,
    pub literal: Option<String>,
    pub brought: Vec<Brought>,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Reference {
    pub line: usize,
    pub target: Target,
    pub test: bool,
}
