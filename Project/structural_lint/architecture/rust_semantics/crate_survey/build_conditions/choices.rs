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
const APPLE_SYSTEMS: &[&str] = &["ios", "macos", "tvos", "visionos", "watchos"];
const OWN_SYSTEMS: [Bound; 9] = [
    Bound {
        key: "target_vendor",
        values: &["apple"],
        systems: APPLE_SYSTEMS,
    },
    Bound {
        key: ENVIRONMENT,
        values: &["gnu"],
        systems: &["hurd", "linux", "vxworks", "windows"],
    },
    Bound {
        key: ENVIRONMENT,
        values: &["musl", "ohos"],
        systems: &["linux"],
    },
    Bound {
        key: ENVIRONMENT,
        values: &["uclibc"],
        systems: &["l4re", "linux"],
    },
    Bound {
        key: ENVIRONMENT,
        values: &["msvc"],
        systems: &["windows"],
    },
    Bound {
        key: ENVIRONMENT,
        values: &["newlib"],
        systems: &["espidf", "horizon", "rtems", "vita"],
    },
    Bound {
        key: ENVIRONMENT,
        values: &["macabi", "sim"],
        systems: APPLE_SYSTEMS,
    },
    Bound {
        key: ENVIRONMENT,
        values: &["p1", "p2", "p3"],
        systems: &["wasi"],
    },
    Bound {
        key: ENVIRONMENT,
        values: &["sgx"],
        systems: &["unknown"],
    },
];
const ENVIRONMENT: &str = "target_env";
const WASM: &str = "wasm";
const WASM_SYSTEMS: [&str; 5] = ["none", "unknown", "wasi", "emscripten", "linux"];

struct Bound {
    key: &'static str,
    values: &'static [&'static str],
    systems: &'static [&'static str],
}

pub(super) enum Fit {
    Known,
    Fresh(CfgAtom),
    Never,
}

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

    pub fn take(&mut self, atom: &CfgAtom, state: State) -> Fit {
        let atom = one_spelling(atom);
        let known = match &atom {
            CfgAtom::Flag(flag) if *flag == sym::true_ => Some(State::On),
            CfgAtom::Flag(flag) if *flag == sym::false_ => Some(State::Off),
            CfgAtom::Flag(_) | CfgAtom::KeyValue { .. } => self.0.get(&atom).copied(),
        };
        if let Some(known) = known {
            let same = known == state;
            return if same { Fit::Known } else { Fit::Never };
        }
        self.0.insert(atom.clone(), state);
        let fits = !is_of_the_target(&atom) || self.is_possible();
        if fits {
            Fit::Fresh(atom)
        } else {
            self.forget(&atom);
            Fit::Never
        }
    }

    pub fn forget(&mut self, atom: &CfgAtom) {
        self.0.remove(atom);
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
        let own_system = OWN_SYSTEMS.iter().all(|bound| self.keeps(bound));
        let fits = own_system && self.fits_the_system() && self.fits_wasm();
        single && one_family && fits
    }

    fn keeps(&self, bound: &Bound) -> bool {
        let mut named = self.values(bound.key);
        let bound_here = named.any(|value| bound.values.contains(&value));
        let system = self.value("target_os");
        !bound_here || system.is_none_or(|system| bound.systems.contains(&system))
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

fn is_of_the_target(atom: &CfgAtom) -> bool {
    match atom {
        CfgAtom::Flag(name) => FAMILIES.contains(&name.as_str()),
        CfgAtom::KeyValue { key, .. } => {
            let key = key.as_str();
            key == FAMILY || SINGLE.contains(&key)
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
