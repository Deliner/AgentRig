use super::references::{Source, Target};
use grammar_names::{Syntax, field, node};
use tree_sitter::Node;

pub(super) fn inspect(source: &mut Source<'_>, node: Node<'_>) -> bool {
    match node.node_name() {
        node!(python "import_statement") => {
            loader_aliases(source, node, "");
            for name in names(source, node) {
                source.record(node, Target::PythonModule(name));
            }
            return false;
        }
        node!(python "import_from_statement") => {
            let module = node
                .field(field!(python "module_name"))
                .map(|n| source.text(n))
                .unwrap_or("")
                .to_owned();
            let names = names(source, node);
            loader_aliases(source, node, &module);
            source.record(node, Target::PythonFrom { module, names });
            return false;
        }
        node!(python "call") => dynamic(source, node),
        node!(python "identifier") | node!(python "attribute") => {
            let loader = matches!(
                source.text(node),
                "__import__" | "import_module" | "importlib.import_module"
            );
            if loader {
                source.loader_reference(node);
                return false;
            }
        }
        _ => {}
    }
    true
}

fn loader_aliases(source: &mut Source<'_>, node: Node<'_>, module: &str) {
    let loader_module =
        module == "importlib" || module.starts_with("importlib.") || module == "builtins";
    for name in node.fields(field!(python "name")).into_iter() {
        let Some(original) = name.field(field!(python "name")) else {
            continue;
        };
        let imported = source.text(original);
        let importlib = imported == "importlib" || imported.starts_with("importlib.");
        let loader_function = loader_module && matches!(imported, "import_module" | "__import__");
        let loader = importlib || imported == "builtins" || loader_function;
        if loader {
            source.unsupported(name, "aliased Python module loader needs binding analysis");
        }
    }
}

fn names(source: &Source<'_>, node: Node<'_>) -> Vec<String> {
    let mut names: Vec<_> = node
        .fields(field!(python "name"))
        .into_iter()
        .map(|name| {
            let original = name.field(field!(python "name")).unwrap_or(name);
            source.text(original).to_owned()
        })
        .collect();
    let wildcard = node
        .named_children(&mut node.walk())
        .any(|n| n.node_name() == node!(python "wildcard_import"));
    if wildcard {
        names.push("*".into());
    }
    names
}

fn dynamic(source: &mut Source<'_>, node: Node<'_>) {
    let Some(function) = node.field(field!(python "function")) else {
        return;
    };
    let loader = matches!(
        source.text(function),
        "__import__" | "importlib.import_module" | "import_module"
    );
    if loader {
        let argument = node
            .field(field!(python "arguments"))
            .and_then(|args| args.named_child(0));
        match argument {
            Some(value) => {
                if let Some(module) = source.literal(value) {
                    let relative = module.starts_with('.');
                    if relative {
                        source.unsupported(
                            node,
                            "relative import_module needs runtime package resolution",
                        );
                    } else {
                        source.record(node, Target::PythonModule(module));
                    }
                }
            }
            None => source.unsupported(node, "module loading call has no static argument"),
        }
    }
}
