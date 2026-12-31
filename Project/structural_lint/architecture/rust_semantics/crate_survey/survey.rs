use super::{
    build_conditions::{
        Call, Condition, Conditions, Given, RecalledConditions, Site, Standing, is_understood,
    },
    opening::{Opening, opening},
    select_arms::select_arms,
    shared_files::shared_files,
    survey_notes::SurveyNotes,
};
use crate::structural_lint::architecture::rust_semantics::{
    crate_database::{AskedFile, CrateCopy, Sources},
    meaning::{Link, Noted, Place, folder, normal},
    syntax_reading::{
        MacroWords, applied_attributes, attributes_of, condition_of, names_a_file, tells_of_names,
    },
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
    collections::{BTreeSet, HashSet},
    iter::successors,
    path::Path,
};
use syntax::{
    AstNode, SyntaxNode,
    ast::{self, HasName},
    match_ast,
};

const SELECT: BuiltinFnLikeExpander = BuiltinFnLikeExpander::CfgSelect;

struct Survey<'d, 'a> {
    sources: Sources<'d, 'a>,
    semantics: Semantics<'d, RootDatabase>,
    build: &'d CfgOptions,
    known: &'d Conditions<'a>,
    given: Given,
    calls: BTreeSet<Place<'a>>,
    standing: Standing,
    recalled: RecalledConditions,
    notes: SurveyNotes<'a>,
}

pub(super) fn survey<'a>(
    copy: &CrateCopy<'a>,
    sources: &Sources<'_, 'a>,
    known: &Conditions<'a>,
) -> SurveyNotes<'a> {
    let db = sources.database;
    let mut survey = Survey {
        sources: *sources,
        semantics: Semantics::new(db),
        build: &copy.cfg,
        known,
        given: Given::default(),
        calls: BTreeSet::new(),
        standing: Standing::default(),
        recalled: RecalledConditions::default(),
        notes: SurveyNotes::default(),
    };
    let crates = all_crates(db);
    let mut crates = crates.iter();
    let own = crates.find(|krate| krate.root_file_id(db).file_id(db) == copy.root);
    if let Some(own) = own {
        survey.modules(*own);
        while !survey.recalled.settle() {
            survey.notes = SurveyNotes::default();
            survey.modules(*own);
        }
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
                self.standing = Standing::of(&self.semantics, self.build, module);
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
        let applied = applied_attributes(
            self.build,
            attributes_of(self.semantics.parse(file).syntax()).into_iter(),
        );
        for condition in applied.iter().filter_map(condition_of) {
            let given = given.with(&Condition::read(condition));
            let site = Site::outside_a_call(place);
            self.notes.conditions.read(site, given);
        }
    }

    fn switched_off(&mut self, line: ErasedAstId, condition: &CfgExpr) {
        let db = self.sources.database;
        let written = InFile::new(line.file_id, line.to_range(db));
        let Some(given) = self.recalled.of(written) else {
            return;
        };
        let given = given.with(&Condition::read(condition.clone()));
        let node = line.to_ptr(db).to_node(&line.file_id.parse_or_expand(db));
        let module = ast::Module::cast(node);
        let elsewhere = module.filter(|module| module.item_list().is_none());
        let line = elsewhere
            .as_ref()
            .map(|module| InFile::new(line.file_id, module));
        if let Some(place) = line.and_then(|line| self.sources.module_line(line)) {
            let site = Site::outside_a_call(place);
            self.notes.conditions.want(site, given);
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

    fn given_at<N: AstNode>(&mut self, item: AstId<N>) -> Given {
        let range = item.to_range(self.sources.database);
        let item = InFile::new(item.file_id, range);
        self.recalled.recall(item)
    }

    fn given_to(&mut self, definition: AstId<ast::Macro>, call: MacroCallId) -> Given {
        let db = self.sources.database;
        let call = call.lookup(db);
        let of_this_crate = call.def.krate == call.krate;
        if of_this_crate {
            return self.given_at(definition);
        }
        let place = self
            .sources
            .place(definition.file_id, definition.to_range(db));
        let given = place.map(|place| self.known.of_the_definition(place));
        given.unwrap_or_default()
    }

    fn remember(&mut self, file: HirFileId, node: &SyntaxNode) {
        let item = InFile::new(file, node.text_range());
        let given = self.given.clone();
        self.recalled.learn(item, given);
    }

    fn defined(&mut self, file: HirFileId, definition: &ast::Macro) {
        self.remember(file, definition.syntax());
        let place = self.sources.place(file, definition.syntax().text_range());
        if let Some(place) = place {
            let given = self.given.clone();
            self.notes.conditions.define_at(place, given);
        }
        let name = match definition {
            ast::Macro::MacroRules(rules) => rules.name(),
            ast::Macro::MacroDef(definition) => definition.name(),
        };
        if let Some(name) = name {
            let name = name.text().to_string();
            let attributes = attributes_of(definition.syntax()).into_iter();
            let reach = self
                .standing
                .reach(&applied_attributes(self.build, attributes));
            let given = self.given.clone();
            self.notes.conditions.define(name, reach, given);
        }
    }

    fn taken(&mut self, line: &ast::Use) {
        let trees = line.syntax().descendants().filter_map(ast::UseTree::cast);
        let names = trees.filter_map(|tree| tree.path()?.segment()?.name_ref());
        for name in names {
            self.notes.conditions.take(name.text().to_string());
        }
    }

    fn among_definitions(&mut self, file: HirFileId, call: &ast::MacroCall) {
        let name = call.path().and_then(|path| path.segment()?.name_ref());
        let Some(name) = name else {
            return;
        };
        let place = self.sources.place(file, name.syntax().text_range());
        let calls = self.calls.clone();
        if let Some(site) = place.map(|place| Site { place, calls }) {
            let call = Call {
                site,
                name: name.text(),
                standing: &self.standing,
            };
            let conditions = &mut self.notes.conditions;
            conditions.ask_for_each_definition(self.known, call, &self.given);
        }
        let others = self
            .known
            .past_the_switched_off(name.text(), &self.standing, self.build);
        self.given = self.given.and(&others);
    }

    fn inside(&mut self, file: HirFileId, node: &SyntaxNode) {
        for child in node.children() {
            self.visit(file, &child);
        }
    }

    fn visit(&mut self, file: HirFileId, node: &SyntaxNode) {
        let attributes = attributes_of(node);
        let plain = attributes.is_empty();
        if plain {
            return self.go_into(file, node);
        }
        let before = self.given.clone();
        let mut metas = attributes.iter().filter_map(ast::Attr::meta);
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
        let telling = applied.metas().any(|meta| tells_of_names(&meta));
        let condition = telling.then(|| applied.cfg_predicate()).flatten();
        let Some(condition) = condition.map(CfgExpr::parse_from_ast) else {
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
        let place = self
            .sources
            .place(written.file_id, written.value.text_range());
        let understood = is_understood(written.value, &condition);
        let condition = Condition::read(condition);
        let holds = condition.holds_in(self.build);
        let inside = self.given.with(&condition);
        let outside = self.given.with(&condition.opposite());
        self.given = match holds {
            true => inside.clone(),
            false => outside.clone(),
        };
        let site = place.map(|place| Site {
            place,
            calls: self.calls.clone(),
        });
        match (site, understood) {
            (Some(site), true) => {
                let conditions = &mut self.notes.conditions;
                conditions.leave_out(site.clone(), outside);
                match holds {
                    true => conditions.read(site, inside),
                    false => conditions.want(site, inside),
                }
            }
            (Some(Site { place, .. }), false) => {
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
                ast::Macro(definition) => self.defined(file, &definition),
                ast::MacroCall(call) => self.called(file, &call),
                ast::Module(module) => {
                    self.remember(file, node);
                    self.in_a_body(file, &module);
                    self.in_a_module(file, &module);
                },
                ast::Use(line) => self.taken(&line),
                _ => self.inside(file, node),
            }
        }
    }

    fn in_a_module(&mut self, file: HirFileId, module: &ast::Module) {
        let around = self.standing.clone();
        if let Some(name) = module.name() {
            let written = [module.syntax().clone()];
            self.standing = around.inside(&name, self.build, &written);
        }
        self.inside(file, module.syntax());
        self.standing = around;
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
        let before = (self.given.clone(), self.calls.clone());
        self.among_definitions(file, call);
        match opening(&self.semantics, call) {
            Opening::Source(call) => self.source(tokens, call),
            Opening::Expanded { call: id, tree } => {
                self.chosen_by(tokens, id);
                let range = tokens.value.text_range();
                self.calls.extend(self.sources.place(tokens.file_id, range));
                self.inside(tree.file_id, &tree.value);
            }
            Opening::Unread if is_an_item(call) => self.unread(tokens),
            Opening::Resource | Opening::Unread => {}
        }
        (self.given, self.calls) = before;
    }

    fn unread(&mut self, tokens: InFile<&SyntaxNode>) {
        let words = MacroWords::of(tokens.value);
        for line in words.modules_elsewhere() {
            let place = self.sources.place(tokens.file_id, line.text_range());
            let text = "file of a Rust module declared in an unread macro is not analyzed";
            let text = text.to_owned();
            let missing = place.map(|place| Noted { place, text });
            self.notes.missing.extend(missing);
        }
    }

    fn chosen_by(&mut self, tokens: InFile<&SyntaxNode>, call: MacroCallId) {
        match call.lookup(self.sources.database).def.kind {
            MacroDefKind::Declarative(definition, _) => {
                let given = self.given_to(definition, call);
                self.given = self.given.and(&given);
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
        let words = MacroWords::of(tokens.value);
        let text = match (read, words.literal()) {
            (Some(target), _) => {
                let declared = place.map(|place| Link { place, target });
                self.notes.declared.extend(declared);
                let file = HirFileId::from(call);
                self.inside(file, &self.semantics.parse_or_expand(file));
                return;
            }
            (None, Some(written)) => {
                let text = place.map(|place| absent_source(place.file, &written));
                self.ask(tokens.file_id, written);
                text.unwrap_or_default()
            }
            (None, None) if words.build_output() => return,
            (None, None) => {
                "Rust source include needs a literal path or OUT_DIR build output".to_owned()
            }
        };
        let missing = place.map(|place| Noted { place, text });
        self.notes.missing.extend(missing);
    }
}

fn absent_source(asker: &Path, written: &str) -> String {
    let path = normal(&folder(asker).join(written));
    let itself = path == asker;
    let path = path.display();
    match itself {
        true => format!("Rust source includes itself: {path}"),
        false => format!("included Rust source is absent from source inventory: {path}"),
    }
}

fn is_an_item(call: &ast::MacroCall) -> bool {
    let around = call.syntax().parent();
    around.is_none_or(|around| !ast::MacroExpr::can_cast(around.kind()))
}
