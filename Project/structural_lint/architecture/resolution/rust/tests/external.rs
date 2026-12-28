use super::{expected, led, path, sources};
use crate::structural_lint::architecture::resolution::rust::Rust;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[test]
fn external_crates_do_not_hide_missing_anchored_paths() {
    let sources = sources(&[("lib.rs", "mod std { pub fn local() {} }")]);
    let external = BTreeSet::from(["std".into(), "dep".into()]);
    let resolver = Rust::new(Path::new("lib.rs"), &sources, &external, &BTreeMap::new()).unwrap();
    assert_eq!(
        led(&resolver, "lib.rs", &path("std::local")).unwrap().files,
        expected("lib.rs")
    );
    assert_eq!(
        led(&resolver, "lib.rs", &path("::std::fmt"))
            .unwrap()
            .external,
        BTreeSet::from(["std::fmt".into()])
    );
    assert_eq!(
        led(&resolver, "lib.rs", &path("dep::Item"))
            .unwrap()
            .external,
        BTreeSet::from(["dep::Item".into()])
    );
    assert!(led(&resolver, "lib.rs", &path("crate::dep::Item")).is_err());
    assert!(led(&resolver, "lib.rs", &path("unknown::Item")).is_err());
}

#[test]
fn clock_constructors_resolve_to_their_full_std_path() {
    let sources = sources(&[(
        "lib.rs",
        "use std::time::Instant; fn f() { let _ = Instant::now(); }",
    )]);
    let external = BTreeSet::from(["std".into()]);
    let resolver = Rust::new(Path::new("lib.rs"), &sources, &external, &BTreeMap::new()).unwrap();
    assert_eq!(
        led(&resolver, "lib.rs", &path("Instant::now"))
            .unwrap()
            .external,
        BTreeSet::from(["std::time::Instant::now".into()])
    );
    assert_eq!(
        led(&resolver, "lib.rs", &path("std::time::SystemTime::now"))
            .unwrap()
            .external,
        BTreeSet::from(["std::time::SystemTime::now".into()])
    );
}
