use super::{
    build_conditions::{Given, is_understood, opposite},
    opening::{MOST_EXPANSIONS, Opening, opening},
    select_arms::select_arms,
    shared_files::shared_files,
    survey_notes::SurveyNotes,
};
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::{AskedFile, CrateCopy, Sources},
    meaning::{Link, Noted, Place},
    syntax_reading::{MacroWords, applied_attributes, condition_of, names_a_file},
};
use base_db::{Crate, EditionedFileId, all_crates};
use cfg::{CfgExpr, CfgOptions};
use hir::{HirFileId, InFile, Semantics};
use hir_def::{
    ModuleId,
    nameres::{DefMap, crate_def_map, diagnostics::DefDiagnosticKind},
};
use hir_expand::{
    AstId, ErasedAstId, Lookup, MacroCallId, MacroDefKind, builtin::BuiltinFnLikeExpander,
};
use ide_db::RootDatabase;
use std::{
    collections::{HashMap, HashSet},
    iter::successors,
    slice::from_ref,
};
use syntax::{
    AstNode, SyntaxNode, TextRange,
    ast::{self, HasAttrs, HasName},
    match_ast,
};

const SELECT: BuiltinFnLikeExpander = BuiltinFnLikeExpander::CfgSelect;

struct Survey<'d, 'a> {
    sources: Sources<'d, 'a>,
    semantics: Semantics<'d, RootDatabase>,
    build: &'d CfgOptions,
    given: Given,
    written_under: HashMap<InFile<TextRange>, Given>,
    depth: usize,
    notes: SurveyNotes<'a>,
}

pub(super) fn survey<'a>(copy: &CrateCopy<'a>, sources: &Sources<'_, 'a>) -> SurveyNotes<'a> {
    let db = sources.database;
    let mut survey = Survey {
        sources: *sources,
        semantics: Semantics::new(db),
        build: &copy.cfg,
        given: Given::default(),
        written_under: HashMap::new(),
        depth: 0,
        notes: SurveyNotes::default(),
    };
    let crates = all_crates(db);
    let mut crates = crates.iter();
    let own = crates.find(|krate| krate.root_file_id(db).file_id(db) == copy.root);
    if let Some(own) = own {
        survey.modules(*own);
    }
    survey.notes
}

fn as_written(db: &RootDatabase, map: &DefMap) -> Vec<ModuleId> {
    let mut modules = Vec::from_iter(map.modules().map(|(module, _)| module));
    modules.sort_by_cached_key(|module| {
        let around = successors(Some(*module), |module| map[*module].parent);
        let lines = around.filter_map(|module| {
            let line = map[module].origin.declaration()?;
            let name = hir::Module::from(module).name(db)?;
            Some((line.to_range(db).start(), name.as_str().to_owned()))
        });
        let mut lines = Vec::from_iter(lines);
        lines.reverse();
        lines
    });
    modules
}

impl<'a> Survey<'_, 'a> {
    fn modules(&mut self, own: Crate) {
        let mut seen = HashSet::new();
        let map = crate_def_map(self.sources.database, own);
        for module in as_written(self.sources.database, map) {
            let data = &map[module];
            let Some(file) = data.origin.file_id() else {
                continue;
            };
            let line = data.origin.declaration();
            let given = line.map(|line| self.declared(line, file));
            let given = given.unwrap_or_default();
            if let Some(line) = line {
                self.conditions_of_the_file(line, file);
            }
            let fresh = seen.insert((file, given.clone()));
            if fresh {
                self.given = given;
                let tree = self.semantics.parse(file);
                self.visit(file.into(), tree.syntax());
            }
        }
        self.notes.gaps.extend(shared_files(map, &self.sources));
        for told in map.diagnostics() {
            if let DefDiagnosticKind::UnresolvedModule { ast, candidates } = &told.kind {
                self.missing(*ast, candidates);
            }
            if let DefDiagnosticKind::UnconfiguredCode { ast_id, cfg, .. } = &told.kind {
                self.switched_off(*ast_id, cfg);
            }
        }
    }

    fn declared(&mut self, line: AstId<ast::Module>, file: EditionedFileId) -> Given {
        let place = self.module_line(line);
        let declared = place.zip(self.sources.file(file));
        let declared = declared.map(|(place, target)| Link { place, target });
        self.notes.declared.extend(declared);
        self.given_at(line)
    }

    fn module_line(&self, line: AstId<ast::Module>) -> Option<Place<'a>> {
        let module = line.to_node(self.sources.database);
        let line = InFile::new(line.file_id, &module);
        self.sources.module_line(line)
    }

    fn conditions_of_the_file(&mut self, line: AstId<ast::Module>, file: EditionedFileId) {
        let Some(place) = self.module_line(line) else {
            return;
        };
        let given = self.given_at(line);
        let applied = applied_attributes(self.build, self.semantics.parse(file).attrs());
        for condition in applied.iter().filter_map(condition_of) {
            let given = given.with(from_ref(&condition));
            self.notes.conditions.read(place, given);
        }
    }

    fn switched_off(&mut self, line: ErasedAstId, condition: &CfgExpr) {
        let db = self.sources.database;
        let written = InFile::new(line.file_id, line.to_range(db));
        let Some(given) = self.written_under.get(&written) else {
            return;
        };
        let given = given.with(from_ref(condition));
        let node = line.to_ptr(db).to_node(&line.file_id.parse_or_expand(db));
        let module = ast::Module::cast(node);
        let elsewhere = module.filter(|module| module.item_list().is_none());
        let line = elsewhere
            .as_ref()
            .map(|module| InFile::new(line.file_id, module));
        if let Some(place) = line.and_then(|line| self.sources.module_line(line)) {
            self.notes.conditions.want(place, given);
        }
    }

    fn missing(&mut self, line: AstId<ast::Module>, candidates: &[String]) {
        let db = self.sources.database;
        let name = line.to_node(db).name();
        let name = name.map_or_else(String::new, |name| name.text().to_string());
        let text = match candidates {
            [only] => format!("module {name}: explicit Rust module source is missing: {only}"),
            _ => format!(
                "module {name}: expected exactly one module source (name.rs or name/mod.rs), found 0"
            ),
        };
        for candidate in candidates {
            self.ask(line.file_id, candidate.clone());
        }
        let place = self.module_line(line);
        let missing = place.map(|place| Noted { place, text });
        self.notes.missing.extend(missing);
    }

    fn ask(&mut self, file: HirFileId, written: String) {
        let asker = file.original_file_respecting_includes(self.sources.database);
        let asker = self.sources.file(asker);
        let asked = asker.map(|asker| AskedFile { asker, written });
        self.notes.asked.extend(asked);
    }

    fn given_at<N: AstNode>(&self, item: AstId<N>) -> Given {
        let range = item.to_range(self.sources.database);
        let given = self.written_under.get(&InFile::new(item.file_id, range));
        given.cloned().unwrap_or_default()
    }

    fn remember(&mut self, file: HirFileId, node: &SyntaxNode) {
        let item = InFile::new(file, node.text_range());
        self.written_under.insert(item, self.given.clone());
    }

    fn inside(&mut self, file: HirFileId, node: &SyntaxNode) {
        for child in node.children() {
            self.visit(file, &child);
        }
    }

    fn visit(&mut self, file: HirFileId, node: &SyntaxNode) {
        let Some(owner) = ast::AnyHasAttrs::cast(node.clone()) else {
            return self.go_into(file, node);
        };
        let before = self.given.clone();
        let mut metas = owner.attrs().filter_map(|attribute| attribute.meta());
        let built = metas.all(|meta| self.is_built(file, &meta));
        if built {
            self.go_into(file, node);
        }
        self.given = before;
    }

    fn is_built(&mut self, file: HirFileId, meta: &ast::Meta) -> bool {
        match meta {
            ast::Meta::UnsafeMeta(inner) => {
                let inner = inner.meta();
                inner.is_none_or(|inner| self.is_built(file, &inner))
            }
            ast::Meta::CfgAttrMeta(applied) => self.applied(file, applied),
            ast::Meta::CfgMeta(_)
            | ast::Meta::KeyValueMeta(_)
            | ast::Meta::PathMeta(_)
            | ast::Meta::TokenTreeMeta(_) => condition_of(meta).is_none_or(|condition| {
                let written = InFile::new(file, meta.syntax());
                self.holds(written, condition)
            }),
        }
    }

    fn applied(&mut self, file: HirFileId, applied: &ast::CfgAttrMeta) -> bool {
        let Some(condition) = applied.cfg_predicate().map(CfgExpr::parse_from_ast) else {
            return true;
        };
        let before = self.given.clone();
        let holds = self.holds(InFile::new(file, applied.syntax()), condition);
        let built = !holds || applied.metas().all(|meta| self.is_built(file, &meta));
        let inner = applied.syntax().descendants().filter_map(ast::Meta::cast);
        let mut inner = inner.skip(1);
        let decides_nothing =
            inner.all(|meta| !names_a_file(&meta) && condition_of(&meta).is_none());
        if decides_nothing {
            self.given = before;
        }
        built
    }

    fn holds(&mut self, written: InFile<&SyntaxNode>, condition: CfgExpr) -> bool {
        let holds = self.build.check(&condition) != Some(false);
        let place = self
            .sources
            .place(written.file_id, written.value.text_range());
        let understood = is_understood(written.value, &condition);
        let inside = self.given.with(from_ref(&condition));
        let outside = self.given.with(&[opposite(condition)]);
        self.given = match holds {
            true => inside.clone(),
            false => outside.clone(),
        };
        match (place, understood) {
            (Some(place), true) => {
                let conditions = &mut self.notes.conditions;
                conditions.leave_out(place, outside);
                match holds {
                    true => conditions.read(place, inside),
                    false => conditions.want(place, inside),
                }
            }
            (Some(place), false) => {
                let text = format!("Rust condition is not analyzed: {}", written.value.text());
                self.notes.gaps.insert(Noted { place, text });
            }
            (None, _) => {}
        }
        holds
    }

    fn go_into(&mut self, file: HirFileId, node: &SyntaxNode) {
        match_ast! {
            match node {
                ast::Attr(_) => {},
                ast::MacroRules(_) => self.remember(file, node),
                ast::MacroDef(_) => self.remember(file, node),
                ast::MacroCall(call) => self.called(file, &call),
                ast::Module(module) => {
                    self.remember(file, node);
                    self.in_a_body(file, &module);
                    self.inside(file, node);
                },
                _ => self.inside(file, node),
            }
        }
    }

    fn in_a_body(&mut self, file: HirFileId, line: &ast::Module) {
        let in_this_file = line.item_list().is_some();
        if in_this_file {
            return;
        }
        let module = self.semantics.to_def(line).map(ModuleId::from);
        let in_a_body = module.is_some_and(|module| module.block(self.sources.database).is_some());
        let place = self.sources.place(file, line.syntax().text_range());
        if let (true, Some(place)) = (in_a_body, place) {
            let text = "file of a Rust module declared in a function body is not analyzed";
            let text = text.to_owned();
            self.notes.gaps.insert(Noted { place, text });
        }
    }

    fn called(&mut self, file: HirFileId, call: &ast::MacroCall) {
        let Some(tokens) = call.token_tree() else {
            return;
        };
        let tokens = InFile::new(file, tokens.syntax());
        let before = self.given.clone();
        match opening(&self.semantics, call, self.depth) {
            Opening::Source(call) => self.source(tokens, call),
            Opening::Expanded { call, tree } => {
                self.chosen_by(tokens, call);
                self.deeper(tree.file_id, &tree.value);
            }
            Opening::Resource | Opening::Unread => {}
        }
        self.given = before;
    }

    fn chosen_by(&mut self, tokens: InFile<&SyntaxNode>, call: MacroCallId) {
        match call.lookup(self.sources.database).def.kind {
            MacroDefKind::Declarative(definition, _) => {
                self.given = self.given.and(&self.given_at(definition));
            }
            MacroDefKind::BuiltIn(_, expander) if expander == SELECT => {
                let mut arms = select_arms(tokens.value).into_iter();
                arms.find(|arm| self.holds(tokens, arm.clone()));
            }
            MacroDefKind::BuiltIn(..)
            | MacroDefKind::BuiltInAttr(..)
            | MacroDefKind::BuiltInDerive(..)
            | MacroDefKind::BuiltInEager(..)
            | MacroDefKind::UnimplementedBuiltIn(_)
            | MacroDefKind::ProcMacro(..) => {}
        }
    }

    fn source(&mut self, tokens: InFile<&SyntaxNode>, call: MacroCallId) {
        let db = self.sources.database;
        let read = call.lookup(db).include_file_id(db, call);
        let read = read.and_then(|file| self.sources.file(file));
        let place = self
            .sources
            .place(tokens.file_id, tokens.value.text_range());
        let readable = self.depth < MOST_EXPANSIONS;
        match (read, MacroWords::of(tokens.value).literal()) {
            (Some(target), _) => {
                let declared = place.map(|place| Link { place, target });
                self.notes.declared.extend(declared);
                if readable {
                    let file = HirFileId::from(call);
                    self.deeper(file, &self.semantics.parse_or_expand(file));
                }
            }
            (None, Some(written)) => self.ask(tokens.file_id, written),
            (None, None) => {}
        }
    }

    fn deeper(&mut self, file: HirFileId, tree: &SyntaxNode) {
        self.depth += 1;
        self.inside(file, tree);
        self.depth -= 1;
    }
}
