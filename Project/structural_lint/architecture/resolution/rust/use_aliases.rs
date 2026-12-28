use super::name_answer::{Answer, Found, Located, Meaning, Meanings};
use super::name_bindings::Outside;
use super::name_query::{Asker, Binding, Kind, Query, Viewer, Wanted, key};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{
    BareName, Brought, Namespace, PathEnd, WrittenIn, prelude_origin,
};
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result};
use std::{collections::BTreeSet, iter::Peekable, mem, path::Path, str::Split};

#[derive(Clone, Copy)]
enum Among {
    Crates,
    Scope,
    Module,
}

struct Route<'p> {
    module: Vec<String>,
    round: usize,
    conditional: bool,
    among: Among,
    names: Peekable<Split<'p, &'static str>>,
}

impl<'p> Route<'p> {
    fn start(scope: &[String], path: &'p str) -> Result<Self, &'static str> {
        let written = path.trim_start_matches("::");
        let nameless = written.split("::").any(|name| name.is_empty());
        if nameless {
            return Err("empty Rust path component");
        }
        let mut route = Self {
            module: scope.to_vec(),
            round: 0,
            conditional: false,
            among: Among::Scope,
            names: written.split("::").peekable(),
        };
        let absolute = written.len() < path.len();
        if absolute {
            route.among = Among::Crates;
            return Ok(route);
        }
        let rooted = route.names.next_if_eq(&"crate").is_some();
        if rooted {
            route.module.clear();
        }
        let keyword = rooted || route.names.next_if_eq(&"self").is_some();
        if keyword {
            route.among = Among::Module;
        }
        while route.names.next_if_eq(&"super").is_some() {
            route.module.pop().ok_or("super escapes the crate root")?;
            route.among = Among::Module;
        }
        Ok(route)
    }

    fn binding<'b>(&'b self, name: &'b str, key: &'b [String], kind: Kind) -> Binding<'b> {
        Binding {
            module: &self.module,
            name,
            key,
            kind,
            round: self.round,
        }
    }
}

enum Stop<'p> {
    At(Answer),
    Name { route: Route<'p>, name: &'p str },
}

enum Standing {
    Taken,
    Supposed,
    Elsewhere,
}

impl Rust<'_> {
    pub fn exported(&self, path: &str, end: PathEnd) -> Result<Resolved> {
        let query = Query::settled(Viewer::OtherCrate);
        let found = self.meanings(&[], path, &query).sought(end).found()?;
        self.result(self.asked_by(found, Asker::OtherCrate))
    }

    pub(super) fn path_result(
        &self,
        wanted: Wanted<'_>,
        scope: &[String],
        written_in: WrittenIn,
    ) -> Result<Resolved> {
        let asked = |viewer| {
            let meanings = self.meanings(scope, wanted.path, &Query::settled(viewer));
            let entered = meanings.twofold() && self.enters_an_import(wanted, scope);
            let end = match (wanted.end, entered) {
                (PathEnd::Unwritten, true) => PathEnd::TypeFirst,
                (end, _) => end,
            };
            meanings.sought(end)
        };
        let own = asked(Viewer::Module(scope.to_vec()));
        let answer = match written_in {
            WrittenIn::Module => own,
            WrittenIn::MacroRule => own.or(asked(Viewer::Anywhere)),
        };
        self.result(self.asked_by(answer.found()?, self.file_of(scope)?))
    }

    // DECISION: D136
    pub(super) fn taken_path(&self, path: &str, brought: &[Brought], scope: &[String]) -> String {
        let mut supposed = Vec::new();
        for one in brought {
            match self.standing(one, scope) {
                Standing::Taken => return one.path(),
                Standing::Supposed => supposed.push(one),
                Standing::Elsewhere => {}
            }
        }
        match supposed.as_slice() {
            [only] if !self.known_to_the_module(path, scope) => only.path(),
            _ => path.to_owned(),
        }
    }

    fn known_to_the_module(&self, path: &str, scope: &[String]) -> bool {
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let absolute = path.starts_with("::");
        let first = path.split("::").next().unwrap_or(path);
        absolute || self.meanings(scope, first, &query).container.answer.known()
    }

    fn standing(&self, brought: &Brought, scope: &[String]) -> Standing {
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let Meanings {
            container, value, ..
        } = self.meanings(scope, &brought.named, &query);
        let alone = brought.rest.is_empty();
        let owner = || self.meanings(scope, brought.owner(), &query).container;
        match (brought.certain, container.tells(), value.answer.known()) {
            (true, false, true) if !alone => Standing::Elsewhere,
            (true, _, _) => Standing::Taken,
            (false, _, _) if owner().external() => Standing::Supposed,
            (false, _, _) if !owner().module() => Standing::Elsewhere,
            (false, _, true) if alone => Standing::Taken,
            (false, _, _) if container.answer.known() => Standing::Taken,
            (false, true, _) => Standing::Supposed,
            (false, false, _) => Standing::Elsewhere,
        }
    }

    // DECISION: D105
    pub fn outside_names(&self, source: &Path, bare: &BareName) -> Vec<String> {
        let bases = self.bases(source).into_iter();
        let scopes = bases.map(|base| [base, bare.scope.as_slice()].concat());
        scopes.flat_map(|scope| self.outside(scope, bare)).collect()
    }

    // DECISION: D105
    fn outside(&self, scope: Vec<String>, bare: &BareName) -> Vec<String> {
        let query = Query::settled(Viewer::Module(scope.clone()));
        let mut origins = Vec::new();
        for brought in &bare.brought {
            let owner = self.meanings(&scope, brought.owner(), &query);
            let owner = owner.sought(PathEnd::Module);
            let Outside {
                origins: opened,
                given,
            } = match owner.place() {
                Some(Located::Item(module)) if self.varies(&module, &brought.named) => {
                    return origins;
                }
                Some(place) => self.given_by(place, bare, &query),
                None => Outside::default(),
            };
            origins.extend(opened);
            if given {
                return origins;
            }
        }
        let asked = (!bare.bound).then(|| self.given_by(Located::Module(scope), bare, &query));
        origins.extend(asked.unwrap_or_default().origins);
        origins
    }

    // DECISION: D105
    fn given_by(&self, place: Located, bare: &BareName, query: &Query) -> Outside {
        let name = &bare.name;
        match place {
            Located::External(origin) => Outside {
                origins: vec![format!("{origin}::{name}")],
                given: false,
            },
            Located::Item(_) => Outside::default(),
            Located::Module(module) => {
                let binding = Binding {
                    module: &module,
                    name,
                    key: &key(&module, name),
                    kind: match bare.namespace {
                        Namespace::Types => Kind::Container,
                        Namespace::Values => Kind::Value,
                    },
                    round: 0,
                };
                self.brought_from_outside(binding, query)
            }
        }
    }

    // DECISION: D105
    pub fn opens(&self, path: &str) -> Option<BTreeSet<String>> {
        let query = Query::settled(Viewer::OtherCrate);
        let opened = self.meanings(&[], path, &query).sought(PathEnd::Name);
        opened.place().map(|place| match place {
            Located::External(origin) => self.origins(origin),
            Located::Module(_) | Located::Item(_) => BTreeSet::new(),
        })
    }

    pub(super) fn located(
        &self,
        wanted: Wanted<'_>,
        scope: &[String],
        asker: Asker<'_>,
    ) -> Result<Located> {
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let meanings = self.meanings(scope, wanted.path, &query);
        Ok(self.asked_by(meanings.sought(wanted.end).found()?, asker))
    }

    pub(super) fn file_of(&self, scope: &[String]) -> Result<Asker<'_>> {
        let module = self
            .modules
            .get(scope)
            .context("Rust module scope is unresolved")?;
        Ok(Asker::File(&module.file))
    }

    fn asked_by(&self, found: Found, asker: Asker<'_>) -> Located {
        let Found { facades, place, .. } = found;
        let mut facades = facades.into_iter();
        let facade = match (&place, asker) {
            (Located::Module(_), _) | (Located::External(_), Asker::OtherCrate) => None,
            (Located::Item(_), Asker::OtherCrate) => facades.next(),
            (Located::Item(_) | Located::External(_), Asker::File(asker)) => {
                facades.find(|facade| self.modules[facade].file != asker)
            }
        };
        facade.map_or(place, Located::Item)
    }

    fn result(&self, located: Located) -> Result<Resolved> {
        match located {
            Located::Module(module) | Located::Item(module) => self.module_result(&module),
            Located::External(path) => Ok(Resolved {
                files: BTreeSet::new(),
                initializers: BTreeSet::new(),
                external: self.origins(path),
            }),
        }
    }

    pub(super) fn meanings(&self, scope: &[String], path: &str, query: &Query) -> Meanings {
        let (route, name) = match self.walk(scope, path, query) {
            Stop::At(answer) => return answer.into(),
            Stop::Name { route, name } => (route, name),
        };
        let key = &key(&route.module, name);
        let named = |kind| {
            let binding = route.binding(name, key, kind);
            let Meaning { answer, guess } = self.component(binding, route.among, query);
            let answer = answer.map(|found| Found {
                conditional: found.conditional || route.conditional,
                ..found
            });
            Meaning { answer, guess }
        };
        Meanings {
            missing: missing(&route.module, name),
            container: named(Kind::Container),
            value: named(Kind::Value),
        }
    }

    fn walk<'p>(&self, scope: &[String], path: &'p str, query: &Query) -> Stop<'p> {
        let mut route = match Route::start(scope, path) {
            Ok(route) => route,
            Err(reason) => return Stop::At(Answer::Unresolved(reason.into())),
        };
        while let Some(name) = route.names.next() {
            let last = route.names.peek().is_none();
            if last {
                return Stop::Name { route, name };
            }
            let among = mem::replace(&mut route.among, Among::Module);
            let key = &key(&route.module, name);
            let binding = route.binding(name, key, Kind::Container);
            let meaning = self.component(binding, among, query);
            let found = match meaning.or_guessed(missing(&route.module, name)) {
                Answer::Found(found) => found,
                doubt @ (Answer::Waiting | Answer::Unresolved(_) | Answer::Absent) => {
                    return Stop::At(doubt);
                }
            };
            let found = match &found.place {
                Located::Module(inner) => {
                    route.module.clone_from(inner);
                    route.round = found.round;
                    route.conditional |= found.conditional;
                    continue;
                }
                Located::Item(_) => found,
                Located::External(origin) => {
                    let names = route.names;
                    let origin = names.fold(origin.clone(), |path, name| format!("{path}::{name}"));
                    found.in_another_crate(origin)
                }
            };
            return Stop::At(Answer::Found(found));
        }
        Stop::At(Answer::Found(Found::at(Located::Module(route.module))))
    }

    fn component(&self, binding: Binding<'_>, among: Among, query: &Query) -> Meaning {
        let named = match among {
            Among::Crates => Some(self.among_crates(binding)),
            Among::Scope => self.crate_in_scope(binding, query).map(Answer::Found),
            Among::Module => None,
        };
        if let Some(answer) = named {
            return answer.into();
        }
        let Meaning { answer, guess } = self.meaning(binding, query);
        let guess = self.hidden(binding, among, query).or(guess);
        Meaning { answer, guess }
    }

    // DECISION: D136
    fn hidden(&self, binding: Binding<'_>, among: Among, query: &Query) -> Option<Found> {
        let origin = prelude_origin(binding.name).filter(|_| binding.kind.takes_modules());
        let standard = origin.map(|origin| Found::at(Located::External(origin)));
        let found = standard.or_else(|| self.crate_named(binding))?;
        let wildcard = match among {
            Among::Scope => self.uses.wildcards(binding.module).next().is_some(),
            Among::Crates | Among::Module => false,
        };
        let kind = Kind::Value;
        let function = self.meaning(Binding { kind, ..binding }, query).answer;
        let hidden = wildcard || function.known();
        hidden.then_some(found)
    }

    pub(super) fn module_result(&self, module: &[String]) -> Result<Resolved> {
        let module = self
            .modules
            .get(module)
            .context("Rust module is unresolved")?;
        Ok(Resolved {
            files: BTreeSet::from([module.file.clone()]),
            initializers: BTreeSet::new(),
            external: BTreeSet::new(),
        })
    }
}

fn missing(module: &[String], name: &str) -> String {
    let name = [module, &[name.to_owned()]].concat().join("::");
    format!("unresolved Rust name {name}; imported, generated or lexical bindings require analysis")
}
