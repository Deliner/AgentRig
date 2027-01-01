use super::dependencies::{Dependencies, Sources, incomplete};
use super::disallowed::{Named, Policy, Rules};
use super::read_sources::RustTexts;
use crate::structural_lint::architecture::contract_rules::{Dependency, Relation};
use crate::structural_lint::architecture::rust_semantics::{
    Embedded, Link, Meaning, Outside, Place, Project, TestCode, WHOLE_FILE, is_language, understand,
};
use crate::structural_lint::rule_identities::Settings;
use crate::system_access::fs_with_context as fs;
use anyhow::{Result, ensure};
use std::{
    collections::BTreeSet,
    iter::once,
    path::{Path, PathBuf},
};

pub(super) struct RustProject<'a> {
    pub asked: Sources<'a>,
    pub read: &'a RustTexts,
    pub settings: &'a Settings,
    pub rules: Rules<'a>,
}

struct Known<'a> {
    named: BTreeSet<String>,
    roots: Vec<PathBuf>,
    absent: Vec<&'a PathBuf>,
}

impl<'a> Known<'a> {
    fn of(settings: &'a Settings, read: &RustTexts) -> Self {
        let mut known = Self {
            named: Policy::paths(&settings.disallowed),
            roots: Vec::new(),
            absent: Vec::new(),
        };
        for root in &settings.rust_roots {
            match read.texts.contains_key(root) {
                true => known.roots.push(root.clone()),
                false => known.absent.push(root),
            }
        }
        known
    }
}

impl RustProject<'_> {
    // DECISION: D304
    pub fn measure<T>(&self, told: impl FnOnce(&Meaning<'_>, Dependencies) -> T) -> Result<T> {
        let known = Known::of(self.settings, self.read);
        let tests = self.read.sources.iter();
        let tests = tests.map(|(path, source)| {
            let ranges = match self.rules.test_code.is_match(path) {
                true => Vec::from_iter(once(WHOLE_FILE)),
                false => source.facts.test_code.clone(),
            };
            (path.clone(), ranges)
        });
        let test_code = TestCode::from_iter(tests);
        let meaning = understand(Project {
            texts: &self.read.texts,
            roots: &known.roots,
            crates: &self.settings.rust_crates,
            external: &self.settings.external.rust,
            named: &known.named,
            test_code: &test_code,
        })?;
        let mut dependencies = self.dependencies(&meaning);
        for root in known.absent {
            let reason = "the crate root is absent from source inventory";
            dependencies
                .incomplete
                .insert(incomplete(root, None, reason));
        }
        Ok(told(&meaning, dependencies))
    }

    fn dependencies(&self, meaning: &Meaning<'_>) -> Dependencies {
        let mut found = Dependencies::default();
        let local = self.settings.rust_crates.keys().cloned();
        found.used.rust.extend(local);
        self.links(&meaning.uses, Relation::Use, &mut found);
        self.links(&meaning.declarations, Relation::Declaration, &mut found);
        for embedded in meaning.embedded.iter().filter(|it| self.asks(&it.place)) {
            let Embedded { place, path } = embedded;
            match self.resource(path) {
                Ok(()) => found.edges.push(self.edge(*place, path, Relation::Use)),
                Err(error) => {
                    let gap = incomplete(place.file, Some(place.line), error);
                    found.incomplete.insert(gap);
                }
            }
        }
        for named in meaning.outside.iter().filter(|it| self.asks(&it.place)) {
            self.outside(named, &mut found);
        }
        for gap in meaning.gaps.iter().filter(|it| self.asks(&it.place)) {
            let gap = incomplete(gap.place.file, Some(gap.place.line), &gap.text);
            found.incomplete.insert(gap);
        }
        self.of_each_file(meaning, &mut found);
        found
    }

    fn outside(&self, named: &Outside<'_>, found: &mut Dependencies) {
        let place = named.place;
        let names = named.names.iter();
        let crates = names
            .clone()
            .filter_map(|name| name.text.split("::").next());
        found.used.rust.extend(crates.map(str::to_owned));
        let owner = named.owner.as_deref();
        let declared = |owner: &str| self.settings.external.rust.iter().any(|name| name == owner);
        if let Some(owner) = owner.filter(|owner| is_language(owner) && !declared(owner)) {
            let reason = format!("undeclared external Rust crate {owner}");
            let gap = incomplete(place.file, Some(place.line), reason);
            found.incomplete.insert(gap);
        }
        // DECISION: D105
        let names = Vec::from_iter(names.map(|name| Named::Rust {
            owner,
            path: &name.text,
            told_before: &name.told_before,
        }));
        let banned = self.rules.policy.check(place.file, place.line, &names);
        found.violations.extend(banned);
    }

    fn of_each_file(&self, meaning: &Meaning<'_>, found: &mut Dependencies) {
        let sources = self.read.sources.iter();
        for (path, source) in sources.filter(|(path, _)| self.asked.scope.contains(*path)) {
            let calls = &source.facts.propagated_calls;
            found
                .violations
                .extend(self.rules.policy.methods(path, calls));
            found.incomplete.extend(source.malformed.clone());
            let read = meaning.read.contains(path.as_path());
            let unknown = source.facts.names_others && !read;
            if unknown {
                let reason = "source has no successfully analyzed Rust crate root";
                found.incomplete.insert(incomplete(path, None, reason));
            }
        }
    }

    fn links(&self, links: &BTreeSet<Link<'_>>, relation: Relation, found: &mut Dependencies) {
        let links = links.iter().filter(|link| self.asks(&link.place));
        let edges = links.map(|link| self.edge(link.place, link.target, relation));
        found.edges.extend(edges);
    }

    fn asks(&self, place: &Place<'_>) -> bool {
        self.asked.scope.contains(place.file)
    }

    // DECISION: D146
    fn edge(&self, place: Place<'_>, target: &Path, relation: Relation) -> Dependency {
        let mut tests = self.read.sources[place.file].facts.test_code.iter();
        let in_a_test = tests.any(|range| range.contains(&place.offset));
        Dependency {
            source: place.file.into(),
            target: target.into(),
            line: place.line,
            relation,
            test: in_a_test || self.rules.test_code.is_match(place.file),
        }
    }

    fn resource(&self, path: &Path) -> Result<()> {
        let shown = path.display();
        let known = self.asked.files.contains(path);
        ensure!(
            known,
            "embedded resource is absent from source inventory: {shown}"
        );
        let real = fs::canonicalize(self.asked.root.join(path))?;
        let inside = real.starts_with(self.asked.root);
        ensure!(inside, "dependency target escapes project root: {shown}");
        Ok(())
    }
}
