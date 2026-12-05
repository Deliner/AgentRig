// DECISION: D021
// DECISION: D036
use super::template::{CACHE, SOURCE};
use crate::project_memory::{CARD_DIRECTORIES, GLOSSARY, NORTH_STAR, STORED_MATERIALS};
use crate::shared::project_model::{Config, Paths};
use crate::structural_lint::architecture::CargoLayout;
use crate::structural_lint::rule_identities::{Kind, RUST_SEED, Structure};
use crate::structural_lint::rule_set::capabilities::{RULE_KINDS, example_rule};
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::BTreeSet;

// DECISION: D189
const FILE_EXTENSIONS: [&str; 15] = [
    ".py", ".sh", ".rs", ".go", ".c", ".h", ".cpp", ".cs", ".java", ".json", ".md", ".toml",
    ".txt", ".yaml", ".yml",
];
const MEMORY_REGISTRIES: [&str; 2] = ["Decisions", "Invariants"];

pub fn template(settings: &Config, rust: &CargoLayout, language: &str) -> Result<String> {
    let paths = &settings.paths;
    let mut rules: Vec<Value> = RULE_KINDS
        .iter()
        .filter(|kind| cataloged(**kind))
        .map(|kind| example(*kind, paths))
        .collect();
    rules.push(architecture(&paths.skills, rust));
    rules.push(program_language(paths, language));
    rules.extend(markdown(paths));
    let skipped = [".git", CACHE, "**/__pycache__", "**/.venv", "**/target"];
    let exclude: Vec<String> = skipped
        .into_iter()
        .chain([paths.skills.as_str()])
        .flat_map(|path| [path.to_owned(), format!("{path}/**")])
        .collect();
    let config = json!({
        "version": 1,
        "config_skill": format!("{}/repair/SKILL.md", paths.skills),
        "exclude": exclude,
        "rules": rules,
    });
    crate::shared::strict_yaml::encode(&config)
}

fn tree() -> Value {
    json!([SOURCE, format!("{SOURCE}/**")])
}

// DECISION: D182
fn example(kind: Kind, paths: &Paths) -> Value {
    let mut rule = example_rule(kind, &paths.skills, &["**".into()]);
    match kind {
        // DECISION: D116
        // DECISION: D237
        // DECISION: D242
        Kind::Structure(Structure::NonblankLines) => {
            let stored = STORED_MATERIALS.map(|name| format!("{}/**/{name}/**", paths.memory));
            let indexes = MEMORY_REGISTRIES.map(|name| format!("{}/{name}.md", paths.memory));
            let defaults = rule["exclude"].as_array().cloned().unwrap_or_default();
            let exclude: Vec<Value> = [paths.lint.clone()]
                .into_iter()
                .chain(stored)
                .chain(indexes)
                .map(Value::from)
                .chain(defaults)
                .collect();
            rule["exclude"] = json!(exclude);
            rule["extensions"] = json!(FILE_EXTENSIONS);
        }
        // DECISION: D242
        Kind::Structure(Structure::DirectoryEntries) => {
            let registries = MEMORY_REGISTRIES.into_iter().chain(CARD_DIRECTORIES);
            let exclude: Vec<String> = registries
                .map(|name| format!("{}/{name}", paths.memory))
                .collect();
            rule["exclude"] = json!(exclude);
        }
        Kind::Structure(Structure::DumpName) => rule["include"] = tree(),
        Kind::Structure(_)
        | Kind::ControlFlow(_)
        | Kind::Signature(_)
        | Kind::Ownership(_)
        | Kind::Reference(_) => {}
    }
    rule
}

// DECISION: D195
// DECISION: D227
// DECISION: D228
fn cataloged(kind: Kind) -> bool {
    match kind {
        Kind::Structure(
            Structure::DirectoryArchitecture
            | Structure::LineWidth
            | Structure::ForbiddenFile
            | Structure::ProgramLanguage,
        ) => false,
        Kind::Structure(
            Structure::NonblankLines
            | Structure::SameText
            | Structure::DirectoryEntries
            | Structure::DumpName
            | Structure::FunctionLines
            | Structure::EmbeddedText
            | Structure::TestPlacement
            | Structure::TestInCodeFile
            | Structure::FileCycle
            | Structure::EntryUse
            | Structure::EntryBypass,
        )
        | Kind::ControlFlow(_)
        | Kind::Signature(_)
        | Kind::Ownership(_)
        | Kind::Reference(_) => true,
    }
}

// DECISION: D198
// DECISION: D231
fn program_language(paths: &Paths, language: &str) -> Value {
    let kind = Kind::Structure(Structure::ProgramLanguage);
    let mut rule = example_rule(kind, &paths.skills, &["**".into()]);
    rule["allowed_languages"] = json!([language]);
    let adapters = [
        paths.service_path("hooks/**"),
        paths.service_path("bin/**"),
        paths.service_path("mods/**"),
    ];
    rule["exclude"] = json!(adapters);
    rule
}

fn markdown(paths: &Paths) -> Vec<Value> {
    let condense = format!("{skills}/condense-markdown/SKILL.md", skills = paths.skills);
    let memory_exclude = format!("{memory}/**", memory = paths.memory);
    let sources = &paths.sources;
    let mut rules = vec![
        json!({"id": "markdown-size", "kind": "nonblank-lines", "target": "file",
            "include": ["**/README.md", "**/AGENTS.md"], "exclude": [memory_exclude],
            "error": 70, "warning_skill": condense, "error_skill": condense}),
        json!({"id": "markdown-width", "kind": "line-width", "target": "file",
            "include": ["**/README.md", "**/AGENTS.md"], "exclude": [memory_exclude],
            "error": 120, "warning_skill": condense, "error_skill": condense}),
        json!({"id": "markdown-placement", "kind": "forbidden-file", "target": "file",
            "include": sources, "extensions": [".md"],
            "exclude": ["**/README.md", "**/AGENTS.md", "**/SKILL.md"],
            "level": "error", "warning_skill": condense, "error_skill": condense}),
    ];
    rules.extend(bounded(paths));
    rules
}

// DECISION: D192
fn bounded(paths: &Paths) -> Vec<Value> {
    let documents = [
        ("state", "State", 100, "edit-state"),
        ("north-star", NORTH_STAR, 30, "propose-protected-change"),
        ("glossary", GLOSSARY, 100, "edit-glossary"),
    ];
    let mut rules = Vec::new();
    for (id, name, lines, skill) in documents {
        let file = format!("{memory}/{name}.md", memory = paths.memory);
        let skill = format!("{skills}/{skill}/SKILL.md", skills = paths.skills);
        rules.push(json!({"id": format!("{id}-size"), "kind": "nonblank-lines",
            "target": "file", "include": [file], "error": lines,
            "warning_skill": skill, "error_skill": skill}));
        rules.push(json!({"id": format!("{id}-width"), "kind": "line-width",
            "target": "file", "include": [file], "error": 120,
            "warning_skill": skill, "error_skill": skill}));
    }
    rules
}

fn architecture(skills: &str, rust: &CargoLayout) -> Value {
    let kind = Kind::Structure(Structure::DirectoryArchitecture);
    let mut rule = example_rule(kind, skills, &[]);
    rule["include"] = tree();
    rule["extensions"] = json!([".rs", ".py", ".pyi"]);
    rule["architecture"]["rust_roots"] = json!(rust.roots);
    let crates = !rust.crates.is_empty();
    if crates {
        rule["architecture"]["rust_crates"] = json!(rust.crates);
    }
    // DECISION: D136
    let externals = !rust.externals.is_empty();
    if externals {
        let seed = RUST_SEED.map(str::to_owned);
        let names: BTreeSet<_> = seed.into_iter().chain(rust.externals.clone()).collect();
        rule["architecture"]["external"] = json!({"rust": names});
    }
    rule
}
