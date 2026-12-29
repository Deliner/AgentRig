use super::{
    choices::{Assigned, Choice, State},
    condition_parts::atoms,
    condition_search::{Met, met},
    conditions::Conditions,
};
use crate::structural_lint::architecture::rust_semantics::meaning::Place;
use cfg::{CfgAtom, CfgExpr, CfgOptions};
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

const MOST_BUILDS: usize = 16;
const USUAL: [Setting; 4] = [
    Setting {
        key: "target_arch",
        values: &["x86_64", "aarch64", "wasm32"],
    },
    Setting {
        key: "target_endian",
        values: &["little", "big"],
    },
    Setting {
        key: "target_pointer_width",
        values: &["64", "32"],
    },
    Setting {
        key: "target_os",
        values: &["linux", "windows", "macos", "unknown", "none"],
    },
];
const WITHOUT_A_FAMILY: [&str; 5] = ["none", "wasi", "unknown", "uefi", "hermit"];

struct Setting {
    key: &'static str,
    values: &'static [&'static str],
}

pub fn chosen_builds(conditions: &Conditions<'_>) -> Vec<CfgOptions> {
    let atoms = conditions.atoms();
    let mut chosen = vec![filled(&Choice::default(), &atoms)];
    let conditional = !atoms.is_empty();
    if conditional {
        chosen.push(CfgOptions::default());
        let made = covering(open(conditions, &chosen), MOST_BUILDS - chosen.len());
        chosen.extend(made.iter().map(|build| filled(build, &atoms)));
    }
    chosen
}

pub fn unread<'a>(conditions: &Conditions<'a>, builds: &[CfgOptions]) -> BTreeSet<Place<'a>> {
    let wanted = conditions.wanted.iter();
    let wanted = wanted.filter(|(line, _)| !conditions.read.contains(line));
    let always_in = conditions.left_out.iter();
    let always_in = always_in.filter(|(_, ways)| !ways.values().any(|way| is_met(way, builds)));
    let unread = wanted.chain(always_in);
    let unread = unread.filter(|(_, ways)| ways.values().any(may_be_met));
    unread.map(|(line, _)| line.site.place).collect()
}

fn is_met(condition: &CfgExpr, builds: &[CfgOptions]) -> bool {
    let mut builds = builds.iter();
    builds.any(|build| build.check(condition) != Some(false))
}

fn may_be_met(condition: &CfgExpr) -> bool {
    match met(condition, &Choice::default()) {
        Met::By(_) | Met::Unknown => true,
        Met::Never => false,
    }
}

fn open<'c>(conditions: &'c Conditions<'_>, chosen: &[CfgOptions]) -> Vec<&'c CfgExpr> {
    let mut needed = BTreeMap::new();
    let mut others = BTreeMap::new();
    let lines = conditions
        .wanted
        .values()
        .chain(conditions.left_out.values());
    for ways in lines {
        let open = ways.iter().filter(|(_, way)| !is_met(way, chosen));
        let open = Vec::from_iter(open);
        others.extend(open.iter().copied());
        let unread = open.len() == ways.len();
        if unread {
            let open = open.into_iter().filter(|(_, way)| may_be_met(way));
            needed.extend(open.min_by_key(|(_, way)| (forks(way), atoms(way).len())));
        }
    }
    let lines = [needed, others].into_iter();
    lines.flat_map(hardest_first).collect()
}

fn hardest_first<'c>(ways: BTreeMap<&'c String, &'c CfgExpr>) -> Vec<&'c CfgExpr> {
    let mut ways = Vec::from_iter(ways.into_values());
    ways.sort_by_cached_key(|way| (forks(way), Reverse(atoms(way).len())));
    ways
}

fn covering(open: Vec<&CfgExpr>, most: usize) -> Vec<Choice> {
    let mut made: Vec<Choice> = Vec::new();
    for condition in open {
        let joined = made
            .iter_mut()
            .find_map(|build| match met(condition, build) {
                Met::By(whole) => Some((build, whole)),
                Met::Never | Met::Unknown => None,
            });
        if let Some((build, whole)) = joined {
            *build = whole;
            continue;
        }
        let room = made.len() < most;
        match met(condition, &Choice::default()) {
            Met::By(build) if room => made.push(build),
            Met::By(_) | Met::Never | Met::Unknown => {}
        }
    }
    made
}

fn forks(condition: &CfgExpr) -> usize {
    match condition {
        CfgExpr::Invalid | CfgExpr::Atom(_) => 0,
        CfgExpr::Not(inner) => forks(inner),
        CfgExpr::All(parts) => parts.iter().map(forks).sum(),
        CfgExpr::Any(parts) => 1 + parts.iter().map(forks).sum::<usize>(),
    }
}

fn filled(choice: &Choice, atoms: &BTreeSet<CfgAtom>) -> CfgOptions {
    let mut choice = choice.clone();
    for Setting { key, values } in USUAL {
        let missing = choice.value(key).is_none();
        if missing {
            let mut values = values.iter().map(|value| Assigned { key, value }.atom());
            let fitting = values.find_map(|value| choice.with(&value, State::On));
            choice = fitting.unwrap_or(choice);
        }
    }
    let family = match choice.value("target_os") {
        Some("windows") => "windows",
        Some(system) if WITHOUT_A_FAMILY.contains(&system) => "",
        _ => "unix",
    };
    let usual = atoms.iter().filter(|atom| is_usual(atom, family));
    let usual = Vec::from_iter(usual);
    for atom in usual {
        choice = choice.with(atom, State::On).unwrap_or(choice);
    }
    choice.options()
}

fn is_usual(atom: &CfgAtom, family: &str) -> bool {
    match atom {
        CfgAtom::Flag(flag) => match flag.as_str() {
            "test" | "debug_assertions" => true,
            name @ ("unix" | "windows") => name == family,
            _ => false,
        },
        CfgAtom::KeyValue { key, value } => match key.as_str() {
            "feature" | "target_has_atomic" => true,
            "panic" => value.as_str() == "unwind",
            "target_family" => value.as_str() == family,
            _ => false,
        },
    }
}
