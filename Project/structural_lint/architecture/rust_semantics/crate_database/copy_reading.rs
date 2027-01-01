use super::loading::{CrateCopy, Loaded};
use crate::structural_lint::architecture::rust_semantics::meaning::{LineTable, Place};
use crate::system_access::parallel_map::in_parallel;
use anyhow::Result;
use base_db::{EditionedFileId, all_crates};
use hir::{HirFileId, InFile};
use hir_def::nameres::crate_def_map;
use hir_expand::{FileRange, Lookup, MacroCallKind};
use ide_db::RootDatabase;
use span::FileId;
use std::{
    collections::HashMap,
    iter::successors,
    path::Path,
    sync::{Mutex, PoisonError},
};
use syntax::{AstNode, TextRange, ast};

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

fn number_the_modules_in_one_order(database: &RootDatabase) -> Result<()> {
    let one_task = [Mutex::new(database.clone())];
    in_parallel(&one_task, |database| {
        let database = database.lock();
        let database: &RootDatabase = &database.unwrap_or_else(PoisonError::into_inner);
        for krate in all_crates(database).iter() {
            crate_def_map(database, *krate);
        }
    })?;
    Ok(())
}

pub fn each_copy<'a, T: Send>(
    loaded: &Loaded<'a>,
    lines: &LineTable<'a>,
    read: impl Fn(&CrateCopy<'a>, &Sources<'_, 'a>) -> T + Sync,
) -> Result<Vec<T>> {
    number_the_modules_in_one_order(&loaded.database)?;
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
        let FileRange { file_id, range } = self.written_at(file, range);
        Some(self.lines.place(self.file(file_id)?, range.start().into()))
    }

    pub fn written_at(&self, file: HirFileId, range: TextRange) -> FileRange {
        match file {
            HirFileId::FileId(file_id) => FileRange { file_id, range },
            HirFileId::MacroFile(call) => {
                let span = call
                    .expansion_span_map(self.database)
                    .span_at(range.start());
                hir_expand::resolve_span(self.database, span)
            }
        }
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
        self.place(line.file_id, line.value.mod_token()?.text_range())
    }
}
