use super::condition_parts::{Condition, Given};
use crate::structural_lint::architecture::rust_semantics::{
    meaning::Place,
    syntax_reading::{applied_attributes, applies, attributes_of},
};
use cfg::CfgOptions;
use hir::Semantics;
use hir_def::ModuleId;
use ide_db::RootDatabase;
use std::{
    collections::{BTreeMap, BTreeSet},
    iter::successors,
};
use syntax::{
    AstNode, SyntaxNode,
    ast::{self, HasName},
};

const HANDS_OUT: &str = "macro_use";
const EXPORTS: &str = "macro_export";

type ModulePath = Vec<String>;

#[derive(Clone, Default)]
pub struct Standing {
    module: ModulePath,
    reach: ModulePath,
}

impl Standing {
    pub fn of(
        semantics: &Semantics<'_, RootDatabase>,
        build: &CfgOptions,
        module: ModuleId,
    ) -> Self {
        let db = semantics.db;
        let map = module.def_map(db);
        let around = successors(Some(module), |module| map[*module].parent);
        let mut around = Vec::from_iter(around);
        around.reverse();
        around.into_iter().fold(Self::default(), |outer, module| {
            let origin = &map[module].origin;
            let file = origin.file_id().map(|file| semantics.parse(file));
            let file = file.map(|file| file.syntax().clone());
            let line = origin.declaration().map(|line| line.to_node(db));
            let named = line.as_ref().and_then(HasName::name);
            let line = line.map(|line| line.syntax().clone());
            let nodes = Vec::from_iter(line.into_iter().chain(file));
            match named {
                Some(name) => outer.inside(&name, build, &nodes),
                None => outer,
            }
        })
    }

    pub fn inside(&self, name: &ast::Name, build: &CfgOptions, written: &[SyntaxNode]) -> Self {
        let name = name.text().to_string();
        let module = self.module.iter().cloned().chain([name]);
        let module = ModulePath::from_iter(module);
        let attributes = written.iter().flat_map(attributes_of);
        let reach = match applies(&applied_attributes(build, attributes), &[HANDS_OUT]) {
            true => self.reach.clone(),
            false => module.clone(),
        };
        Self { module, reach }
    }

    pub fn reach(&self, applied: &[ast::Meta]) -> ModulePath {
        match applies(applied, &[EXPORTS]) {
            true => ModulePath::new(),
            false => self.reach.clone(),
        }
    }
}

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct Definition {
    pub when: Given,
    pub otherwise: Condition,
}

#[derive(Clone, Default, PartialEq, Eq)]
pub(super) struct KnownMacros<'a> {
    written: BTreeMap<Place<'a>, BTreeSet<Given>>,
    defined: BTreeMap<String, BTreeMap<ModulePath, BTreeSet<Definition>>>,
    taken: BTreeSet<String>,
}

impl<'a> KnownMacros<'a> {
    pub fn define_at(&mut self, place: Place<'a>, when: Given) {
        let conditional = !when.conditions().is_empty();
        if conditional {
            self.written.entry(place).or_default().insert(when);
        }
    }

    pub fn of_the_definition(&self, place: Place<'a>, build: &CfgOptions) -> Given {
        let ways = self.written.get(&place).into_iter().flatten();
        let ways = ways.filter(|given| given.holds_in(build));
        let fullest = ways.max_by_key(|given| given.conditions().len());
        fullest.cloned().unwrap_or_default()
    }

    pub fn define(&mut self, name: String, reach: ModulePath, when: Given) {
        let conditional = !when.conditions().is_empty();
        if conditional {
            let reaching = self.defined.entry(name).or_default();
            let definitions = reaching.entry(reach).or_default();
            let otherwise = when.opposite();
            definitions.insert(Definition { when, otherwise });
        }
    }

    pub fn take(&mut self, name: String) {
        self.taken.insert(name);
    }

    pub fn reaching(&self, name: &str, standing: &Standing) -> impl Iterator<Item = &Definition> {
        let anywhere = self.taken.contains(name);
        let defined = self.defined.get(name).into_iter().flatten();
        let reaching = defined.filter(move |(reach, _)| {
            let around = standing.module.starts_with(reach);
            anywhere || around
        });
        reaching.flat_map(|(_, definitions)| definitions)
    }

    pub fn add(&mut self, other: &Self) {
        let Self {
            written,
            defined,
            taken,
        } = other;
        for (place, ways) in written {
            let known = self.written.entry(*place).or_default();
            known.extend(ways.iter().cloned());
        }
        for (name, reaching) in defined {
            let known = self.defined.entry(name.clone()).or_default();
            for (reach, definitions) in reaching {
                let known = known.entry(reach.clone()).or_default();
                known.extend(definitions.iter().cloned());
            }
        }
        self.taken.extend(taken.iter().cloned());
    }
}
