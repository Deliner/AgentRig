use super::loading::{CrateCopy, Loaded};
use crate::structural_lint::architecture::rust_semantics::meaning::{LineTable, Place};
use crate::system_access::parallel_map::in_parallel;
use anyhow::Result;
use base_db::EditionedFileId;
use hir::{HirFileId, InFile};
use hir_expand::{Lookup, MacroCallKind};
use ide_db::RootDatabase;
use span::FileId;
use std::{
    collections::HashMap,
    iter::successors,
    path::Path,
    sync::{Mutex, PoisonError},
};
use syntax::{AstNode, SyntaxKind, TextRange, ast};

#[derive(Clone, Copy)]
pub struct Sources<'d, 'a> {
    pub database: &'d RootDatabase,
    pub files: &'d HashMap<FileId, &'a Path>,
    pub lines: &'d LineTable<'a>,
}

struct Task<'l, 'a> {
    database: Mutex<RootDatabase>,
    copy: &'l CrateCopy<'a>,
}

pub fn each_copy<'a, T: Send>(
    loaded: &Loaded<'a>,
    lines: &LineTable<'a>,
    read: impl Fn(&CrateCopy<'a>, &Sources<'_, 'a>) -> T + Sync,
) -> Result<Vec<T>> {
    let tasks = loaded.copies.iter().map(|copy| Task {
        database: Mutex::new(loaded.database.clone()),
        copy,
    });
    let files = &loaded.files;
    in_parallel(&Vec::from_iter(tasks), |task| {
        let database = task.database.lock();
        let database = &database.unwrap_or_else(PoisonError::into_inner);
        let sources = Sources {
            database,
            files,
            lines,
        };
        read(task.copy, &sources)
    })
}

impl<'a> Sources<'_, 'a> {
    pub fn file(&self, file: EditionedFileId) -> Option<&'a Path> {
        self.files.get(&file.file_id(self.database)).copied()
    }

    pub fn place(&self, file: HirFileId, range: TextRange) -> Option<Place<'a>> {
        let (file, offset) = match file {
            HirFileId::FileId(real) => (real, range.start()),
            HirFileId::MacroFile(call) => {
                let span = call
                    .expansion_span_map(self.database)
                    .span_at(range.start());
                let place = hir_expand::resolve_span(self.database, span);
                (place.file_id, place.range.start())
            }
        };
        Some(self.lines.place(self.file(file)?, offset.into()))
    }

    pub fn call_place(&self, expansion: HirFileId) -> Option<Place<'a>> {
        let db = self.database;
        let own = self.file(expansion.original_file_respecting_includes(db))?;
        let calls = successors(expansion.macro_file(), |call| call.parent(db).macro_file());
        let mut places = calls.filter_map(|call| {
            let MacroCallKind::FnLike { ast_id, .. } = call.lookup(db).kind else {
                return None;
            };
            let name = ast_id.to_node(db).path()?;
            self.place(ast_id.file_id, name.syntax().text_range())
        });
        places.find(|place| place.file == own)
    }

    pub fn module_line(&self, line: InFile<&ast::Module>) -> Option<Place<'a>> {
        let mut parts = line.value.syntax().children_with_tokens();
        let first = parts.find(|part| {
            !matches!(
                part.kind(),
                SyntaxKind::ATTR | SyntaxKind::COMMENT | SyntaxKind::WHITESPACE
            )
        });
        self.place(line.file_id, first?.text_range())
    }
}
