use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    crate_survey::{MOST_EXPANSIONS, Opening, opening},
    meaning::{Embedded, folder, normal},
    name_asking::{Arm, Reply, Source, WhenMissing, Written},
    name_resolution::Sure,
    syntax_reading::MacroWords,
};
use hir::{HirFileId, InFile};
use hir_def::per_ns::Namespace;
use hir_expand::{Lookup, MacroCallId, MacroDefKind};
use syntax::{AstNode, SyntaxNode, ast};

pub(super) const EMBEDDING: [&str; 2] = ["include_bytes", "include_str"];

impl<'a> Walk<'_, 'a> {
    pub fn called(&mut self, file: HirFileId, call: &ast::MacroCall) {
        let id = self.asker.semantics().to_def(call);
        if let Some(path) = call.path() {
            self.macro_name(file, &path, id);
        }
        let Some(tokens) = call.token_tree() else {
            return;
        };
        let tokens = tokens.syntax();
        match opening(self.asker.semantics(), call, self.expansions) {
            Opening::Source(id) => self.include(file, tokens, id),
            Opening::Resource => self.resource(file, tokens),
            Opening::Unread if embeds(call) => self.resource(file, tokens),
            Opening::Unread => self.text(file, tokens),
            Opening::Expanded { call, tree } => {
                let failed = call.parse_macro_expansion_error(self.db).is_some();
                match (failed, joins_its_arguments(call.lookup(self.db).def.kind)) {
                    (true, _) => self.text(file, tokens),
                    (false, true) => self.called_inside(file, tokens),
                    (false, false) => {}
                }
                let arm = self.arm(call);
                self.asker.records().called.extend(arm);
                self.expanded(tree.file_id, &tree.value);
            }
        }
    }

    fn arm(&self, call: MacroCallId) -> Option<Arm<'a>> {
        let MacroDefKind::Declarative(definition, _) = call.lookup(self.db).def.kind else {
            return None;
        };
        let index = call.expansion_span_map(self.db).matched_arm?;
        let rules = definition.to_node(self.db);
        let rules = InFile::new(definition.file_id, rules.syntax());
        self.asker.arm(rules, usize::try_from(index).ok()?)
    }

    fn expanded(&mut self, file: HirFileId, tree: &SyntaxNode) {
        self.expansions += 1;
        self.inside(file, tree);
        self.expansions -= 1;
    }

    fn macro_name(&mut self, file: HirFileId, path: &ast::Path, id: Option<MacroCallId>) {
        let Some(whole) = self.whole(file, path) else {
            return;
        };
        let written = Written {
            file,
            node: path.syntax(),
            range: path.syntax().text_range(),
            path: whole,
            spaces: &[Namespace::Macros],
            line: None,
        };
        let textual = match id.map(|id| id.lookup(self.db).def.kind) {
            Some(MacroDefKind::Declarative(definition, _)) => {
                let file = definition
                    .file_id
                    .original_file_respecting_includes(self.db);
                let space = Namespace::Macros;
                let sure = Sure::Own;
                let place = self.asker.place(written.file, written.range);
                let source = place.zip(self.asker.file(file));
                let source = source.map(|(place, file)| Source {
                    space,
                    place,
                    file,
                    sure,
                });
                Reply::Found(source.into_iter().collect())
            }
            Some(_) => Reply::Found(Vec::new()),
            None => Reply::Missing,
        };
        let reply = match self.asker.ask(&written) {
            Reply::Missing => textual,
            Reply::Found(sources) => Reply::Found(sources),
        };
        self.asker.conclude(&written, reply, WhenMissing::Report);
    }

    fn include(&mut self, file: HirFileId, tokens: &SyntaxNode, id: MacroCallId) {
        let Some(place) = self.asker.place(file, tokens.text_range()) else {
            return;
        };
        let words = MacroWords::of(tokens);
        let read = id.lookup(self.db).include_file_id(self.db, id);
        let included = read.and_then(|read| self.asker.file(read));
        let reason = match (included, words.literal()) {
            (Some(included), _) => {
                self.asker.records().meaning.read.insert(included);
                let shallow = self.expansions < MOST_EXPANSIONS;
                if shallow {
                    let file = HirFileId::from(id);
                    let tree = self.asker.semantics().parse_or_expand(file);
                    self.expanded(file, &tree);
                }
                return;
            }
            (None, Some(path)) => {
                let path = normal(&folder(place.file).join(path));
                let itself = path == place.file;
                let path = path.display();
                match itself {
                    true => format!("Rust source includes itself: {path}"),
                    false => {
                        format!("included Rust source is absent from source inventory: {path}")
                    }
                }
            }
            (None, None) if words.build_output() => return,
            (None, None) => {
                "Rust source include needs a literal path or OUT_DIR build output".to_owned()
            }
        };
        self.asker.note(place, reason);
    }

    pub fn resource(&mut self, file: HirFileId, tokens: &SyntaxNode) {
        let Some(place) = self.asker.place(file, tokens.text_range()) else {
            return;
        };
        let own = file.original_file_respecting_includes(self.db);
        let literal = MacroWords::of(tokens).literal();
        match literal.zip(self.asker.file(own)) {
            Some((path, own)) => {
                let path = normal(&folder(own).join(path));
                self.asker.records().embeds(Embedded { place, path });
            }
            None => {
                let reason = "resource macro needs one static unescaped string literal";
                self.asker.note(place, reason.to_owned());
            }
        }
    }
}

fn joins_its_arguments(called: MacroDefKind) -> bool {
    match called {
        MacroDefKind::BuiltInEager(..) => true,
        MacroDefKind::Declarative(..)
        | MacroDefKind::BuiltIn(..)
        | MacroDefKind::BuiltInAttr(..)
        | MacroDefKind::BuiltInDerive(..)
        | MacroDefKind::UnimplementedBuiltIn(_)
        | MacroDefKind::ProcMacro(..) => false,
    }
}

fn embeds(call: &ast::MacroCall) -> bool {
    let name = call.path().and_then(|path| path.segment()?.name_ref());
    name.is_some_and(|name| EMBEDDING.iter().any(|known| name.text() == *known))
}
