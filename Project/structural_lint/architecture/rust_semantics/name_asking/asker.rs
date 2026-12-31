use super::{
    asked_names::{Given, Reply, Source, WhenMissing, Written},
    hearing::{Heard, Hearing},
    import_meanings::{Passed, Used, WrittenLine},
    records::{Arm, OfAnArm, Records},
    scopes::Scopes,
    unlisted_items::unlisted,
};
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::Sources,
    meaning::{Link, Noted, Outside, Place},
    name_resolution::{
        Bound, FirstName, Followed, Following, Found, ImportLine, LinePlace, ModuleLines, OwnFile,
        Question, Sure, Taken, Told, UsedName, Way, asks_the_caller, bounds, first_name,
        is_one_word, line_by_a_crate, module_file, written_context,
    },
    syntax_reading::Opens,
};
use base_db::EditionedFileId;
use hir::{HirFileId, InFile, Semantics};
use hir_def::{
    ModuleDefId, ModuleId,
    expr_store::HygieneId,
    per_ns::Namespace,
    resolver::{HasResolver, Resolver},
};
use hir_expand::mod_path::{ModPath, PathKind};
use ide_db::RootDatabase;
use std::{
    collections::HashSet,
    iter::{once, successors},
    mem::{replace, take},
    path::Path,
    rc::Rc,
};
use syntax::{SyntaxKind, SyntaxNode, SyntaxToken, TextRange};

pub struct Asker<'d, 'a> {
    db: &'d RootDatabase,
    semantics: Semantics<'d, RootDatabase>,
    scopes: Scopes<'d>,
    module_lines: ModuleLines,
    sources: Sources<'d, 'a>,
    records: Records<'a>,
}

impl<'d, 'a> Asker<'d, 'a> {
    pub fn new(sources: &Sources<'d, 'a>) -> Self {
        let db = sources.database;
        Self {
            db,
            semantics: Semantics::new(db),
            scopes: Scopes::new(db),
            module_lines: ModuleLines::default(),
            sources: *sources,
            records: Records::default(),
        }
    }

    pub fn semantics(&self) -> &Semantics<'d, RootDatabase> {
        &self.semantics
    }

    pub fn records(&mut self) -> &mut Records<'a> {
        &mut self.records
    }

    pub fn into_records(self) -> Records<'a> {
        self.records
    }

    pub fn file(&self, file: EditionedFileId) -> Option<&'a Path> {
        self.sources.file(file)
    }

    pub fn place(&self, file: HirFileId, range: TextRange) -> Option<Place<'a>> {
        self.sources.place(file, range)
    }

    pub fn call_place(&self, file: HirFileId) -> Option<Place<'a>> {
        self.sources.call_place(file)
    }

    pub fn arm(&self, rules: InFile<&SyntaxNode>, index: usize) -> Option<Arm<'a>> {
        let rules = self.place(rules.file_id, rules.value.text_range())?;
        Some(Arm { rules, index })
    }

    pub fn set_apart(&mut self) -> Records<'a> {
        take(&mut self.records)
    }

    pub fn of_the_arm(&mut self, arm: Arm<'a>, before: Records<'a>) {
        let told = replace(&mut self.records, before);
        self.records.uncalled.push(OfAnArm { arm, told });
    }

    pub fn note(&mut self, place: Place<'a>, text: String) {
        self.records.gap(Noted { place, text });
    }

    pub fn tell(&mut self, written: &Written<'_>, missing: WhenMissing) {
        let reply = self.ask(written);
        self.conclude(written, reply, missing);
    }

    pub fn conclude(&mut self, written: &Written<'_>, reply: Reply<'a>, missing: WhenMissing) {
        let Some(place) = self.place(written.file, written.range) else {
            return;
        };
        let expanded = written.file.macro_file().is_some();
        if expanded {
            self.expanded(written);
        }
        let text = written.path.display_verbatim(self.db).to_string();
        let asked = Noted { place, text };
        match reply {
            Reply::Missing => match missing {
                WhenMissing::Report => {
                    let line = written.line.map(|_| asked.clone());
                    self.records.missed_lines.extend(line);
                    self.records.missed.insert(asked);
                }
                WhenMissing::StaySilent => {}
            },
            Reply::Found(sources) => {
                self.records.found.insert(asked);
                for Source { place, file, .. } in sources {
                    self.records.uses(Link {
                        place,
                        target: file,
                    });
                }
            }
        }
    }

    fn expanded(&mut self, written: &Written<'_>) {
        let line = written.line.map(|line| line.range);
        for range in once(written.range).chain(line) {
            let mut around = written.node.ancestors();
            let around = around.find(|node| node.text_range().contains_range(range));
            let first = around.and_then(|node| node.token_at_offset(range.start()).right_biased());
            let mut words = successors(first, SyntaxToken::next_token);
            let word = words.find(|word| {
                let colon = matches!(word.kind(), SyntaxKind::COLON | SyntaxKind::COLON2);
                !colon && !word.kind().is_trivia()
            });
            let place = word.and_then(|word| self.place(written.file, word.text_range()));
            self.records.expanded.extend(place);
        }
    }

    pub fn foreign(&mut self, written: &Written<'_>) -> Option<String> {
        let resolver = self.resolver(written)?;
        let question = Question {
            resolver: &resolver,
            path: written.path.clone(),
            space: Namespace::Macros,
            hygiene: self.hygiene(written),
            line: None,
            last_writers: &[],
            judge: None,
        };
        let own = written.own_file(&self.sources);
        let mut heard = self.answers(&question, own);
        let lacking = heard.iter_mut().flat_map(|heard| take(&mut heard.lacking));
        self.records.lacking.extend(lacking);
        let mut paths = heard.into_iter().flat_map(|heard| heard.answer.outside);
        let path = paths.next()?;
        Some(path.join("::"))
    }

    fn hygiene(&self, written: &Written<'_>) -> HygieneId {
        let context = written_context(self.db, written.file, written.range);
        HygieneId::new(context.opaque_and_semiopaque(self.db))
    }

    pub fn resolver(&mut self, written: &Written<'_>) -> Option<Resolver<'d>> {
        let node = InFile::new(written.file, written.node);
        self.scopes.resolver(&self.semantics, node)
    }

    pub fn given_to(&mut self, given: &Given<'_>) -> Told {
        let Given {
            reader,
            module,
            name,
            space,
        } = given;
        let question = Question {
            resolver: &module.resolver(self.db),
            path: ModPath::from_segments(PathKind::SELF, [(*name).clone()]),
            space: *space,
            hygiene: HygieneId::ROOT,
            line: None,
            last_writers: &[*reader],
            judge: None,
        };
        let following = Following::new(self.db, *module, &mut self.module_lines);
        following.told(&question)
    }

    pub fn unlisted(&mut self, module: ModuleId) -> HashSet<ModuleDefId> {
        unlisted(self.db, module, &mut self.module_lines)
    }

    pub fn ask(&mut self, written: &Written<'_>) -> Reply<'a> {
        let hearing = self.hear(written);
        self.reply(written, hearing)
    }

    pub fn reply(&mut self, written: &Written<'_>, hearing: Hearing) -> Reply<'a> {
        let certain = hearing.is_certain();
        let missing = hearing.is_missing();
        let (held, doubtful): (Vec<_>, Vec<_>) = hearing
            .0
            .into_iter()
            .partition(|heard| !certain || heard.is_certain());
        let own = held.iter().any(Heard::is_own);
        let mut sources = Vec::new();
        for heard in held {
            sources.extend(self.source(written, &heard));
            self.record(written, heard);
        }
        let caller = written.file.original_file_respecting_includes(self.db);
        let caller = self.file(caller);
        let at_home = sources.iter().all(|source| Some(source.file) == caller);
        let stays_at_home = own && at_home;
        let offered = written.line.is_some() && !stays_at_home;
        if offered {
            sources.extend(
                doubtful
                    .iter()
                    .filter_map(|heard| self.source(written, heard)),
            );
        }
        match missing {
            true => Reply::Missing,
            false => Reply::Found(sources),
        }
    }

    pub fn hear(&mut self, written: &Written<'_>) -> Hearing {
        let Some(resolver) = self.resolver(written) else {
            return Hearing(Vec::new());
        };
        let mut question = Question {
            resolver: &resolver,
            path: written.path.clone(),
            space: Namespace::Types,
            hygiene: self.hygiene(written),
            line: written.line,
            last_writers: &[],
            judge: None,
        };
        let own = written.own_file(&self.sources);
        let mut heard = Vec::new();
        for space in written.spaces {
            question.space = *space;
            heard.extend(self.answers(&question, own));
        }
        let mut in_code = written.spaces.iter().rev().filter(|space| match space {
            Namespace::Types | Namespace::Values => true,
            Namespace::Macros => false,
        });
        if let Some(space) = in_code.next() {
            question.space = *space;
            heard.extend(self.answers_by_bounds(&question, own));
        }
        let in_code = written.line.is_none() && written.asks_only_for_types();
        let may_be_a_value = in_code && heard.iter().all(Heard::is_missing);
        if may_be_a_value {
            question.space = Namespace::Values;
            heard.extend(self.answers(&question, own));
        }
        let guesses_yield = written.line.is_none() && heard.iter().any(Heard::is_told);
        if guesses_yield {
            heard.retain(|heard| !heard.is_a_guess());
        }
        Hearing(heard)
    }

    fn answers_by_bounds(&mut self, question: &Question<'_, '_>, own: OwnFile) -> Vec<Heard> {
        let below = question.path.segments().len().saturating_sub(1);
        let mut heard = Vec::new();
        for bound in bounds(self.db, question, &mut self.module_lines) {
            let taken = self.taken_at(question, own, &bound.taken);
            let mut given = self.answers_of(question, own, bound);
            for Heard { answer, .. } in &mut given {
                let bound = answer.outside_length().saturating_sub(below);
                answer.named = answer.named.max(bound);
                for (path, opened) in &mut answer.opened {
                    opened.named = path.len().saturating_sub(below).max(opened.named);
                }
                if let Some(taken) = taken {
                    answer.take_at(taken);
                }
            }
            heard.extend(given);
        }
        heard
    }

    fn taken_at(
        &mut self,
        question: &Question<'_, '_>,
        own: OwnFile,
        taken: &Taken,
    ) -> Option<Found> {
        match taken {
            Taken::Here => None,
            Taken::Unsurely => Some(Found::InPlace),
            Taken::By(taker) => {
                let mut takers = self
                    .answers_of(question, own, Bound::clone(taker))
                    .into_iter();
                let taker = takers.find(|heard| !heard.is_missing());
                taker.map(|heard| heard.answer.found)
            }
        }
    }

    fn answers_of(
        &mut self,
        question: &Question<'_, '_>,
        own: OwnFile,
        bound: Bound,
    ) -> Vec<Heard> {
        self.answers(
            &Question {
                resolver: &bound.owner.resolver(self.db),
                path: bound.path,
                hygiene: HygieneId::ROOT,
                judge: Some(question.judge()),
                ..*question
            },
            own,
        )
    }

    fn answers(&mut self, question: &Question<'_, '_>, own: OwnFile) -> Vec<Heard> {
        let asking = question.resolver.module();
        let mut all = Vec::new();
        let mut passed_over = Vec::new();
        loop {
            let following = Following::new(self.db, asking, &mut self.module_lines);
            let Followed {
                answer,
                lacking,
                rivals_of,
            } = following
                .without(&passed_over)
                .written_in(own)
                .ended(question);
            all.push(Heard {
                space: question.space,
                answer,
                lacking,
            });
            let has_no_rivals = rivals_of.is_empty();
            if has_no_rivals {
                return all;
            }
            passed_over.extend(rivals_of);
        }
    }

    fn record(&mut self, written: &Written<'_>, heard: Heard) {
        let names = heard.outside_names();
        let Heard {
            answer, lacking, ..
        } = heard;
        self.records.lacking.extend(lacking);
        let Some(place) = self.place(written.file, written.range) else {
            return;
        };
        let guessed = answer.sure >= Sure::Likely && !answer.lines.is_empty();
        if guessed {
            self.records.lacking.extend(answer.outside.iter().cloned());
        }
        let outside = (!names.is_empty()).then_some(Outside {
            place,
            owner: answer.owner,
            names,
        });
        match answer.way {
            Way::Name => self.records.meaning.outside.extend(outside),
            Way::Wildcard => self.records.wildcards.extend(outside),
            Way::Prelude => self.records.prelude.extend(outside),
        }
        self.pass(written, place, answer.lines);
        let in_line = written.line.is_some();
        if in_line {
            return;
        }
        for name in answer.procedures {
            let text = format!("local crate macro expansion is not analyzed: {name}");
            self.note(place, text);
        }
    }

    fn pass(&mut self, written: &Written<'_>, place: Place<'a>, lines: Vec<UsedName>) {
        let asking = self.resolver(written).map(|resolver| resolver.module());
        let around = successors(asking, |module| module.containing_module(self.db));
        let around = Vec::from_iter(around);
        let hands_on = written.line.is_some() && !written.asks_only_for_types();
        let used = lines.into_iter().filter(|used| {
            let takes = !hands_on || used.names_behind > 0;
            takes && around.contains(&used.module)
        });
        for used in used {
            let UsedName {
                line, words, space, ..
            } = used;
            if let Some(place_of_the_line) = self.place(line.file, line.range) {
                let line = WrittenLine {
                    place: place_of_the_line,
                    words,
                    call: self.call_place(line.file),
                };
                let passed = Passed { line, space };
                self.records.imports.pass(Used { passed, at: place });
            }
        }
    }

    pub fn sources(
        &mut self,
        written: &Written<'_>,
        heard: Vec<Hearing>,
        opens: Opens,
    ) -> Vec<Source<'a>> {
        let mut sources = Vec::new();
        for hearing in heard {
            match opens {
                Opens::Everything => sources.extend(self.opened(written, &hearing)),
                Opens::NamedItems => {}
            }
            if let Reply::Found(found) = self.reply(written, hearing) {
                sources.extend(found);
            }
        }
        sources
    }

    fn opened(&mut self, written: &Written<'_>, hearing: &Hearing) -> Vec<Source<'a>> {
        self.learn_opened(written);
        let heard = hearing.0.iter();
        heard
            .filter_map(|heard| self.source_of(written, heard))
            .collect()
    }

    fn source(&mut self, written: &Written<'_>, heard: &Heard) -> Option<Source<'a>> {
        let given_here = is_one_word(&written.path) && written.line.is_none();
        match heard.answer.found {
            Found::From(_) if given_here => None,
            Found::Missing | Found::InPlace | Found::From(_) | Found::Written(_) => {
                self.source_of(written, heard)
            }
        }
    }

    fn source_of(&mut self, written: &Written<'_>, heard: &Heard) -> Option<Source<'a>> {
        let file = match heard.answer.found {
            Found::Missing | Found::InPlace => return None,
            Found::From(module) => module_file(self.db, module)?,
            Found::Written(file) => file,
        };
        let own = written.file.original_file_respecting_includes(self.db);
        let expanded = written.file.macro_file().is_some();
        let of_the_caller = expanded && asks_the_caller(&written.path) && file == own;
        if of_the_caller {
            return None;
        }
        Some(Source {
            space: heard.space,
            place: self.counted_at(written, heard)?,
            file: self.file(file)?,
            sure: heard.answer.sure,
        })
    }

    fn counted_at(&mut self, written: &Written<'_>, heard: &Heard) -> Option<Place<'a>> {
        let place = self.place(written.file, written.range)?;
        let caller = written.file.original_file_respecting_includes(self.db);
        let in_its_own_file = self.file(caller) == Some(place.file);
        if in_its_own_file {
            return Some(place);
        }
        let resolver = self.resolver(written)?;
        let first = first_name(
            self.db,
            &Question {
                resolver: &resolver,
                path: written.path.clone(),
                space: heard.space,
                hygiene: self.hygiene(written),
                line: written.line,
                last_writers: &[],
                judge: None,
            },
            &mut self.module_lines,
        );
        let call = self.call_place(written.file).unwrap_or(place);
        match first {
            FirstName::Local => None,
            FirstName::InScope => Some(call),
            FirstName::ByALine(line) => {
                let given = self.given_in_a_body(line);
                Some(given.map_or(call, |given| match given.file == place.file {
                    true => place,
                    false => given,
                }))
            }
            FirstName::OfACrate => Some(place),
            FirstName::Unseen if heard.answer.lines.is_empty() => Some(place),
            FirstName::Unseen => Some(call),
        }
    }

    fn given_in_a_body(&mut self, line: Rc<ImportLine>) -> Option<Place<'a>> {
        let LinePlace { file, range } = line_by_a_crate(self.db, line, &mut self.module_lines)?;
        self.place(file, range)
    }
}
