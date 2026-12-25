use super::consumer::{check, consumer};
use crate::structural_lint::rule_evaluation::{Location, Mode, analyze};
use crate::structural_lint::rule_identities::{Kind, Structure};
use crate::structural_lint::rule_set::capabilities;
use crate::tests::{Run, hermetic, repository, run, worker, write};
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
};

const MANIFESTS: [&str; 3] = [
    include_str!("../../Cargo.toml"),
    include_str!("../source_parsers/grammar_names/Cargo.toml"),
    include_str!("../source_parsers/grammar_names/macros/Cargo.toml"),
];
const DENIED: &str = "private_interfaces = \"deny\"\nprivate_bounds = \"deny\"\n";
const UNREAD: [&str; 14] = [
    ".git",
    ".git/**",
    ".cache",
    ".cache/**",
    "**/__pycache__",
    "**/__pycache__/**",
    "**/.venv",
    "**/.venv/**",
    "**/target",
    "**/target/**",
    ".agentrig/skills",
    ".agentrig/skills/**",
    "Project/structural_lint/source_parsers/tree-sitter-rust",
    "Project/structural_lint/source_parsers/tree-sitter-rust/**",
];
const UNCHECKED: [&str; 3] = ["tests", "tree-sitter-rust", "target"];
const TEST_CODE_EXCLUDED: [&str; 55] = [
    "unopened-pub",
    "panic-path",
    "debug-assertion",
    "wildcard-import",
    "tuple-as-record",
    "eager-fallback",
    "discarded-result",
    "disabled-raii",
    "global-state",
    "recursive-deletion",
    "super-super-reach",
    "unwind-justification",
    "guard-across-await",
    "blocking-in-async",
    "ord-eq-mismatch",
    "secret-debug",
    "unchecked-deserialize",
    "implicit-order",
    "unit-lock",
    "unlabeled-exit",
    "length-subtraction",
    "embedded-text",
    "test-placement",
    "test-in-code-file",
    "same-type-parameters",
    "same-type-positions",
    "primitive-alias",
    "ambiguous-option",
    "partial-impl",
    "constant-default",
    "open-checked-field",
    "wrapper-deref",
    "primitive-from",
    "paired-calls",
    "variant-equality",
    "range-chain",
    "positional-format",
    "crossed-field",
    "positional-flag",
    "exposed-guard",
    "test-substitution",
    "interpolated-shell",
    "hidden-exit",
    "stale-check",
    "unsynced-rename",
    "untyped-conversion",
    "epsilon-tolerance",
    "trait-path-call",
    "variant-list",
    "dotted-extension",
    "max-fallback",
    "parallel-index",
    "entry-code",
    "program-root",
    "tests-in-product",
];
const EXAMPLES: [&str; 5] = [
    "nonblank-lines",
    "directory-entries",
    "named-if-condition",
    "function-lines",
    "parameter-count",
];
const INVALID: [&[&str]; 4] = [
    &["lint-rule"],
    &["lint-rule", "unknown"],
    &["lint-rule", "function-lines", "--typo"],
    &["lint-rules", "extra"],
];

fn discover(args: &[&str]) -> Run {
    run(
        hermetic(worker()).args(args).current_dir(env::temp_dir()),
        "",
    )
}

fn described(args: &[&str]) -> String {
    let result = discover(args);
    assert_eq!(result.code, Some(0), "{args:?}: {}", result.output());
    result.stdout
}

fn rules() -> Vec<Value> {
    serde_json::from_value(capabilities::catalog()).unwrap()
}

fn copy_skill(root: &Path, skill: &Value) {
    let skill = skill.as_str().unwrap();
    write(
        root,
        skill,
        &fs::read_to_string(repository().join(skill)).unwrap(),
    );
}

fn example_validates(kind: &str) {
    let example = described(&["lint-rule", kind, "--example"]);
    let (_temp, root) = consumer(&example);
    let config: Value = serde_yaml_ng::from_str(&example).unwrap();
    let rule = &config["rules"][0];
    for skill in [
        &config["config_skill"],
        &rule["warning_skill"],
        &rule["error_skill"],
    ] {
        copy_skill(&root, skill);
    }
    write(&root, "src/unit/file.rs", "");
    assert_eq!(check(&root), (Some(0), Vec::new()), "{kind}");
}

fn description_names_its_skill(kind: &str) {
    let item: Value = serde_json::from_str(&described(&["lint-rule", kind, "--json"])).unwrap();
    assert_eq!(item["kind"], kind);
    let skill = item["skill"].as_str().unwrap();
    let path = repository()
        .join(".agentrig/skills")
        .join(skill)
        .join("SKILL.md");
    assert!(path.is_file(), "{kind}: {skill}");
    let policy = kind == "named-if-condition";
    let parameters = if policy { "policy" } else { "thresholds" };
    assert_eq!(item["parameters"]["type"], parameters, "{kind}");
    let human = described(&["lint-rule", kind]);
    assert!(human.contains(item["metric"].as_str().unwrap()), "{human}");
    assert!(human.contains("--example"), "{human}");
}

fn sources(directory: &Path) -> BTreeMap<PathBuf, String> {
    let mut found = BTreeMap::new();
    for item in fs::read_dir(directory).unwrap() {
        let path = item.unwrap().path();
        let unchecked = UNCHECKED.iter().any(|name| path.ends_with(name));
        if unchecked {
            continue;
        }
        let nested = path.is_dir();
        if nested {
            found.extend(sources(&path));
            continue;
        }
        let source = path.extension().is_some_and(|extension| extension == "rs");
        if source {
            let text = fs::read_to_string(&path).unwrap();
            found.insert(path, text);
        }
    }
    found
}

fn crate_wide(sources: &BTreeMap<PathBuf, String>) -> Vec<String> {
    let mut found = Vec::new();
    for (path, text) in sources {
        let lines = text.lines();
        let wide = lines.filter(|line| line.starts_with("pub(crate) "));
        let items = wide.filter(|line| !line.starts_with("pub(crate) mod "));
        found.extend(items.map(|line| format!("{} {line}", path.display())));
    }
    found
}

fn words(text: &str) -> BTreeSet<&str> {
    let part = |character: char| character.is_alphanumeric() || character == '_';
    text.split(|character| !part(character)).collect()
}

fn opened_functions(entry: &str) -> Vec<&str> {
    let lines = entry.split(';').map(str::trim);
    let opened = lines.filter_map(|line| line.strip_prefix("pub use "));
    let names = opened.flat_map(|line| {
        let group = line.split_once('{').map(|(_, group)| group);
        group.unwrap_or(line).split(',')
    });
    let names =
        names.filter_map(|name| name.trim_end_matches(['}', '\n']).rsplit([' ', ':']).next());
    names
        .filter(|name| name.starts_with(char::is_lowercase))
        .collect()
}

fn opened_without_need(sources: &BTreeMap<PathBuf, String>) -> Vec<String> {
    let written = sources.iter().map(|(path, text)| (path, words(text)));
    let written: Vec<_> = written.collect();
    let mut found = Vec::new();
    for (path, text) in sources.iter().filter(|(path, _)| path.ends_with("mod.rs")) {
        let directory = path.parent().unwrap();
        let users = written
            .iter()
            .filter(|(user, _)| !user.starts_with(directory));
        let users: Vec<_> = users.map(|(_, words)| words).collect();
        let opened = opened_functions(text).into_iter();
        let unneeded = opened.filter(|name| !users.iter().any(|words| words.contains(name)));
        found.extend(unneeded.map(|name| format!("{} {name}", path.display())));
    }
    found
}

// INVARIANT: I047
#[test]
fn the_rig_passes_its_own_lint_with_every_pub_opened() {
    let location = Location {
        root: repository(),
        config: &repository().join(".agentrig/lint.yaml"),
    };
    let config = location.load().unwrap();
    let kind = Kind::Structure(Structure::UnopenedPub);
    let mut rules = config.rules.iter().filter(|rule| rule.kind == kind);
    let rule = rules.next().unwrap();
    assert!(rules.next().is_none());
    assert!(rule.enabled && rule.overrides.is_empty());
    assert_eq!(config.exclude, UNREAD);
    assert_eq!(rule.include, ["**"]);
    assert_eq!(rule.exclude, ["**/tests/**"]);
    assert_eq!(rule.extensions, [".rs"]);
    assert!(rule.level.is_some_and(|level| level.blocking()));
    assert!(!kind.descriptor().accepts_exception);
    assert!(MANIFESTS.iter().all(|manifest| manifest.contains(DENIED)));
    let sources = sources(&repository().join("Project"));
    assert_eq!(crate_wide(&sources), Vec::<String>::new());
    assert_eq!(opened_without_need(&sources), Vec::<String>::new());
    let found = analyze(location, Mode::Lint { clippy: None }).unwrap();
    let sized = |rule: &str| ["file-size", "directory-size"].contains(&rule);
    let found: Vec<String> = found
        .iter()
        .filter(|item| item.level.blocking() || !sized(&item.rule))
        .map(|item| format!("{} {} {}", item.rule, item.path, item.message))
        .collect();
    assert_eq!(found, Vec::<String>::new());
}

#[test]
fn catalog_reports_handler_extensions() {
    let rules = rules();
    for kind in ["named-if-condition", "function-lines", "parameter-count"] {
        let rule = rules.iter().find(|item| item["kind"] == kind).unwrap();
        assert_eq!(rule["target"], "file", "{kind}");
        let handlers = json!({"rust": [".rs"], "python": [".py", ".pyi"]});
        assert_eq!(rule["handlers"], handlers, "{kind}");
        let extensions = rule["extensions"].as_array().unwrap().iter();
        let mut extensions: Vec<_> = extensions.map(|item| item.as_str().unwrap()).collect();
        extensions.sort();
        assert_eq!(extensions, [".py", ".pyi", ".rs"], "{kind}");
    }
}

#[test]
fn catalog_examples_validate() {
    for kind in EXAMPLES {
        example_validates(kind);
        description_names_its_skill(kind);
    }
}

#[test]
fn rule_examples_ship_excludes_only_where_decided() {
    let rules = rules();
    let excluding = rules.iter().map(|item| &item["defaults"]);
    let shipped: BTreeMap<_, _> = excluding
        .filter_map(|rule| Some((rule["id"].as_str()?, rule.get("exclude")?.clone())))
        .collect();
    let tests = json!(["**/tests/**"]);
    let mut expected = BTreeMap::from(TEST_CODE_EXCLUDED.map(|id| (id, tests.clone())));
    let locks = json!(["**/Cargo.lock", "**/package-lock.json", "**/uv.lock"]);
    expected.insert("file-size", locks);
    assert_eq!(shipped, expected);
}

#[test]
fn discovery_rejects_invalid_arguments() {
    for args in INVALID {
        let result = discover(args);
        assert_eq!(result.code, Some(2), "{args:?}: {}", result.output());
        assert!(!result.stderr.is_empty(), "{args:?}");
    }
}
