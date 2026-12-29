use super::references::Reference;
use super::{References, Target, extract};
use std::path::Path;

fn parse(path: &str, text: &str) -> References {
    extract(Path::new(path), text).unwrap()
}

fn targets(result: &References) -> Vec<Target> {
    assert!(result.issues.is_empty(), "{:?}", result.issues);
    result
        .items
        .iter()
        .map(|item| item.target.clone())
        .collect()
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
    let source = "# import fake\nx = 'from fake import value'";
    assert!(targets(&parse("a.py", source)).is_empty());
}

#[test]
fn malformed_syntax_never_returns_successful_empty_analysis() {
    let result = parse("a.py", "from . import (");
    assert!(result.items.is_empty());
    assert_eq!(result.issues.len(), 1);
    assert!(result.issues[0].message.contains("malformed"));
    assert!(extract(Path::new("app.go"), "package app").is_err());
}

#[test]
fn unsupported_dependency_forms_are_located_and_reported() {
    let result = parse("a.py", "importlib.import_module('.x', package)");
    assert!(!result.issues.is_empty());
    assert!(result.issues.iter().all(|issue| issue.line == Some(1)));
}
