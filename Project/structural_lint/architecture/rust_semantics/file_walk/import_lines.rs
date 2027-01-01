use super::walk::Walk;
use crate::structural_lint::architecture::rust_semantics::{
    meaning::Link,
    name_asking::{Offer, Passed, Reply, SPACES, Source, WhenMissing, Written, WrittenLine},
    name_resolution::{LinePlace, LineWords, names_itself, use_path, written_context},
};
use hir::HirFileId;
use hir_def::per_ns::Namespace;
use hir_expand::{
    mod_path::{ModPath, PathKind},
    name::AsName,
};
use syntax::{AstNode, TextRange, ast};

impl<'a> Walk<'_, 'a> {
    pub fn use_line(&mut self, file: HirFileId, line: &ast::Use) {
        let node = line.syntax();
        let trees = node.descendants().filter_map(ast::UseTree::cast);
        for tree in trees.filter(|tree| tree.use_tree_list().is_none()) {
            let context = &mut |range| written_context(self.db, file, range);
            let Some(path) = use_path(self.db, &tree, context) else {
                continue;
            };
            let wildcard = tree.star_token().is_some();
            let range = tree.syntax().text_range();
            let written = Written {
                file,
                node,
                range: shown_range(file, &tree),
                path,
                spaces: given_spaces(&tree),
                line: Some(LinePlace { file, range }),
            };
            if wildcard {
                self.asker.learn_opened(&written);
            }
            let words = LineWords::of(&tree, &written.path);
            let hearing = self.asker.hear(&written);
            if let Some(name) = words.own_name() {
                self.asker.learn_rivals(&written, name, &hearing);
            }
            let reply = match (self.asker.reply(&written, hearing), wildcard) {
                (Reply::Found(sources), false) => {
                    if let Some(place) = self.asker.place(file, range) {
                        let call = self.asker.call_place(file);
                        self.offered(&WrittenLine { place, words, call }, sources);
                    }
                    Reply::Found(Vec::new())
                }
                (Reply::Found(sources), true) => Reply::Found(sources),
                (Reply::Missing, _) => Reply::Missing,
            };
            self.asker.conclude(&written, reply, WhenMissing::Report);
        }
    }

    fn offered(&mut self, line: &WrittenLine<'a>, sources: Vec<Source<'a>>) {
        for source in sources {
            let Source {
                space,
                place,
                file,
                sure,
            } = source;
            let link = Link {
                place,
                target: file,
            };
            let passed = Passed {
                line: line.clone(),
                space,
            };
            let offer = Offer { passed, link, sure };
            self.asker.records().imports.offer(offer);
        }
    }

    pub fn named_crate(&mut self, file: HirFileId, line: &ast::ExternCrate) {
        let name = line.name_ref();
        let Some(name) = name.filter(|name| name.self_token().is_none()) else {
            return;
        };
        let written = Written {
            file,
            node: line.syntax(),
            range: name.syntax().text_range(),
            path: ModPath::from_segments(PathKind::Abs, [name.as_name()]),
            spaces: &[Namespace::Types],
            line: None,
        };
        let reply = match self.asker.ask(&written) {
            Reply::Missing => Reply::Missing,
            Reply::Found(_) => Reply::Found(Vec::new()),
        };
        self.asker.conclude(&written, reply, WhenMissing::Report);
    }
}

fn given_spaces(tree: &ast::UseTree) -> &'static [Namespace] {
    let names_a_place = tree.star_token().is_some() || names_itself(tree);
    match names_a_place {
        true => &[Namespace::Types],
        false => &SPACES,
    }
}

fn shown_range(file: HirFileId, tree: &ast::UseTree) -> TextRange {
    let around = tree.syntax().ancestors().filter_map(ast::UseTree::cast);
    let mut paths = around.filter_map(|tree| tree.path());
    let expanded = file.macro_file().is_some();
    let path = if expanded { paths.last() } else { paths.next() };
    let shown = path.map(|path| path.syntax().text_range());
    shown.unwrap_or(tree.syntax().text_range())
}
