use super::{edge, messages, write};
use crate::structural_lint::architecture::contract_rules::{
    Contracts, Dependency, Loaded, Relation,
};
use std::{collections::BTreeSet, path::PathBuf};

// DECISION: D079
// DECISION: D260
#[test]
fn coupling_limit_ignores_same_directory_and_module_declaration_edges() {
    let temp = tempfile::tempdir().unwrap();
    write(temp.path(), "Project/hub", "purpose: Shared helpers");
    let directories = BTreeSet::from([PathBuf::from("Project/hub")]);
    let Loaded {
        contracts: loaded,
        issues,
    } = Contracts::load(temp.path(), &directories);
    assert!(issues.is_empty(), "{:?}", messages(&issues));
    let hub = |path: &str| format!("Project/hub/{path}");
    let into_hub = |users: usize| -> Vec<Dependency> {
        let mut edges = Vec::from_fn(users, |n| {
            edge(&format!("Project/d{n}/f.rs"), &hub("mod.rs"))
        });
        edges.push(edge(&hub("one.rs"), &hub("two.rs")));
        edges.push(edge(&hub("one.rs"), "Project/base/f.rs"));
        edges.push(Dependency {
            relation: Relation::Declaration,
            ..edge("Project/declaring/f.rs", &hub("mod.rs"))
        });
        edges
    };
    let found = loaded.check_coupling(&into_hub(7));
    assert_eq!(found.len(), 1, "{:?}", messages(&found));
    assert_eq!(
        found[0].path,
        PathBuf::from("Project/hub/architecture.yaml")
    );
    let named = Vec::from_fn(7, |n| {
        format!("Project/d{n} (Project/d{n}/f.rs:7 uses Project/hub/mod.rs)")
    });
    assert_eq!(
        messages(&found),
        [format!(
            "directory is depended on by 7 other directories (limit 6): {}; it depends on Project/base (Project/hub/one.rs:7 uses Project/base/f.rs); reduce incoming coupling, or remove every dependency of its own, since a directory that depends on no other project directory has no limit",
            named.join(", ")
        )]
    );
    assert!(loaded.check_coupling(&into_hub(6)).is_empty());
}
