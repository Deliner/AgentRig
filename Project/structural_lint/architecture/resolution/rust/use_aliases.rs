use super::macro_origins::Caller;
use super::name_answer::{Answer, Found, Located, Meaning, Meanings};
use super::name_query::{Asker, Binding, Kind, Query, Skipped, Viewer, Wanted, key};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::{
    BareName, BlockNames, Brought, Opening, PathEnd, WrittenIn, both_conditions, in_every_build,
    name_shared_with_its_crate, prelude_origin,
};
use crate::structural_lint::architecture::resolution::resolved::{
    Given, Outside, Reading, Resolved,
};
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
    conditions: Vec<String>,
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
            conditions: Vec::new(),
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
        self.led_to_a_file(found, Asker::OtherCrate)
    }

    fn led_to_a_file(&self, found: Found, asker: Asker<'_>) -> Result<Resolved> {
        let brought = match &found.place {
            Located::External(origin) if found.opened => self.origins(origin.clone()),
            Located::External(_) | Located::Module(_) | Located::Item(_) => BTreeSet::new(),
        };
        let resolved = self.result(self.asked_by(found, asker))?;
        Ok(Resolved {
            brought,
            ..resolved
        })
    }

    pub(super) fn path_result(
        &self,
        wanted: Wanted<'_>,
        scope: &[String],
        written_in: WrittenIn,
    ) -> Result<Resolved> {
        let skipped = match written_in {
            WrittenIn::UseLine => self.own_line(wanted.path, scope),
            WrittenIn::Module | WrittenIn::MacroRule => Skipped::Nothing,
        };
        let asked = |viewer| {
            let meanings = self.meanings(scope, wanted.path, &Query { viewer, skipped });
            let entered = meanings.twofold() && self.enters_an_import(wanted.path, scope);
            let end = match (wanted.end, entered) {
                (PathEnd::Unwritten, true) => PathEnd::TypeFirst,
                (end, _) => end,
            };
            meanings.sought(end)
        };
        let own = asked(Viewer::Module(scope.to_vec()));
        let answer = match written_in {
            WrittenIn::Module | WrittenIn::UseLine => own,
            WrittenIn::MacroRule => own.or(asked(Viewer::Anywhere)),
        };
        self.led_to_a_file(answer.found()?, self.file_of(scope)?)
    }

    fn own_line(&self, path: &str, scope: &[String]) -> Skipped {
        let first = path.split("::").next().unwrap_or(path);
        let named = self.uses.named(&key(scope, first));
        let own = named.filter(|line| line.import.path == path);
        own.map_or(Skipped::Nothing, |line| Skipped::Line(line.index))
    }

    // DECISION: D136
    pub(super) fn readings(
        &self,
        wanted: Wanted<'_>,
        brought: &[Brought],
        scope: &[String],
    ) -> Vec<Reading> {
        let mut readings = Vec::new();
        let mut sure = Vec::new();
        for one in brought {
            let opened = self.brought_by(one, wanted, scope);
            let given = opened.given.sure();
            sure.extend(given.then(|| opened.conditions.clone()));
            readings.push(Reading {
                path: one.path(),
                opened,
                level: one.level,
            });
            let settled = in_every_build(&sure);
            if settled {
                return readings;
            }
        }
        let opened = match brought.is_empty() {
            true => Outside::surely(Given::Declared),
            false => self.named_in_the_file(wanted, scope),
        };
        readings.push(Reading {
            path: wanted.path.to_owned(),
            opened,
            level: brought.last().map_or(0, |one| one.level + 1),
        });
        readings
    }

    // DECISION: D136
    pub(super) fn readings_of_a_line(
        &self,
        wanted: Wanted<'_>,
        brought: &[Brought],
        scope: &[String],
    ) -> Vec<Reading> {
        let mut readings = self.readings(wanted, brought, scope);
        if let Some(whole) = readings.pop_if(|last| last.path == wanted.path) {
            readings.extend(self.beside_the_prelude(whole, scope));
        }
        readings
    }

    // DECISION: D136
    pub(super) fn readings_past_crates(
        &self,
        wanted: Wanted<'_>,
        brought: &[Brought],
        scope: &[String],
    ) -> Vec<Reading> {
        let mut readings = self.readings(wanted, brought, scope);
        if let Some(whole) = readings.pop_if(|last| last.path == wanted.path) {
            readings.extend(self.beside_a_crate(&whole, scope));
            let level = whole.level + 1;
            readings.extend(self.beside_the_prelude(Reading { level, ..whole }, scope));
        }
        readings
    }

    // DECISION: D136
    fn brought_by(&self, brought: &Brought, wanted: Wanted<'_>, scope: &[String]) -> Outside {
        let itself = brought.itself();
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let opened = match (brought.opening, brought.named.as_str()) {
            (Opening::Named, _) if itself => Outside::surely(Given::Declared),
            (Opening::Named, _) => self.named_by(brought, wanted, scope),
            (Opening::Wildcard, named) => self.led_outside(scope, named, wanted.kinds(), &query),
        };
        opened.under(&brought.conditions)
    }

    fn named_by(&self, brought: &Brought, wanted: Wanted<'_>, scope: &[String]) -> Outside {
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let Meanings {
            container, value, ..
        } = self.meanings(scope, &brought.named, &query);
        let continues = wanted.kinds().len() == 1;
        let named = container.tells();
        let elsewhere = match value.answer.known() {
            _ if named => false,
            true => continues,
            false => {
                let owner = self.meanings(scope, brought.owner(), &query);
                !owner.container.tells()
            }
        };
        if elsewhere {
            return Outside::default();
        }
        let doubtful = |origin: &String| {
            let shared = name_shared_with_its_crate(origin.trim_start_matches("::"));
            continues && shared == Some(wanted.first())
        };
        match container.answer.place() {
            Some(Located::External(origin)) if doubtful(&origin) => {
                Outside::from_a_crate(self.origins(origin), Opening::Wildcard)
            }
            Some(place) => self.given_by_name(place),
            None => Outside::surely(Given::Imported),
        }
    }

    // DECISION: D136
    fn given_by_name(&self, place: Located) -> Outside {
        match place {
            Located::External(origin) if origin.trim_start_matches("::").contains("::") => {
                Outside::from_a_crate(self.origins(origin), Opening::Named)
            }
            Located::External(_) | Located::Module(_) | Located::Item(_) => {
                Outside::surely(Given::Imported)
            }
        }
    }

    fn named_in_the_file(&self, wanted: Wanted<'_>, scope: &[String]) -> Outside {
        let first = wanted.first();
        let absolute = first.is_empty();
        if absolute {
            return Outside::surely(Given::Imported);
        }
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let Meanings {
            container, value, ..
        } = self.meanings(scope, first, &query);
        let kinds = wanted.kinds();
        let meaning = match kinds {
            [_] => container,
            _ => container.or(value),
        };
        let prelude = meaning.guess.filter(|guess| !guess.opened);
        let prelude = prelude.map(|_| Outside::surely(Given::Guessed));
        match meaning.answer.known_as() {
            Some(found) => self.given_by_name(found.place),
            None => {
                let place = Located::Module(scope.to_vec());
                let given = self.given_by(place, first, kinds, &query);
                given.or(prelude.unwrap_or_default())
            }
        }
    }

    // DECISION: D105
    pub fn outside_names(&self, source: &Path, bare: &BareName) -> Vec<Vec<Vec<Outside>>> {
        let bases = self.bases(source).into_iter();
        let levels = bases.map(|base| {
            let scope = &[base, bare.scope.as_slice()].concat();
            self.outside(&Caller { source, scope }, bare)
        });
        levels.collect()
    }

    // DECISION: D105
    fn outside(&self, caller: &Caller<'_>, bare: &BareName) -> Vec<Vec<Outside>> {
        let scope = caller.scope;
        let query = Query::settled(Viewer::Module(scope.to_vec()));
        let mut levels = Vec::new();
        let made = self.made_in_its_text(caller, bare);
        if made {
            return levels;
        }
        let kinds = Kind::named_in(bare.namespace);
        for BlockNames { calls, lines } in &bare.blocks {
            let made = self.made_beside(caller, calls, bare);
            if made {
                return levels;
            }
            let lines = lines.iter().map(|line| {
                let opened = self.led_outside(scope, &line.named, kinds, &query);
                opened.under(&line.conditions)
            });
            levels.push(lines.collect());
        }
        let module = Located::Module(scope.to_vec());
        let last = (!bare.bound).then(|| self.given_by(module, &bare.name, kinds, &query));
        levels.extend(last.map(|last| vec![last]));
        levels
    }

    // DECISION: D105
    pub fn opens(&self, path: &str, kinds: &[Kind]) -> Outside {
        self.led_outside(&[], path, kinds, &Query::settled(Viewer::OtherCrate))
    }

    // DECISION: D105
    fn led_outside(&self, scope: &[String], path: &str, kinds: &[Kind], query: &Query) -> Outside {
        let (owner, name) = path.rsplit_once("::").unwrap_or(("", path));
        let owner = self.meanings(scope, owner, query).sought(PathEnd::Module);
        let Some(found) = owner.known_as() else {
            return Outside::default();
        };
        let varies = match &found.place {
            Located::Item(module) => self.varies(module, path),
            Located::Module(_) | Located::External(_) => false,
        };
        match varies {
            true => Outside::surely(Given::Declared),
            false => self.given_by(found.place, name, kinds, query),
        }
    }

    // DECISION: D105
    fn given_by(&self, place: Located, name: &str, kinds: &[Kind], query: &Query) -> Outside {
        match place {
            Located::External(origin) => {
                let origins = self.origins(format!("{origin}::{name}"));
                Outside::from_a_crate(origins, Opening::Wildcard)
            }
            Located::Item(_) => Outside::default(),
            Located::Module(module) => {
                let key = &key(&module, name);
                let given = kinds.iter().map(|kind| {
                    let binding = Binding {
                        module: &module,
                        name,
                        key,
                        kind: *kind,
                        round: 0,
                    };
                    self.brought_from_outside(binding, query)
                });
                given.reduce(Outside::or).unwrap_or_default()
            }
        }
    }

    pub(super) fn located(
        &self,
        wanted: Wanted<'_>,
        scope: &[String],
        asker: Asker<'_>,
    ) -> Result<Located> {
        let viewer = Viewer::Module(scope.to_vec());
        let skipped = self.own_line(wanted.path, scope);
        let meanings = self.meanings(scope, wanted.path, &Query { viewer, skipped });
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
                external: self.origins(path),
                ..Resolved::default()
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
            let answer = answer.map(|found| found.under(&route.conditions));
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
                    route.conditions = both_conditions(route.conditions, &found.conditions);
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
        let found = Found::at(Located::External(origin?));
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
            ..Resolved::default()
        })
    }
}

fn missing(module: &[String], name: &str) -> String {
    let name = [module, &[name.to_owned()]].concat().join("::");
    format!("unresolved Rust name {name}; imported, generated or lexical bindings require analysis")
}
