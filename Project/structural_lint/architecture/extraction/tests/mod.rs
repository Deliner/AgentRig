use super::{Access, Brought, Opening, PathEnd, Reference, References, Target, WrittenIn, extract};
use std::{collections::BTreeSet, path::Path};

fn parse(path: &str, text: &str) -> References {
    extract(Path::new(path), text, &BTreeSet::new()).unwrap()
}

fn targets(result: &References) -> Vec<Target> {
    assert!(result.issues.is_empty(), "{:?}", result.issues);
    result
        .items
        .iter()
        .map(|item| item.target.clone())
        .collect()
}

fn rule_path(path: &str) -> Target {
    Target::RustPath {
        path: path.into(),
        end: PathEnd::Name,
        scope: Vec::new(),
        brought: Vec::new(),
        written_in: WrittenIn::MacroRule,
    }
}

fn rust_path(path: &str) -> Target {
    ending(path, PathEnd::Name)
}

fn rust_module(path: &str) -> Target {
    ending(path, PathEnd::Module)
}

fn ending(path: &str, end: PathEnd) -> Target {
    Target::RustPath {
        path: path.into(),
        end,
        scope: Vec::new(),
        brought: Vec::new(),
        written_in: WrittenIn::Module,
    }
}

fn use_line(path: &str, end: PathEnd) -> Target {
    Target::RustPath {
        path: path.into(),
        end,
        scope: Vec::new(),
        brought: Vec::new(),
        written_in: WrittenIn::UseLine,
    }
}

#[test]
fn rust_use_groups_aliases_wildcards_and_qualified_calls() {
    let source = "use crate::domain::{self, api::Item as Renamed, private::*};\nfn f() { crate::storage::save(); }";
    let result = parse("src/lib.rs", source);
    assert_eq!(
        targets(&result),
        [
            use_line("crate::domain", PathEnd::Module),
            use_line("crate::domain::api::Item", PathEnd::Unwritten),
            use_line("crate::domain::private", PathEnd::Module),
            rust_path("crate::storage::save"),
        ]
    );
    assert_eq!(result.items.last().unwrap().line, 2);
}

#[test]
fn rust_inline_scopes_and_module_declarations_retain_resolution_context() {
    let source = "mod app { pub mod nested; use super::domain::Api; }";
    assert_eq!(
        targets(&parse("src/lib.rs", source)),
        [
            Target::RustModule {
                path: vec!["app".into()],
                inline: true,
                access: Access::Private,
                conditions: Vec::new(),
                file: None,
            },
            Target::RustModule {
                path: vec!["app".into(), "nested".into()],
                inline: false,
                access: Access::Public,
                conditions: Vec::new(),
                file: None,
            },
            Target::RustPath {
                path: "super::domain::Api".into(),
                end: PathEnd::Unwritten,
                scope: vec!["app".into()],
                brought: Vec::new(),
                written_in: WrittenIn::UseLine,
            },
        ]
    );
}

#[test]
fn rust_comments_raw_identifiers_and_generic_arguments_preserve_paths() {
    let source = "use crate /* note */ :: r#type::{ /* item */ * };\nfn f() { Vec::<crate::model::Item>::new(); }";
    let result = parse("src/lib.rs", source);
    let found = targets(&result);
    let line = use_line("crate::type", PathEnd::Module);
    assert!(found.contains(&line), "{found:?}");
    assert!(
        found.contains(&rust_module("crate::model::Item")),
        "{found:?}"
    );
    assert!(
        found
            .iter()
            .all(|target| !format!("{target:?}").contains("note"))
    );
}

#[test]
fn python_imports_keep_original_names_relative_depth_and_members() {
    let source = "import domain.api as api, storage\nfrom ..domain import api as service, data\nfrom . import helper\nfrom domain.api import *\n";
    assert_eq!(
        targets(&parse("src/app/main.py", source)),
        [
            Target::PythonModule("domain.api".into()),
            Target::PythonModule("storage".into()),
            Target::PythonFrom {
                module: "..domain".into(),
                names: vec!["api".into(), "data".into()]
            },
            Target::PythonFrom {
                module: ".".into(),
                names: vec!["helper".into()]
            },
            Target::PythonFrom {
                module: "domain.api".into(),
                names: vec!["*".into()]
            },
        ]
    );
}

#[test]
fn python_static_loading_is_extracted_and_dynamic_loading_is_incomplete() {
    let result = parse(
        "app.py",
        "__import__('domain.api')\nimportlib.import_module(name)\n",
    );
    assert_eq!(
        result.items,
        [Reference {
            line: 1,
            target: Target::PythonModule("domain.api".into()),
            test: false,
        }]
    );
    assert_eq!(result.issues.len(), 1);
    assert_eq!(result.issues[0].line, Some(2));
}

#[test]
fn python_static_string_forms_preserve_module_values() {
    let source = "__import__(r'domain.api')\n__import__('''storage.api''')\n__import__(f'{name}')";
    let result = parse("app.py", source);
    assert_eq!(
        result
            .items
            .iter()
            .map(|item| item.target.clone())
            .collect::<Vec<_>>(),
        [
            Target::PythonModule("domain.api".into()),
            Target::PythonModule("storage.api".into()),
        ]
    );
    assert_eq!(result.issues.len(), 1);
    assert_eq!(result.issues[0].line, Some(3));
}

#[test]
fn strings_and_comments_are_not_dependencies() {
    for (path, source) in [
        (
            "a.rs",
            "// use crate::fake;\nconst S: &str = \"crate::fake::run()\";",
        ),
        ("a.py", "# import fake\nx = 'from fake import value'"),
    ] {
        assert!(targets(&parse(path, source)).is_empty(), "{path}");
    }
}

#[test]
fn malformed_syntax_never_returns_successful_empty_analysis() {
    for (path, source) in [("a.rs", "use crate::{;"), ("a.py", "from . import (")] {
        let result = parse(path, source);
        assert!(result.items.is_empty(), "{path}");
        assert_eq!(result.issues.len(), 1, "{path}");
        assert!(result.issues[0].message.contains("malformed"));
    }
    assert!(extract(Path::new("app.go"), "package app", &BTreeSet::new()).is_err());
}

#[test]
fn a_path_in_a_block_names_what_the_use_line_of_the_block_brings() {
    let result = parse("src/lib.rs", "fn f() { use crate::c as d; d::run(); }");
    let found = targets(&result);
    let called = found.iter().find_map(|target| match target {
        Target::RustPath { path, brought, .. } if path == "d::run" => Some(brought.as_slice()),
        _ => None,
    });
    let taken = Brought {
        named: "crate::c".into(),
        rest: "run".into(),
        opening: Opening::Named,
        conditions: Vec::new(),
        level: 0,
    };
    assert_eq!(called, Some([taken].as_slice()), "{found:?}");
}

// DECISION: D136
#[test]
fn rust_expansion_forms_become_includes_macro_paths_and_generated_scopes() {
    let source = "include!(\"part.rs\");\nmod out { include!(concat!(env!(\"OUT_DIR\"), \"/gen.rs\")); }\nmacro_rules! make { () => { $crate::b::value(); Self::new() } }\nmake!();\n#[unsafe(no_mangle)] fn f() {}\n#[custom::attr] fn g() {}";
    let result = parse("src/lib.rs", source);
    let found = targets(&result);
    let include = Target::RustInclude {
        file: "part.rs".into(),
        scope: Vec::new(),
        conditions: Vec::new(),
    };
    assert_eq!(found.first(), Some(&include), "{found:?}");
    let in_rule = rule_path("crate::b::value");
    assert!(found.contains(&in_rule), "{found:?}");
    assert!(
        found
            .iter()
            .all(|target| !format!("{target:?}").contains("Self"))
    );
    let attributes: Vec<_> = found
        .iter()
        .filter_map(|target| {
            let Target::RustMacro(call) = target else {
                return None;
            };
            let attribute = call.path.contains("attr") || call.path.contains("mangle");
            attribute.then_some(call.path.as_str())
        })
        .collect();
    assert_eq!(attributes, ["custom::attr"]);
    let macros: Vec<_> = result
        .rust_macros
        .iter()
        .map(|item| item.name.as_str())
        .collect();
    assert_eq!(macros, ["make"]);
    let generated = result.rust_generated.into_iter();
    let generated = Vec::from_iter(generated.map(|generated| generated.scope));
    assert_eq!(generated, [vec!["out".to_owned()], Vec::new()]);
}

#[test]
fn unsupported_dependency_forms_are_located_and_reported() {
    for (path, source) in [
        ("a.py", "importlib.import_module('.x', package)"),
        ("a.rs", "include!(concat!(\"module\", \".rs\"));"),
        ("a.rs", "mod inline { #[path = \"other.rs\"] mod a; }"),
        ("a.rs", "macro_rules! make { () => { use crate::hidden; } }"),
    ] {
        let result = parse(path, source);
        assert!(!result.issues.is_empty(), "{path}: {source}");
        assert!(result.issues.iter().all(|issue| issue.line == Some(1)));
    }
}
