use cfg::{CfgAtom, CfgExpr};
use std::collections::BTreeMap;

const SINGLE: [&str; 5] = [
    "target_os",
    "target_arch",
    "target_env",
    "target_endian",
    "target_pointer_width",
];
const WASM_SYSTEMS: [&str; 4] = ["none", "unknown", "wasi", "emscripten"];
const MOST_WAYS: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    On,
    Off,
}

impl State {
    pub fn on(self) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
        }
    }

    fn opposite(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Choice(BTreeMap<CfgAtom, State>);

impl Choice {
    pub fn len(&self) -> usize {
        self.0.len()
    }

    pub fn on(&self) -> impl Iterator<Item = &CfgAtom> {
        let on = self.0.iter().filter(|(_, state)| state.on());
        on.map(|(atom, _)| atom)
    }

    pub fn flag(&self, name: &str) -> bool {
        self.on().any(|atom| match atom {
            CfgAtom::Flag(flag) => flag.as_str() == name,
            CfgAtom::KeyValue { .. } => false,
        })
    }

    pub fn value(&self, name: &str) -> Option<&str> {
        self.values(name).next()
    }

    pub fn decide(&mut self, atom: CfgAtom, state: State) {
        self.0.entry(atom).or_insert(state);
    }

    pub fn joined(&self, other: &Self) -> Option<Self> {
        let mut whole = self.clone();
        for (atom, state) in &other.0 {
            let before = whole.0.insert(atom.clone(), *state);
            let opposed = before.is_some_and(|before| before != *state);
            if opposed {
                return None;
            }
        }
        whole.possible().then_some(whole)
    }

    fn values(&self, name: &str) -> impl Iterator<Item = &str> {
        self.on().filter_map(move |atom| match atom {
            CfgAtom::KeyValue { key, value } => (key.as_str() == name).then(|| value.as_str()),
            CfgAtom::Flag(_) => None,
        })
    }

    fn possible(&self) -> bool {
        let single = SINGLE.iter().all(|name| self.values(name).count() < 2);
        let families = ["unix", "windows"].into_iter();
        let mut families = families.filter(|family| self.flag(family));
        let family = families.next();
        let one_family = families.next().is_none();
        let fits = self.family_fits(family) && self.wasm_fits(family);
        single && one_family && fits
    }

    fn family_fits(&self, family: Option<&str>) -> bool {
        let windows = self.value("target_os").map(|system| system == "windows");
        match (family, windows) {
            (Some(family), Some(windows)) => (family == "windows") == windows,
            (None, _) | (_, None) => true,
        }
    }

    fn wasm_fits(&self, family: Option<&str>) -> bool {
        let wasm = self.value("target_arch").is_some_and(is_wasm);
        let system = self.value("target_os");
        let own_system = system.is_none_or(|system| WASM_SYSTEMS.contains(&system));
        let own_family = family != Some("windows");
        let own_place = own_system && own_family;
        own_place || !wasm
    }
}

pub(super) fn is_wasm(architecture: &str) -> bool {
    architecture.starts_with("wasm")
}

pub(super) fn ways(condition: &CfgExpr, state: State) -> Vec<Choice> {
    match (condition, state) {
        (CfgExpr::Invalid, _) => vec![Choice::default()],
        (CfgExpr::Atom(atom), _) => of_atom(atom, state),
        (CfgExpr::Not(inner), _) => ways(inner, state.opposite()),
        (CfgExpr::All(parts), State::On) | (CfgExpr::Any(parts), State::Off) => {
            together(parts, state)
        }
        (CfgExpr::All(parts), State::Off) | (CfgExpr::Any(parts), State::On) => {
            let each = parts.iter().flat_map(|part| ways(part, state));
            each.take(MOST_WAYS).collect()
        }
    }
}

fn of_atom(atom: &CfgAtom, state: State) -> Vec<Choice> {
    let decided = match atom.to_string().as_str() {
        "true" => Some(State::On),
        "false" => Some(State::Off),
        _ => None,
    };
    match decided {
        Some(decided) if decided == state => vec![Choice::default()],
        Some(_) => Vec::new(),
        None => vec![Choice(BTreeMap::from([(atom.clone(), state)]))],
    }
}

fn together(parts: &[CfgExpr], state: State) -> Vec<Choice> {
    parts.iter().fold(vec![Choice::default()], |made, part| {
        let next = ways(part, state);
        let joined = made
            .iter()
            .flat_map(|one| next.iter().filter_map(|other| one.joined(other)));
        joined.take(MOST_WAYS).collect()
    })
}
