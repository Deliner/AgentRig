use super::kinds::RULE_KINDS;
use super::language_support::{extensions, syntax};
use crate::structural_lint::languages::{self, program_languages};
use crate::structural_lint::rule_identities::{
    ControlFlow, Kind, Ownership, Reference, Settings, Structure, default_pairs,
};
use serde_json::{Value, json};

pub fn catalog() -> Value {
    Value::Array(RULE_KINDS.iter().map(|kind| describe(*kind)).collect())
}
pub fn describe(kind: Kind) -> Value {
    let descriptor = kind.descriptor();
    let mut value = json!({"kind": kind, "target": descriptor.target,
        "metric": descriptor.metric, "skill": descriptor.skill,
        "parameters": descriptor.parameters.describe(), "defaults": example_rule(kind, ".agentrig/skills", &["src/**".into()]),
        "languages": "any UTF-8 text", "extensions": "configurable"});
    // DECISION: D222
    value["exception"] = json!(if descriptor.accepts_exception {
        "the comment DECISION: DNNN RULE, naming this rule's id, on the line directly above a finding lifts it"
    } else {
        "none"
    });
    let directory = descriptor.target == "directory";
    if directory {
        value["languages"] = json!("any");
        value["extensions"] = json!("not applicable");
    }
    let language_rule = syntax(kind);
    if language_rule {
        let handlers: std::collections::BTreeMap<_, _> = languages::HANDLERS
            .iter()
            .filter(|handler| handler.rules.contains(&kind))
            .map(|handler| (handler.name, handler.extensions))
            .collect();
        value["languages"] = json!(handlers.keys().collect::<Vec<_>>());
        value["handlers"] = json!(handlers);
        value["extensions"] = json!(extensions(kind));
    }
    describe_settings(kind, &mut value);
    value
}
// DECISION: D156
fn describe_settings(kind: Kind, value: &mut Value) {
    match kind {
        Kind::Structure(Structure::DirectoryArchitecture) => {
            value["architecture"] = Settings::describe();
        }
        Kind::Ownership(Ownership::PairedCalls) => {
            value["pairs"] = json!(
                "required nonempty list of open and close method names; a call of open, then an early exit, then a call of close on the token-equal receiver in one block is a finding"
            );
        }
        Kind::ControlFlow(ControlFlow::BooleanExpression) => {
            value["junctions"] = json!({"values": ["mixed", "single"], "default": "mixed", "single": "every expression joining && with || or and with or, directly or inside parentheses, is also an error finding"});
        }
        // DECISION: D198
        Kind::Structure(Structure::ProgramLanguage) => {
            value["allowed_languages"] = json!({"required": "nonempty list of the program languages the project allows", "known": program_languages()});
        }
        Kind::Structure(Structure::ProgramRoot) => value["languages"] = json!(["rust"]),
        // DECISION: D225
        // DECISION: D227
        Kind::Structure(Structure::FileCycle | Structure::EntryUse | Structure::EntryBypass) => {
            let architecture = describe(Kind::Structure(Structure::DirectoryArchitecture));
            value["languages"] = architecture["languages"].clone();
        }
        Kind::Structure(_)
        | Kind::ControlFlow(_)
        | Kind::Signature(_)
        | Kind::Ownership(_)
        | Kind::Reference(_) => {}
    }
}
pub fn example_rule(kind: Kind, skills: &str, sources: &[String]) -> Value {
    let descriptor = kind.descriptor();
    let skill = format!("{skills}/{}/SKILL.md", descriptor.skill);
    let mut value = json!({"id": descriptor.default_id, "kind": kind,
        "target": descriptor.target, "include": sources,
        "warning_skill": skill, "error_skill": skill});
    descriptor.parameters.apply(&mut value);
    let excludes = !descriptor.exclude.is_empty();
    if excludes {
        value["exclude"] = json!(descriptor.exclude);
    }
    let language_rule = syntax(kind);
    if language_rule {
        value["extensions"] = json!(extensions(kind));
    }
    example_settings(kind, &mut value);
    value
}
fn example_settings(kind: Kind, value: &mut Value) {
    match kind {
        Kind::Structure(Structure::DirectoryArchitecture) => {
            value["architecture"] = json!({"python_root": ".", "rust_roots": ["src/lib.rs"]});
        }
        // DECISION: D156
        Kind::Ownership(Ownership::PairedCalls) => value["pairs"] = default_pairs(),
        // DECISION: D156
        Kind::ControlFlow(ControlFlow::BooleanExpression) => value["junctions"] = json!("single"),
        // DECISION: D198
        Kind::Structure(Structure::ProgramLanguage) => value["allowed_languages"] = json!(["rust"]),
        // DECISION: D182
        Kind::Reference(Reference::CargoRustflags) => {
            value["include"] = json!(["**/.cargo/config.toml"]);
        }
        Kind::Structure(Structure::ProgramRoot) => value["include"] = json!(["**/Cargo.toml"]),
        // DECISION: D195
        Kind::Structure(Structure::SameText) => {
            value["include"] = json!(["AGENTS.md", "CLAUDE.md"])
        }
        Kind::Structure(_)
        | Kind::ControlFlow(_)
        | Kind::Signature(_)
        | Kind::Ownership(_)
        | Kind::Reference(_) => {}
    }
}
