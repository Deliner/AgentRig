use crate::structural_lint::architecture::contract_rules::Issue;

#[derive(Default, Debug)]
pub struct References {
    pub items: Vec<Reference>,
    pub issues: Vec<Issue>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    PythonModule(String),
    PythonFrom { module: String, names: Vec<String> },
}

#[derive(Debug, PartialEq, Eq)]
pub struct Reference {
    pub line: usize,
    pub target: Target,
}
