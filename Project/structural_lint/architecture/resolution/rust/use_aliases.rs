use super::name_answer::{Answer, Found, Located, Meaning, Meanings};
use super::name_bindings::crate_place;
use super::name_query::{Around, Asker, Binding, Kind, Query, Viewer, Wanted, key};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{
    BareName, Namespace, PathEnd, WrittenIn, prelude_origin,
};
use crate::structural_lint::architecture::resolution::resolved::Resolved;
use anyhow::{Context, Result};
use std::{collections::BTreeSet, iter::Peekable, mem, ops::ControlFlow, path::Path, str::Split};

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

    pub(super) fn brought_in_a_block(&self, path: &str, around: Around<'_>) -> Option<String> {
        let Around { scope, wildcards } = around;
        let first = path.split("::").next();
        let name = first.filter(|name| !matches!(*name, "" | "super"))?;
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let meaning = |path: &str| self.meanings(scope, path, &query).container;
        let mut brought = wildcards.iter().filter(|wildcard| {
            let named = format!("{wildcard}::{name}");
            meaning(wildcard).module() && meaning(&named).answer.inside_the_crate()
        });
        let wildcard = brought.next()?;
        Some(format!("{wildcard}::{path}"))
    }

    // DECISION: D105
    pub fn outside_names(&self, source: &Path, bare: &BareName) -> BTreeSet<String> {
        let bases = self.bases(source).into_iter();
        let names =
            bases.flat_map(|base| self.outside(&[base, bare.scope.as_slice()].concat(), bare));
        names.collect()
    }

    // DECISION: D105
    fn outside(&self, scope: &[String], bare: &BareName) -> BTreeSet<String> {
        let name = &bare.name;
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let mut outside = BTreeSet::new();
        for wildcard in &bare.wildcards {
            let opened = self.meanings(scope, wildcard, &query);
            match opened.sought(PathEnd::Module).external() {
                Some(origin) => {
                    outside.insert(format!("{origin}::{name}"));
                }
                None => {
                    let named = self.meanings(scope, &format!("{wildcard}::{name}"), &query);
                    let given = named.sought(PathEnd::Name).inside_the_crate();
                    if given {
                        return outside;
                    }
                }
            }
        }
        let binding = Binding {
            module: scope,
            name,
            key: &key(scope, name),
            kind: match bare.namespace {
                Namespace::Types => Kind::Container,
                Namespace::Values => Kind::Value,
            },
            round: 0,
        };
        outside.extend(self.brought_from_outside(binding, &query));
        outside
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
                external: Some(path),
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

    // DECISION: D105
    fn crate_in_scope(&self, binding: Binding<'_>, query: &Query) -> Option<Found> {
        let own_item = format!("{}::", binding.name);
        let shadowed = match self.declared(binding, query) {
            ControlFlow::Continue(_) => false,
            ControlFlow::Break(Answer::Found(found)) => match found.place {
                Located::External(origin) => !origin.starts_with(&own_item),
                Located::Module(_) | Located::Item(_) => true,
            },
            ControlFlow::Break(Answer::Waiting | Answer::Unresolved(_) | Answer::Absent) => true,
        };
        match shadowed {
            true => None,
            false => self.crate_named(binding),
        }
    }

    fn among_crates(&self, binding: Binding<'_>) -> Answer {
        match binding.kind {
            Kind::Value => Answer::Absent,
            Kind::Container => self.crate_named(binding).map_or_else(
                || Answer::Unresolved(format!("undeclared external Rust crate {}", binding.name)),
                Answer::Found,
            ),
        }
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

    fn crate_named(&self, binding: Binding<'_>) -> Option<Found> {
        let Binding { name, kind, .. } = binding;
        let declared = self.external.contains(name);
        let place = match (declared, self.own.contains(name)) {
            (true, true) => crate_place("self"),
            (true, false) => crate_place(name),
            (false, _) => crate_place(&self.crates.get(&key(&[], name))?.written.path),
        };
        kind.takes_modules().then(|| Found::at(place))
    }

    pub(super) fn module_result(&self, module: &[String]) -> Result<Resolved> {
        let module = self
            .modules
            .get(module)
            .context("Rust module is unresolved")?;
        Ok(Resolved {
            files: BTreeSet::from([module.file.clone()]),
            initializers: BTreeSet::new(),
            external: None,
        })
    }
}

fn missing(module: &[String], name: &str) -> String {
    let name = [module, &[name.to_owned()]].concat().join("::");
    format!("unresolved Rust name {name}; imported, generated or lexical bindings require analysis")
}
