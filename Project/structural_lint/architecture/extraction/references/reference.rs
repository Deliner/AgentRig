use crate::structural_lint::architecture::contract_rules::{Issue, Relation};

#[derive(Default, Debug)]
pub struct References {
    pub items: Vec<Reference>,
    pub issues: Vec<Issue>,
    pub rust_items: Vec<RustItem>,
    pub rust_imports: Vec<RustImport>,
    pub rust_macros: Vec<RustItem>,
    pub rust_generated: Vec<Vec<String>>,
    pub propagated_calls: Vec<PropagatedCall>,
    pub path_visibilities: Vec<PathVisibility>,
    pub declares_only: bool,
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

#[derive(Debug)]
pub struct RustItem {
    pub name: String,
    pub scope: Vec<String>,
    pub offered: Option<usize>,
    pub visibility: Visibility,
}

#[derive(Clone, Copy, Debug)]
pub enum Visibility {
    Private,
    Restricted,
    Public,
}

impl Visibility {
    pub fn shown(self) -> bool {
        match self {
            Self::Private => false,
            Self::Restricted | Self::Public => true,
        }
    }
    pub fn public(self) -> bool {
        match self {
            Self::Private | Self::Restricted => false,
            Self::Public => true,
        }
    }
}

#[derive(Debug)]
pub struct RustImport {
    pub name: String,
    pub path: String,
    pub scope: Vec<String>,
    pub visibility: Visibility,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    RustPath {
        path: String,
        scope: Vec<String>,
    },
    RustMacro(RustMacro),
    RustDerive {
        path: String,
        scope: Vec<String>,
    },
    RustModule {
        path: Vec<String>,
        inline: bool,
        private: bool,
        file: Option<String>,
    },
    // DECISION: D136
    RustInclude {
        file: String,
        scope: Vec<String>,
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
}

#[derive(Debug, PartialEq, Eq)]
pub struct Reference {
    pub line: usize,
    pub target: Target,
    pub test: bool,
}
