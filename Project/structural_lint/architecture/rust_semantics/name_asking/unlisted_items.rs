use crate::structural_lint::architecture::rust_semantics::name_resolution::{
    Following, ImportLine, ModuleLines, Question,
};
use hir_def::{
    ModuleDefId, ModuleId, expr_store::HygieneId, per_ns::Namespace, resolver::HasResolver,
    visibility::Visibility,
};
use ide_db::RootDatabase;
use std::collections::HashSet;

pub(super) fn unlisted(
    db: &RootDatabase,
    entry: ModuleId,
    lines: &mut ModuleLines,
) -> HashSet<ModuleDefId> {
    let mut found = HashSet::new();
    let mut read = HashSet::new();
    let mut waiting = vec![entry];
    while let Some(module) = waiting.pop() {
        let known = !read.insert(module);
        if known {
            continue;
        }
        let written = lines.of(db, module);
        for line in written.all().filter(|line| line.is_public()) {
            let opened = match line.is_wildcard() {
                true => Following::new(db, module, lines).opened_by(line),
                false => None,
            };
            let own = opened.filter(|opened| opened.krate(db) == entry.krate(db));
            waiting.extend(own);
            let is_unlisted = line.is_in_a_text() || line.is_unnamed();
            if is_unlisted {
                found.extend(own.into_iter().flat_map(|own| public_items(db, own)));
                found.extend(named(db, line, lines));
            }
        }
    }
    found
}

fn named(db: &RootDatabase, line: &ImportLine, lines: &mut ModuleLines) -> Vec<ModuleDefId> {
    let spaces = match line.is_wildcard() {
        true => Vec::new(),
        false => vec![Namespace::Types, Namespace::Values],
    };
    let definitions = spaces.into_iter().filter_map(|space| {
        let question = Question {
            resolver: &line.module().resolver(db),
            path: line.path().clone(),
            space,
            hygiene: HygieneId::ROOT,
            line: Some(line.place()),
            last_writers: &[],
            judge: None,
        };
        Following::new(db, line.module(), lines).definition(&question)
    });
    definitions.collect()
}

fn public_items(db: &RootDatabase, module: ModuleId) -> Vec<ModuleDefId> {
    let entries = module.def_map(db)[module].scope.entries();
    let items = entries.flat_map(|(_, names)| {
        let types = names.types.map(|item| (item.def, item.vis));
        let values = names.values.map(|item| (item.def, item.vis));
        types.into_iter().chain(values)
    });
    let public = items.filter_map(|(item, visibility)| match visibility {
        Visibility::Public => Some(item),
        Visibility::Module(..) | Visibility::PubCrate(_) => None,
    });
    public.collect()
}
