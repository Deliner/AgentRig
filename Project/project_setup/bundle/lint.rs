use super::project_files;
use super::template::{SOURCE, Scaffold};
use crate::project_memory::{CARD_DIRECTORIES, GLOSSARY, NORTH_STAR, STORED_MATERIALS};
use crate::settings_model::paths::IncludeEntries;
use crate::settings_model::project_model::Paths;
use crate::structural_lint::architecture::CargoLayout;
use crate::structural_lint::rule_identities::{Kind, RUST_SEED, Structure};
use crate::structural_lint::rule_set::capabilities::{RULE_KINDS, example_rule};
use crate::structural_lint::targeting::inventory::Inventory;
use anyhow::{Result, ensure};
use serde_json::{Value, json};
use std::{collections::BTreeSet, path::PathBuf};

// DECISION: D189
const FILE_EXTENSIONS: [&str; 15] = [
    ".py", ".sh", ".rs", ".go", ".c", ".h", ".cpp", ".cs", ".java", ".json", ".md", ".toml",
    ".txt", ".yaml", ".yml",
];
const MEMORY_REGISTRIES: [&str; 2] = ["Decisions", "Invariants"];
const MARKDOWN_LINES: usize = 70;
const MARKDOWN_WIDTH: usize = 120;

pub(super) fn template(
    scaffold: &Scaffold,
    language: &str,
    installed: Vec<PathBuf>,
) -> Result<String> {
    let paths = &scaffold.config.paths;
    let exclude = project_files::unread(&paths.skills);
    let inventory = project_files::installed(&scaffold.existing, installed, &exclude)?;
    let mut rules: Vec<Value> = RULE_KINDS
        .iter()
        .filter(|kind| cataloged(**kind))
        .map(|kind| example(*kind, paths))
        .collect();
    rules.push(architecture(&paths.skills, &scaffold.rust));
    rules.push(program_language(paths, language));
    rules.extend(markdown(paths));
    for rule in &mut rules {
        mark_empty(rule, &inventory)?;
    }
    let config = json!({
        "version": 1,
        "config_skill": format!("{}/repair/SKILL.md", paths.skills),
        "exclude": exclude,
        "rules": rules,
    });
    crate::settings_model::strict_yaml::encode(&config)
}

fn mark_empty(rule: &mut Value, inventory: &Inventory) -> Result<()> {
    let include: Vec<String> = serde_json::from_value(rule["include"].clone())?;
    let entries = IncludeEntries {
        include: &include,
        empty: &[],
    };
    let file_rule = rule["target"] == "file";
    let idle = if file_rule {
        entries.selecting_nothing(&inventory.files)?
    } else {
        let directories: Vec<&PathBuf> = inventory.directories.keys().collect();
        entries.selecting_nothing(&directories)?
    };
    let waiting = !idle.is_empty();
    if waiting {
        rule["empty"] = json!(idle);
    }
    Ok(())
}

fn tree() -> Value {
    json!([SOURCE, format!("{SOURCE}/**")])
}

// DECISION: D182
fn example(kind: Kind, paths: &Paths) -> Value {
    let mut rule = example_rule(kind, &paths.skills, &["**".into()]);
    match kind {
        // DECISION: D282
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
        // DECISION: D282
        // DECISION: D298
        Kind::Structure(Structure::DirectoryEntries) => {
            let registries = MEMORY_REGISTRIES.into_iter().chain(CARD_DIRECTORIES);
            let exclude: Vec<String> = registries
                .map(|name| format!("{}/{name}", paths.memory))
                .chain([paths.project_skills()])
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
            | Structure::EntryBypass
            | Structure::EntryCode
            | Structure::ProgramRoot
            | Structure::TestsInProduct
            | Structure::UnopenedPub,
        )
        | Kind::ControlFlow(_)
        | Kind::Signature(_)
        | Kind::Ownership(_)
        | Kind::Reference(_) => true,
    }
}

// DECISION: D198
// DECISION: D292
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

pub(super) fn ensure_instructions_fit(text: &str) -> Result<()> {
    let lines = text.lines().filter(|line| !line.trim().is_empty()).count();
    let widths = text.lines().map(|line| line.chars().count());
    let width = widths.max().unwrap_or_default();
    let fitting = lines <= MARKDOWN_LINES && width <= MARKDOWN_WIDTH;
    ensure!(
        fitting,
        "init --service or --skills is too long: with it AGENTS.md has {lines} nonblank lines, the widest of {width} characters, and lint allows {MARKDOWN_LINES} lines of at most {MARKDOWN_WIDTH}; no files were written"
    );
    Ok(())
}

fn markdown(paths: &Paths) -> Vec<Value> {
    let condense = format!("{skills}/condense-markdown/SKILL.md", skills = paths.skills);
    let memory_exclude = format!("{memory}/**", memory = paths.memory);
    let sources = &paths.sources;
    let mut rules = vec![
        json!({"id": "markdown-size", "kind": "nonblank-lines", "target": "file",
            "include": ["**/README.md", "**/AGENTS.md"], "exclude": [memory_exclude],
            "error": MARKDOWN_LINES, "warning_skill": condense, "error_skill": condense}),
        json!({"id": "markdown-width", "kind": "line-width", "target": "file",
            "include": ["**/README.md", "**/AGENTS.md"], "exclude": [memory_exclude],
            "error": MARKDOWN_WIDTH, "warning_skill": condense, "error_skill": condense}),
        json!({"id": "markdown-placement", "kind": "forbidden-file", "target": "file",
            "include": sources, "extensions": [".md"],
            "exclude": ["**/README.md", "**/AGENTS.md", "**/SKILL.md"],
            "level": "error", "warning_skill": condense, "error_skill": condense}),
    ];
    rules.extend(bounded(paths));
    rules
}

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
