use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    meaning::{Embedded, Link, folder, normal},
    name_asking::{Arm, Reply, Source, WhenMissing, Written},
    name_resolution::{Sure, made_up},
    syntax_reading::MacroWords,
};
use hir::{HirFileId, InFile};
use hir_def::per_ns::Namespace;
use hir_expand::{Lookup, MacroCallId, MacroDefKind};
use syntax::{AstNode, SyntaxNode, ast};

const MOST_EXPANSIONS: usize = 32;
pub(super) const EMBEDDING: [&str; 2] = ["include_bytes", "include_str"];

enum Role {
    Include,
    Resource,
    Expanded(InFile<SyntaxNode>),
    Unread,
}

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
        match self.role(call, id) {
            Role::Include => self.include(file, tokens, id),
            Role::Resource => self.resource(file, tokens),
            Role::Unread => self.text(file, tokens),
            Role::Expanded(expanded) => {
                let failed = id.is_some_and(|id| id.parse_macro_expansion_error(self.db).is_some());
                if failed {
                    self.text(file, tokens);
                }
                let arm = id.and_then(|id| self.arm(id));
                self.asker.records().called.extend(arm);
                self.expanded(expanded.file_id, &expanded.value);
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

    fn role(&self, call: &ast::MacroCall, id: Option<MacroCallId>) -> Role {
        let Some(called) = id.map(|id| id.lookup(self.db).def) else {
            let name = call.path().and_then(|path| path.segment()?.name_ref());
            let embeds =
                name.is_some_and(|name| EMBEDDING.iter().any(|known| name.text() == *known));
            return if embeds { Role::Resource } else { Role::Unread };
        };
        let includes = called.is_include();
        let embeds = called.is_include_like() && !includes;
        let readable = !made_up(self.db, called) && self.expansions < MOST_EXPANSIONS;
        match (includes, embeds) {
            (true, _) => Role::Include,
            (_, true) => Role::Resource,
            (false, false) => {
                let expanded = readable.then(|| self.asker.semantics().expand_macro_call(call));
                expanded.flatten().map_or(Role::Unread, Role::Expanded)
            }
        }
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
                let source = self.asker.file(file);
                let source = source.map(|file| Source { space, file, sure });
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

    fn include(&mut self, file: HirFileId, tokens: &SyntaxNode, id: Option<MacroCallId>) {
        let Some(place) = self.asker.place(file, tokens.text_range()) else {
            return;
        };
        let words = MacroWords::of(tokens);
        let included = id.and_then(|id| {
            let read = id.lookup(self.db).include_file_id(self.db, id)?;
            Some(InFile::new(HirFileId::from(id), self.asker.file(read)?))
        });
        let reason = match (included, words.literal()) {
            (Some(included), _) => {
                let target = included.value;
                let meaning = &mut self.asker.records().meaning;
                meaning.declarations.insert(Link { place, target });
                meaning.read.insert(target);
                let shallow = self.expansions < MOST_EXPANSIONS;
                if shallow {
                    let tree = self.asker.semantics().parse_or_expand(included.file_id);
                    self.expanded(included.file_id, &tree);
                }
                return;
            }
            (None, Some(path)) => {
                let path = normal(&folder(place.file).join(path));
                let path = path.display();
                format!("included Rust source is absent from source inventory: {path}")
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
