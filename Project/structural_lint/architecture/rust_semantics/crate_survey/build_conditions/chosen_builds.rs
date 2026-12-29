use super::{
    choices::{Assigned, Choice, Fit, State},
    condition_parts::{Condition, Given},
    condition_search::{Met, meet},
    conditions::Conditions,
};
use crate::structural_lint::architecture::rust_semantics::meaning::Place;
use cfg::{CfgAtom, CfgExpr, CfgOptions};
use std::{
    cmp::Reverse,
    collections::{BTreeSet, HashMap},
};

const MOST_BUILDS: usize = 16;
const USUAL: [Setting; 6] = [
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
        values: &[
            "linux", "windows", "macos", "unknown", "none", "ios", "wasi", "espidf",
        ],
    },
    Setting {
        key: "target_env",
        values: &["gnu"],
    },
    Setting {
        key: "target_vendor",
        values: &["apple"],
    },
];
const WITHOUT_A_FAMILY: [&str; 5] = ["none", "wasi", "unknown", "uefi", "hermit"];

struct Setting {
    key: &'static str,
    values: &'static [&'static str],
}

struct Held<'c> {
    builds: usize,
    conditions: HashMap<&'c Condition, Vec<bool>>,
}

impl<'c> Held<'c> {
    fn of(conditions: &'c Conditions<'_>, builds: &[CfgOptions]) -> Self {
        let held = conditions.all().into_iter().map(|condition| {
            let builds = builds.iter().map(|build| condition.holds_in(build));
            (condition, builds.collect())
        });
        Self {
            builds: builds.len(),
            conditions: held.collect(),
        }
    }

    fn meet(&self, given: &Given) -> bool {
        let conditions = given.conditions().iter();
        let held = conditions.filter_map(|condition| self.conditions.get(condition));
        let held = Vec::from_iter(held);
        (0..self.builds).any(|build| held.iter().all(|held| held[build]))
    }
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
    let held = Held::of(conditions, builds);
    let wanted = conditions.wanted.iter();
    let wanted = wanted.filter(|(line, _)| !conditions.read.contains(line));
    let always_in = conditions.left_out.iter();
    let always_in = always_in.filter(|(_, ways)| !ways.iter().any(|way| held.meet(way)));
    let unread = wanted.chain(always_in);
    let unread = unread.filter(|(_, ways)| ways.iter().any(may_be_met));
    unread.map(|(line, _)| line.site.place).collect()
}

fn may_be_met(given: &Given) -> bool {
    match meet(given, &mut Choice::default()) {
        Met::Together | Met::Unknown => true,
        Met::Never => false,
    }
}

fn open<'c>(conditions: &'c Conditions<'_>, chosen: &[CfgOptions]) -> Vec<&'c Given> {
    let held = Held::of(conditions, chosen);
    let mut needed = BTreeSet::new();
    let mut others = BTreeSet::new();
    let lines = conditions
        .wanted
        .values()
        .chain(conditions.left_out.values());
    for ways in lines {
        let open = ways.iter().filter(|way| !held.meet(way));
        let open = Vec::from_iter(open);
        others.extend(open.iter().copied());
        let unread = open.len() == ways.len();
        if unread {
            let open = open.into_iter().filter(|way| may_be_met(way));
            needed.extend(open.min_by_key(|way| (forks(way), names(way))));
        }
    }
    let lines = [needed, others].into_iter();
    lines.flat_map(hardest_first).collect()
}

fn hardest_first(ways: BTreeSet<&Given>) -> Vec<&Given> {
    let mut ways = Vec::from_iter(ways);
    ways.sort_by_cached_key(|way| (forks(way), Reverse(names(way))));
    ways
}

fn covering(open: Vec<&Given>, most: usize) -> Vec<Choice> {
    let mut made: Vec<Choice> = Vec::new();
    for given in open {
        let joined = made.iter_mut().any(|build| joins(given, build));
        let room = !joined && made.len() < most;
        let mut fresh = Choice::default();
        let fits = room && joins(given, &mut fresh);
        if fits {
            made.push(fresh);
        }
    }
    made
}

fn joins(given: &Given, build: &mut Choice) -> bool {
    match meet(given, build) {
        Met::Together => true,
        Met::Never | Met::Unknown => false,
    }
}

fn names(given: &Given) -> usize {
    let conditions = given.conditions().iter();
    conditions.map(|condition| condition.atoms().len()).sum()
}

fn forks(given: &Given) -> usize {
    let conditions = given.conditions().iter();
    let conditions = conditions.map(Condition::expression);
    conditions.map(forks_in).sum()
}

fn forks_in(condition: &CfgExpr) -> usize {
    match condition {
        CfgExpr::Invalid | CfgExpr::Atom(_) => 0,
        CfgExpr::Not(inner) => forks_in(inner),
        CfgExpr::All(parts) => parts.iter().map(forks_in).sum(),
        CfgExpr::Any(parts) => 1 + parts.iter().map(forks_in).sum::<usize>(),
    }
}

fn filled(choice: &Choice, atoms: &BTreeSet<CfgAtom>) -> CfgOptions {
    let mut choice = choice.clone();
    for Setting { key, values } in USUAL {
        let missing = choice.value(key).is_none();
        if missing {
            let mut values = values.iter().map(|value| Assigned { key, value }.atom());
            values.any(|value| match choice.take(&value, State::On) {
                Fit::Known | Fit::Fresh(_) => true,
                Fit::Never => false,
            });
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
        choice.take(atom, State::On);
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
