use super::evaluation::evaluate;
use crate::structural_lint::rule_set::lint_config::Config;
use crate::tests::write;

mod entry_code;
mod lifting;
mod program_roots;

fn findings(files: &[(&str, &str)], rule: &str) -> Vec<(String, Option<usize>, Option<usize>)> {
    let root = tempfile::tempdir().unwrap();
    for (path, content) in files {
        write(root.path(), path, content);
    }
    let source = format!(
        "version: 1\nconfig_skill: s\nrules:\n- {{{rule}, warning_skill: s, error_skill: s}}\n"
    );
    let config: Config = crate::settings_model::strict_yaml::decode(&source).unwrap();
    evaluate(root.path(), &config)
        .unwrap()
        .into_iter()
        .map(|item| (item.path, item.line, item.actual))
        .collect()
}

#[test]
fn line_width_reports_each_line_over_the_limit_in_characters() {
    let wide = "x".repeat(121);
    let accented = "é".repeat(120);
    let widest = "y".repeat(130);
    let readme = format!("short\n{wide}\n{accented}\n{widest}\n");
    let rule = "id: width, kind: line-width, target: file, include: ['**/README.md'], error: 120";
    let found = findings(&[("docs/README.md", &readme), ("notes.md", &wide)], rule);
    assert_eq!(
        found,
        [
            ("docs/README.md".into(), Some(2), Some(121)),
            ("docs/README.md".into(), Some(4), Some(130)),
        ]
    );
}

#[test]
fn dump_name_reports_only_generic_dumping_ground_directories() {
    let files = [
        ("Project/feature/utils/mod.rs", "fn main() {}"),
        ("Project/feature/shared/mod.rs", "fn main() {}"),
        ("Project/feature/parser/mod.rs", "fn main() {}"),
        ("Project/helpers/mod.rs", "fn main() {}"),
    ];
    let rule =
        "id: dump, kind: dump-name, target: directory, include: ['Project/**'], level: error";
    let mut found = findings(&files, rule);
    found.sort();
    assert_eq!(
        found,
        [
            ("Project/feature/shared".into(), None, Some(1)),
            ("Project/feature/utils".into(), None, Some(1)),
            ("Project/helpers".into(), None, Some(1)),
        ]
    );
}

#[test]
fn paired_calls_checks_only_the_pairs_its_rule_configures() {
    let source = "fn save(db: &mut Db, file: &mut File) -> Result<()> {
    db.begin();
    write()?;
    db.commit();
    file.open();
    write()?;
    file.close();
    Ok(())
}
";
    let rule = "id: pairs, kind: paired-calls, target: file, include: ['**'], extensions: [.rs], \
        level: error, pairs: [{open: open, close: close}]";
    let found = findings(&[("src/save.rs", source)], rule);
    assert_eq!(found, [("src/save.rs".into(), Some(5), Some(1))]);
}

// DECISION: D229
#[test]
fn parameter_count_leaves_methods_of_traits_from_the_declared_external_crates() {
    let source = "impl rustls::Verifier for Strict {
    fn verify(&self, a: u8, b: u8, c: u8, d: u8, e: u8) {}
}
impl tokio::Verifier for Strict {
    fn verify(&self, a: u8, b: u8, c: u8, d: u8, e: u8) {}
}
";
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "src/verify.rs", source);
    let config: Config = crate::settings_model::strict_yaml::decode(
        "version: 1\nconfig_skill: s\nrules:\n\
         - {id: architecture, kind: directory-architecture, target: directory, include: [none], \
         level: error, architecture: {external: {rust: [std, rustls]}}, warning_skill: s, \
         error_skill: s}\n\
         - {id: parameters, kind: parameter-count, target: file, include: ['**'], \
         extensions: [.rs], error: 4, warning_skill: s, error_skill: s}\n",
    )
    .unwrap();
    let found: Vec<_> = evaluate(root.path(), &config)
        .unwrap()
        .into_iter()
        .map(|item| (item.rule, item.line))
        .collect();
    assert_eq!(found, [("parameters".to_string(), Some(5))]);
}

// DECISION: D229
#[test]
fn the_order_of_two_architecture_rules_does_not_change_which_crates_are_foreign() {
    let source = "impl rustls::Verifier for Strict {
    fn verify(&self, a: u8, b: u8, c: u8, d: u8, e: u8) {}
}
impl tokio::Verifier for Strict {
    fn verify(&self, a: u8, b: u8, c: u8, d: u8, e: u8) {}
}
impl local::Verifier for Strict {
    fn verify(&self, a: u8, b: u8, c: u8, d: u8, e: u8) {}
}
";
    let root = tempfile::tempdir().unwrap();
    write(root.path(), "src/verify.rs", source);
    let declaring = |name: &str| {
        format!(
            "- {{id: {name}, kind: directory-architecture, target: directory, include: [none], \
             level: error, architecture: {{external: {{rust: [{name}]}}}}, warning_skill: s, \
             error_skill: s}}\n"
        )
    };
    for [first, second] in [["rustls", "tokio"], ["tokio", "rustls"]] {
        let rules = declaring(first) + &declaring(second);
        let source = format!(
            "version: 1\nconfig_skill: s\nrules:\n{rules}\
             - {{id: parameters, kind: parameter-count, target: file, include: ['**'], \
             extensions: [.rs], error: 4, warning_skill: s, error_skill: s}}\n"
        );
        let config: Config = crate::settings_model::strict_yaml::decode(&source).unwrap();
        let lines: Vec<_> = evaluate(root.path(), &config)
            .unwrap()
            .into_iter()
            .map(|item| item.line)
            .collect();
        assert_eq!(lines, [Some(8)], "{first} first");
    }
}

// DECISION: D017
#[test]
fn a_rule_named_syntax_does_not_hide_a_file_that_cannot_be_parsed() {
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "src/broken.rs",
        "fn first() {}\nfn broken( {\n",
    );
    let config: Config = crate::settings_model::strict_yaml::decode(
        "version: 1\nconfig_skill: s\nrules:\n\
         - {id: syntax, kind: nonblank-lines, target: file, include: ['**'], extensions: [.rs], \
         warning: 1, warning_skill: s, error_skill: s}\n\
         - {id: parameters, kind: parameter-count, target: file, include: ['**'], \
         extensions: [.rs], error: 4, warning_skill: s, error_skill: s}\n",
    )
    .unwrap();
    let unparsed = evaluate(root.path(), &config)
        .unwrap()
        .into_iter()
        .filter(|item| item.message.contains("malformed syntax"))
        .count();
    assert_eq!(unparsed, 1);
}

// DECISION: D229
#[test]
fn parameter_count_leaves_typing_overrides_whose_base_chain_reaches_a_declared_external_module() {
    let source = "from typing import override
from app.base import Channel
from app.missing import Guessed

class Recorder(Channel):
    @override
    def makeRecord(self, a, b, c, d, e):
        pass

class Unresolved(Guessed):
    @override
    def makeRecord(self, a, b, c, d, e):
        pass
";
    let root = tempfile::tempdir().unwrap();
    write(
        root.path(),
        "src/app/base.py",
        "import logging\n\nclass Channel(logging.Logger):\n    pass\n",
    );
    write(root.path(), "src/app/recorder.py", source);
    let config: Config = crate::settings_model::strict_yaml::decode(
        "version: 1\nconfig_skill: s\nrules:\n\
         - {id: architecture, kind: directory-architecture, target: directory, include: [none], \
         level: error, architecture: {python_root: src, external: {python: [logging, typing]}}, \
         warning_skill: s, error_skill: s}\n\
         - {id: parameters, kind: parameter-count, target: file, include: ['**'], \
         extensions: [.py], error: 4, warning_skill: s, error_skill: s}\n",
    )
    .unwrap();
    let found: Vec<_> = evaluate(root.path(), &config)
        .unwrap()
        .into_iter()
        .map(|item| (item.rule, item.line))
        .collect();
    assert_eq!(found, [("parameters".to_string(), Some(12))]);
}

// DECISION: D198
#[test]
fn program_language_reports_programs_outside_the_allowed_languages() {
    let files = [
        ("tool/x.js", "console.log(1)"),
        ("tool/build", "#!/usr/bin/env -S python3 -u\nprint(1)"),
        ("tool/run", "#!/bin/bash\necho ok"),
        ("tool/main.rs", "fn main() {}"),
        ("tool/data.json", "{}"),
        ("tool/notes", "plain text"),
        ("vendor/lib.c", "int x;"),
    ];
    let rule = "id: languages, kind: program-language, target: file, include: ['**'], \
        exclude: ['vendor/**'], allowed_languages: [rust, shell], level: error";
    let mut found = findings(&files, rule);
    found.sort();
    assert_eq!(
        found,
        [
            ("tool/build".into(), None, Some(1)),
            ("tool/x.js".into(), None, Some(1)),
        ]
    );
}

// DECISION: D195
#[test]
fn same_text_reports_each_selected_file_that_differs_from_the_first() {
    let rule = "id: same, kind: same-text, target: file, include: [AGENTS.md, CLAUDE.md], \
        level: error";
    let nested = ("docs/CLAUDE.md", "other\n");
    let same = [("AGENTS.md", "rules\n"), ("CLAUDE.md", "rules\n"), nested];
    assert_eq!(findings(&same, rule), []);
    let differing = [
        ("AGENTS.md", "rules\n"),
        ("CLAUDE.md", "rules\nmore\n"),
        nested,
    ];
    assert_eq!(
        findings(&differing, rule),
        [("CLAUDE.md".into(), None, Some(1))]
    );
}

#[test]
fn forbidden_file_reports_every_selected_file() {
    let files = [
        ("Project/README.md", ""),
        ("Project/notes.md", "text"),
        ("Project/feature/guide.md", ""),
        ("Project/feature/skills/check/SKILL.md", "skill"),
        ("Project/feature/code.rs", "fn main() {}"),
        ("outside.md", "text"),
    ];
    let rule = "id: placement, kind: forbidden-file, target: file, include: ['Project/**'], \
        extensions: [.md], exclude: ['**/README.md', '**/SKILL.md'], level: error";
    let mut found = findings(&files, rule);
    found.sort();
    assert_eq!(
        found,
        [
            ("Project/feature/guide.md".into(), None, Some(1)),
            ("Project/notes.md".into(), None, Some(1)),
        ]
    );
}
