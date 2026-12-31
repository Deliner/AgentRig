use super::{
    answer::{Answer, Found, OpenedName, Sure, Way},
    import_line::LinePlace,
    module_file::{Route, macro_file, module_file},
    module_lines::ModuleLines,
    outside_path::{
        certainty, entered_crate, is_outside, module_path, opened_path, outside_path,
        own_procedure, shown,
    },
    question::{Question, Start, is_one_word},
    seen_name::{SeenName, Stand, Wanted},
    steps::Steps,
    unseen_names::{Asked, Brought, UnseenNames, from_used_crates, is_a_macro_of_a_text, scopes},
};
use crate::structural_lint::architecture::rust_semantics::crate_database::STANDARD;
use base_db::EditionedFileId;
use hir_def::{HasModule, MacroId, ModuleDefId, ModuleId, per_ns::Namespace};
use hir_expand::mod_path::PathKind;
use ide_db::RootDatabase;
use std::{collections::BTreeSet, iter::once};

enum Next {
    Into(ModuleId),
    Done(Answer),
}

struct Facade<'s, 'd> {
    stand: Stand<'s, 'd>,
    module: ModuleId,
}

impl<'s, 'd> Facade<'s, 'd> {
    fn left(db: &RootDatabase, stand: Stand<'s, 'd>, inner: ModuleId) -> Option<Self> {
        let module = stand.module?;
        let leaves = module.krate(db) != inner.krate(db) && !is_outside(db, module.krate(db));
        leaves.then_some(Self { stand, module })
    }
}

pub struct Following<'l, 'd> {
    pub(super) db: &'d RootDatabase,
    pub(super) lines: &'l mut ModuleLines,
    pub(super) own: Option<EditionedFileId>,
    pub(super) steps: Steps,
    pub(super) lacking: BTreeSet<Vec<String>>,
    pub(super) passed_over: &'l [LinePlace],
    pub(super) heard: Vec<LinePlace>,
    pub(super) openings: Openings,
}

pub(super) enum Openings {
    Followed,
    AsListed,
}

#[derive(Clone, Copy)]
pub enum OwnFile {
    OfTheModule,
    Written(EditionedFileId),
}

pub struct Followed {
    pub answer: Answer,
    pub lacking: BTreeSet<Vec<String>>,
    pub rivals_of: Vec<LinePlace>,
}

pub enum Told {
    Nothing,
    Unsurely,
    Item(ModuleDefId),
}

impl<'l, 'd> Following<'l, 'd> {
    pub fn new(db: &'d RootDatabase, asking: ModuleId, lines: &'l mut ModuleLines) -> Self {
        Self {
            db,
            lines,
            own: module_file(db, asking),
            steps: Steps::default(),
            lacking: BTreeSet::new(),
            passed_over: &[],
            heard: Vec::new(),
            openings: Openings::Followed,
        }
    }

    pub fn written_in(self, own: OwnFile) -> Self {
        let own = match own {
            OwnFile::OfTheModule => self.own,
            OwnFile::Written(file) => Some(file),
        };
        Self { own, ..self }
    }

    pub(super) fn with_listed_openings(self) -> Self {
        Self {
            openings: Openings::AsListed,
            ..self
        }
    }

    pub fn without(self, passed_over: &'l [LinePlace]) -> Self {
        Self {
            passed_over,
            ..self
        }
    }

    pub fn ended(mut self, question: &Question<'_, '_>) -> Followed {
        let answer = self.follow(question);
        Followed {
            answer,
            lacking: self.lacking,
            rivals_of: self.heard,
        }
    }

    pub fn definition(self, question: &Question<'_, '_>) -> Option<ModuleDefId> {
        match self.told(question) {
            Told::Item(item) => Some(item),
            Told::Nothing | Told::Unsurely => None,
        }
    }

    pub fn told(self, question: &Question<'_, '_>) -> Told {
        let Followed { answer, .. } = self.ended(question);
        let certain = answer.sure < Sure::Likely;
        match (answer.is_missing(), answer.definition) {
            (true, _) => Told::Nothing,
            (false, Some(item)) if certain => Told::Item(item),
            (false, _) => Told::Unsurely,
        }
    }

    pub(super) fn follow(&mut self, question: &Question<'_, '_>) -> Answer {
        let answer = self.followed(question);
        let primitive = answer.is_missing() && question.names_a_primitive();
        match primitive {
            true => Answer::of(Found::InPlace, Sure::Own),
            false => answer,
        }
    }

    fn followed(&mut self, question: &Question<'_, '_>) -> Answer {
        match question.start(self.db) {
            Start::Nowhere => Answer::missing(),
            Start::AnyName if question.names_local(self.db) => {
                Answer::of(Found::InPlace, Sure::Own)
            }
            Start::AnyName => self.along(question, None),
            Start::Module(module) => self.along(question, Some(module)),
        }
    }

    fn along(&mut self, question: &Question<'_, '_>, mut module: Option<ModuleId>) -> Answer {
        let db = self.db;
        let mut left = None;
        let mut owner = None;
        let mut facades = Vec::new();
        let mut names = question.path.segments();
        while let Some((name, rest)) = names.split_first() {
            let space = match rest {
                [] => question.space,
                [_, ..] => Namespace::Types,
            };
            let stand = Stand {
                question,
                module,
                wanted: Wanted { name, rest, space },
                left,
            };
            match self.next(stand) {
                Next::Done(mut answer) => {
                    answer.owner = owner.or(answer.owner);
                    return self.by_the_facades(facades, answer);
                }
                Next::Into(inner) => {
                    let outside = is_outside(db, inner.krate(db));
                    left = left.or(outside.then_some(rest.len()));
                    owner = owner.or_else(|| entered_crate(db, inner));
                    facades.extend(Facade::left(db, stand, inner));
                    module = Some(inner);
                    names = rest;
                }
            }
        }
        module.map_or_else(Answer::missing, |module| {
            let mut whole = self.whole(question, module);
            (whole.left, whole.owner) = (left, owner);
            self.by_the_facades(facades, whole)
        })
    }

    fn by_the_facades(&self, facades: Vec<Facade<'_, '_>>, given: Answer) -> Answer {
        let facades = facades.into_iter();
        facades.fold(given, |given, Facade { stand, module }| {
            self.by_its_facade(stand, module, given)
        })
    }

    fn whole(&self, question: &Question<'_, '_>, module: ModuleId) -> Answer {
        let db = self.db;
        let outside = outside_path(db, question.judge(), module.into(), &[]);
        Answer {
            outside: outside.into_iter().collect(),
            definition: Some(module.into()),
            ..Answer::of(Found::From(module), certainty(db, module.into()))
        }
    }

    fn next(&mut self, stand: Stand<'_, '_>) -> Next {
        let db = self.db;
        let Some(seen) = stand.seen(db, self.lines) else {
            return Next::Done(self.missing(stand));
        };
        if let Some(hiding) = self.hiding(stand, &seen) {
            return Next::Done(hiding);
        }
        let open = seen.is_open_to(db, stand.asking());
        let SeenName {
            definition, line, ..
        } = seen;
        Next::Done(match (line, open, definition) {
            (Some(line), true, _) => {
                let given = self.through(stand, &line);
                let given = self.by_its_facade(stand, line.module(), given);
                let names_itself = given.is_missing() && stand.is_of_the_line(&line);
                let known = names_itself && stand.names_a_prelude(db, definition);
                match (known, definition, stand.wanted.rest) {
                    (true, ModuleDefId::ModuleId(_), [_, ..]) | (false, ..) => given,
                    (true, ..) => self.item(stand, definition),
                }
            }
            (Some(line), false, _) => self.past(stand, &line),
            (None, false, _) if stand.declares(db, definition) => Answer::missing(),
            (None, false, _) => self.missing(stand),
            (None, true, ModuleDefId::ModuleId(inner)) => return Next::Into(inner),
            (None, true, _) if stand.asks_a_closed_variant(db, definition) => Answer::missing(),
            (None, true, _) => self.item(stand, definition),
        })
    }

    fn by_its_facade(&self, stand: Stand<'_, '_>, facade: ModuleId, given: Answer) -> Answer {
        let Wanted { name, rest, .. } = stand.wanted;
        let krate = facade.krate(self.db);
        let is_another = krate != stand.question.judge();
        let is_known = given.definition.is_some() || !given.outside.is_empty();
        let counts = is_another && is_known;
        let names = once(name).chain(rest).cloned();
        let opened = counts.then(|| opened_path(self.db, facade, names));
        let Some(opened) = opened.flatten() else {
            return given;
        };
        let mut given = given;
        let left = rest.len();
        given.opened.insert(opened, OpenedName { named: 0, left });
        given
    }

    fn item(&self, stand: Stand<'_, '_>, definition: ModuleDefId) -> Answer {
        let db = self.db;
        let asking = stand.question.resolver.module();
        let around = stand.module.or_else(|| definition.module(db));
        let found = match (definition, stand.module) {
            (ModuleDefId::MacroId(called), None) => Found::Written(macro_file(db, called)),
            (ModuleDefId::MacroId(called @ MacroId::MacroRulesId(_)), Some(_)) => {
                let declaring = called.module(db);
                Found::From(Route { declaring, asking }.entered(db))
            }
            _ => around.map_or(Found::InPlace, Found::From),
        };
        let outside = outside_path(db, stand.question.judge(), definition, stand.wanted.rest);
        let declaring = definition.module(db);
        let foreign = declaring.is_some_and(|module| is_outside(db, module.krate(db)));
        Answer {
            left: stand.left(),
            outside: outside.into_iter().collect(),
            procedures: own_procedure(db, definition).into_iter().collect(),
            definition: Some(definition),
            way: match stand.module.is_none() && foreign {
                true => Way::Prelude,
                false => Way::Name,
            },
            ..Answer::of(found, certainty(db, definition))
        }
    }

    pub(super) fn missing(&mut self, stand: Stand<'_, '_>) -> Answer {
        let db = self.db;
        let question = stand.question;
        let foreign = stand
            .module
            .and_then(|module| Some((module, module_path(db, module)?)));
        if let Some((module, path)) = foreign {
            return self.outside(stand, module, path);
        }
        let modules = match (stand.module, question.path.kind) {
            (Some(module), _) => vec![module],
            (None, PathKind::Plain) => scopes(db, question.resolver.module()),
            (None, _) => Vec::new(),
        };
        if let Some(given) = self.given_around(stand, &modules) {
            return given;
        }
        match standard(stand) {
            Some(standard) => standard,
            None if stand.module.is_none() && stays_silent(question) => Answer::missing(),
            None => self.brought(stand, modules),
        }
    }

    fn given_around(&mut self, stand: Stand<'_, '_>, modules: &[ModuleId]) -> Option<Answer> {
        let mut doubtful = None;
        for module in modules {
            if let Some(given) = self.given(stand, *module) {
                let gives_way = given.gives_way;
                let given = self.by_its_facade(stand, *module, given);
                if gives_way {
                    doubtful.get_or_insert(given);
                    continue;
                }
                return Some(given);
            }
            let closed = self.closes_further(stand, *module);
            if closed {
                return doubtful.or_else(|| Some(Answer::missing()));
            }
        }
        doubtful
    }

    fn outside(&mut self, stand: Stand<'_, '_>, module: ModuleId, mut path: Vec<String>) -> Answer {
        let Wanted { name, rest, .. } = stand.wanted;
        path.extend([name].into_iter().chain(rest).cloned().map(shown));
        let in_a_line = stand.question.line.is_some();
        let (sure, proven) = match certainty(self.db, module.into()) {
            Sure::Own => (Sure::Own, false),
            Sure::Outside => (Sure::Outside, in_a_line),
            Sure::Likely | Sure::Supposed => (Sure::Supposed, false),
        };
        if proven {
            self.lacking.insert(path.clone());
        }
        Answer {
            left: stand.left(),
            outside: BTreeSet::from([path]),
            ..Answer::of(Found::From(module), sure)
        }
    }

    fn brought(&mut self, stand: Stand<'_, '_>, modules: Vec<ModuleId>) -> Answer {
        let Wanted { name, rest, space } = stand.wanted;
        let asking = stand.asking();
        let asked = modules.into_iter().map(|module| Asked {
            module,
            asking,
            name: name.clone(),
            space,
        });
        let here = stand.module.map_or(Found::InPlace, Found::From);
        let supposed = Answer {
            left: stand.left(),
            ..Answer::of(here, Sure::Supposed)
        };
        let bare = Asked {
            module: stand.module.unwrap_or(stand.question.resolver.module()),
            asking,
            name: name.clone(),
            space,
        };
        let brought = match UnseenNames::brought(self.db, self.lines, asked) {
            Brought::Nothing if is_a_macro_of_a_text(self.db, self.lines, &bare) => {
                Brought::ByAMacro
            }
            Brought::Nothing if stand.module.is_none() => from_used_crates(self.db, &bare),
            brought @ (Brought::Nothing | Brought::ByAMacro | Brought::FromOutside(_)) => brought,
        };
        match brought {
            Brought::Nothing => Answer::missing(),
            Brought::ByAMacro => supposed,
            Brought::FromOutside(mut path) => {
                path.extend(rest.iter().cloned().map(shown));
                self.lacking.insert(path.clone());
                Answer {
                    outside: BTreeSet::from([path]),
                    ..supposed
                }
            }
        }
    }

    pub fn is_own(&self, module: ModuleId) -> bool {
        module_file(self.db, module) == self.own
    }
}

pub(super) fn around(db: &RootDatabase, definition: ModuleDefId) -> Option<ModuleId> {
    match definition {
        ModuleDefId::ModuleId(module) => module.def_map(db)[module].parent,
        ModuleDefId::FunctionId(_)
        | ModuleDefId::AdtId(_)
        | ModuleDefId::EnumVariantId(_)
        | ModuleDefId::ConstId(_)
        | ModuleDefId::StaticId(_)
        | ModuleDefId::TraitId(_)
        | ModuleDefId::TypeAliasId(_)
        | ModuleDefId::BuiltinType(_)
        | ModuleDefId::MacroId(_) => definition.module(db),
    }
}

fn standard(stand: Stand<'_, '_>) -> Option<Answer> {
    let Wanted { name, rest, space } = stand.wanted;
    let leads = match space {
        Namespace::Types => stand.module.is_none(),
        Namespace::Values | Namespace::Macros => false,
    };
    let named = leads && name.as_str() == STANDARD;
    let path = once(name).chain(rest).cloned().map(shown);
    named.then(|| Answer {
        left: stand.left(),
        owner: Some(STANDARD.to_owned()),
        outside: BTreeSet::from([path.collect()]),
        ..Answer::of(Found::InPlace, Sure::Outside)
    })
}

pub(super) fn stays_silent(question: &Question<'_, '_>) -> bool {
    match (question.space, question.line) {
        (Namespace::Types | Namespace::Values, None) => is_one_word(&question.path),
        (Namespace::Macros, _) | (_, Some(_)) => false,
    }
}
