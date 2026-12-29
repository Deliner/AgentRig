use super::{
    choices::{Choice, State, is_wasm, ways},
    written_conditions::Conditions,
};
use crate::structural_lint::architecture::rust_semantics::meaning::Project;
use cfg::{CfgAtom, CfgExpr, CfgOptions};
use intern::Symbol;
use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

const MOST_BUILDS: usize = 16;
const USUAL: [Setting; 3] = [
    Setting {
        key: "target_arch",
        value: "x86_64",
    },
    Setting {
        key: "target_endian",
        value: "little",
    },
    Setting {
        key: "target_pointer_width",
        value: "64",
    },
];
const OTHER_SYSTEMS: [&str; 5] = ["none", "wasi", "unknown", "uefi", "hermit"];

struct Setting {
    key: &'static str,
    value: &'static str,
}

impl Setting {
    fn atom(&self) -> CfgAtom {
        CfgAtom::KeyValue {
            key: Symbol::intern(self.key),
            value: Symbol::intern(self.value),
        }
    }
}

pub struct Builds {
    pub chosen: Vec<CfgOptions>,
    pub left: usize,
}

impl Builds {
    pub fn of(project: Project<'_>) -> Self {
        let conditions = Conditions::of(project);
        let mut atoms = BTreeSet::new();
        for condition in &conditions.present {
            collect(condition, &mut atoms);
        }
        let mut builds = Self {
            chosen: vec![filled(&Choice::default(), &atoms)],
            left: 0,
        };
        let conditional = !atoms.is_empty();
        if conditional {
            builds.chosen.push(CfgOptions::default());
            builds.cover(&conditions.present, &atoms);
            builds.cover(&conditions.absent, &atoms);
        }
        builds
    }

    fn cover(&mut self, conditions: &[CfgExpr], atoms: &BTreeSet<CfgAtom>) {
        let mut made: Vec<Choice> = Vec::new();
        for ways in self.wanted(conditions) {
            let room = self.chosen.len() + made.len() < MOST_BUILDS;
            let place = made.iter_mut().find_map(|build| {
                let whole = ways.iter().find_map(|way| build.joined(way))?;
                Some((build, whole))
            });
            match (place, ways.into_iter().next()) {
                (Some((build, whole)), _) => *build = whole,
                (None, Some(way)) if room => made.push(way),
                (None, _) => self.left += 1,
            }
        }
        let made = made.iter().map(|build| filled(build, atoms));
        self.chosen.extend(made);
    }

    fn wanted(&self, conditions: &[CfgExpr]) -> Vec<Vec<Choice>> {
        let open = conditions.iter().filter(|condition| {
            let mut builds = self.chosen.iter();
            !builds.any(|build| build.check(condition) == Some(true))
        });
        let open = open.map(|condition| (condition.to_string(), ways(condition, State::On)));
        let open = BTreeMap::from_iter(open);
        let mut wanted = Vec::from_iter(open.into_values().filter(|ways| !ways.is_empty()));
        wanted.sort_by_key(|ways| (ways.len(), Reverse(ways.iter().map(Choice::len).min())));
        wanted
    }
}

fn collect(condition: &CfgExpr, atoms: &mut BTreeSet<CfgAtom>) {
    match condition {
        CfgExpr::Invalid => {}
        CfgExpr::Atom(atom) => {
            let varies = !matches!(atom.to_string().as_str(), "true" | "false");
            if varies {
                atoms.insert(atom.clone());
            }
        }
        CfgExpr::All(parts) | CfgExpr::Any(parts) => {
            for part in parts {
                collect(part, atoms);
            }
        }
        CfgExpr::Not(inner) => collect(inner, atoms),
    }
}

fn filled(choice: &Choice, atoms: &BTreeSet<CfgAtom>) -> CfgOptions {
    let mut choice = choice.clone();
    let wasm = choice.value("target_arch").is_some_and(is_wasm);
    let system = Setting {
        key: "target_os",
        value: match (wasm, choice.flag("windows")) {
            (true, _) => "unknown",
            (false, true) => "windows",
            (false, false) => "linux",
        },
    };
    for setting in USUAL.into_iter().chain([system]) {
        let missing = choice.value(setting.key).is_none();
        if missing {
            choice.decide(setting.atom(), State::On);
        }
    }
    let family = match choice.value("target_os") {
        Some("windows") => "windows",
        Some(system) if OTHER_SYSTEMS.contains(&system) => "",
        _ => "unix",
    };
    for atom in atoms {
        let state = match usual(atom, family) {
            true => State::On,
            false => State::Off,
        };
        choice.decide(atom.clone(), state);
    }
    CfgOptions::from_iter(choice.on().cloned())
}

fn usual(atom: &CfgAtom, family: &str) -> bool {
    match atom {
        CfgAtom::Flag(flag) => match flag.as_str() {
            "test" | "debug_assertions" => true,
            name @ ("unix" | "windows") => name == family,
            _ => false,
        },
        CfgAtom::KeyValue { key, value } => match key.as_str() {
            "feature" | "target_has_atomic" => true,
            "target_family" => value.as_str() == family,
            _ => false,
        },
    }
}
