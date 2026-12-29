use cfg::{CfgAtom, CfgOptions};
use intern::{Symbol, sym};
use std::collections::BTreeMap;

const SINGLE: [&str; 8] = [
    "panic",
    "target_abi",
    "target_arch",
    "target_endian",
    "target_env",
    "target_os",
    "target_pointer_width",
    "target_vendor",
];
const FAMILY: &str = "target_family";
const FAMILIES: [&str; 2] = ["unix", "windows"];
const UNIX_SYSTEMS: [&str; 5] = ["android", "freebsd", "ios", "linux", "macos"];
const WASM: &str = "wasm";
const WASM_SYSTEMS: [&str; 4] = ["none", "unknown", "wasi", "emscripten"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum State {
    On,
    Off,
}

impl State {
    fn on(self) -> bool {
        match self {
            Self::On => true,
            Self::Off => false,
        }
    }

    pub fn opposite(self) -> Self {
        match self {
            Self::On => Self::Off,
            Self::Off => Self::On,
        }
    }
}

#[derive(Clone, Default)]
pub(super) struct Choice(BTreeMap<CfgAtom, State>);

impl Choice {
    pub fn value(&self, name: &str) -> Option<&str> {
        self.values(name).next()
    }

    pub fn with(&self, atom: &CfgAtom, state: State) -> Option<Self> {
        let atom = one_spelling(atom);
        let known = match &atom {
            CfgAtom::Flag(flag) if *flag == sym::true_ => Some(State::On),
            CfgAtom::Flag(flag) if *flag == sym::false_ => Some(State::Off),
            CfgAtom::Flag(_) | CfgAtom::KeyValue { .. } => self.0.get(&atom).copied(),
        };
        let mut whole = self.clone();
        match known {
            Some(known) => (known == state).then_some(whole),
            None => {
                whole.0.insert(atom, state);
                whole.is_possible().then_some(whole)
            }
        }
    }

    pub fn options(&self) -> CfgOptions {
        self.on().flat_map(spellings).collect()
    }

    fn on(&self) -> impl Iterator<Item = &CfgAtom> {
        let on = self.0.iter().filter(|(_, state)| state.on());
        on.map(|(atom, _)| atom)
    }

    fn values(&self, name: &str) -> impl Iterator<Item = &str> {
        self.on().filter_map(move |atom| match atom {
            CfgAtom::KeyValue { key, value } => (key.as_str() == name).then(|| value.as_str()),
            CfgAtom::Flag(_) => None,
        })
    }

    fn family(&self, name: &str) -> Option<State> {
        self.0.get(&flag(name)).copied()
    }

    fn is_possible(&self) -> bool {
        let single = SINGLE.iter().all(|name| self.values(name).count() < 2);
        let families = FAMILIES.iter().filter(|name| self.has(name));
        let one_family = families.count() < 2;
        let fits = self.fits_the_system() && self.fits_wasm();
        single && one_family && fits
    }

    fn has(&self, family: &str) -> bool {
        self.family(family).is_some_and(State::on)
    }

    fn lacks(&self, family: &str) -> bool {
        self.family(family).is_some_and(|state| !state.on())
    }

    fn fits_the_system(&self) -> bool {
        match self.value("target_os") {
            None => true,
            Some("windows") => !self.has("unix") && !self.lacks("windows"),
            Some(system) if UNIX_SYSTEMS.contains(&system) => {
                !self.has("windows") && !self.lacks("unix")
            }
            Some(_) => !self.has("windows"),
        }
    }

    fn fits_wasm(&self) -> bool {
        let machine = self.value("target_arch");
        let wasm = machine.map(|machine| machine.starts_with(WASM));
        let family = self.values(FAMILY).any(|family| family == WASM);
        let system = self.value("target_os");
        let own_system = system.is_none_or(|system| WASM_SYSTEMS.contains(&system));
        match (wasm, family) {
            (Some(false), true) => false,
            (Some(true), _) | (None, true) => own_system && !self.has("windows"),
            (Some(false) | None, false) => true,
        }
    }
}

fn flag(name: &str) -> CfgAtom {
    CfgAtom::Flag(Symbol::intern(name))
}

pub(super) struct Assigned<'t> {
    pub key: &'t str,
    pub value: &'t str,
}

impl Assigned<'_> {
    pub fn atom(self) -> CfgAtom {
        CfgAtom::KeyValue {
            key: Symbol::intern(self.key),
            value: Symbol::intern(self.value),
        }
    }
}

fn one_spelling(atom: &CfgAtom) -> CfgAtom {
    match atom {
        CfgAtom::KeyValue { key, value } if key.as_str() == FAMILY => {
            let named = FAMILIES.contains(&value.as_str());
            if named {
                flag(value.as_str())
            } else {
                atom.clone()
            }
        }
        CfgAtom::Flag(_) | CfgAtom::KeyValue { .. } => atom.clone(),
    }
}

fn spellings(atom: &CfgAtom) -> Vec<CfgAtom> {
    let family = match atom {
        CfgAtom::Flag(name) if FAMILIES.contains(&name.as_str()) => Some(name.as_str()),
        CfgAtom::Flag(_) | CfgAtom::KeyValue { .. } => None,
    };
    let (key, families) = (FAMILY, family);
    let family = families.map(|value| Assigned { key, value }.atom());
    [atom.clone()].into_iter().chain(family).collect()
}
