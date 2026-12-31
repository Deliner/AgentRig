use crate::structural_lint::architecture::rust_semantics::{
    crate_database::Sources,
    meaning::Place,
    name_resolution::{LinePlace, OwnFile, Sure},
};
use hir::HirFileId;
use hir_def::{ModuleId, per_ns::Namespace};
use hir_expand::{
    mod_path::{ModPath, PathKind},
    name::Name,
};
use std::path::Path;
use syntax::{SyntaxNode, TextRange};

pub const SPACES: [Namespace; 3] = [Namespace::Types, Namespace::Values, Namespace::Macros];

#[derive(Clone, Copy)]
pub enum WhenMissing {
    Report,
    StaySilent,
}

pub struct Written<'n> {
    pub file: HirFileId,
    pub node: &'n SyntaxNode,
    pub range: TextRange,
    pub path: ModPath,
    pub spaces: &'n [Namespace],
    pub line: Option<LinePlace>,
}

impl Written<'_> {
    pub fn own_file(&self, sources: &Sources<'_, '_>) -> OwnFile {
        match self.path.kind {
            PathKind::Crate | PathKind::DollarCrate(_) | PathKind::Abs => {
                let written = sources.written_at(self.file, self.range);
                OwnFile::Written(written.file_id)
            }
            PathKind::Plain | PathKind::Super(_) => OwnFile::OfTheModule,
        }
    }

    pub fn asks_only_for_types(&self) -> bool {
        match self.spaces {
            [Namespace::Types] => true,
            [Namespace::Values | Namespace::Macros] | [] | [_, _, ..] => false,
        }
    }
}

pub struct Given<'n> {
    pub reader: ModuleId,
    pub module: ModuleId,
    pub name: &'n Name,
    pub space: Namespace,
}

pub struct Source<'a> {
    pub space: Namespace,
    pub place: Place<'a>,
    pub file: &'a Path,
    pub sure: Sure,
}

pub enum Reply<'a> {
    Missing,
    Found(Vec<Source<'a>>),
}
