use super::{answer::Place, project::Project};
use std::{collections::HashMap, iter::once, path::Path};

pub struct LineTable<'a>(HashMap<&'a Path, Vec<usize>>);

impl<'a> LineTable<'a> {
    pub fn of(project: Project<'a>) -> Self {
        let lines = project.texts.iter().map(|(file, text)| {
            let ends = text.match_indices('\n').map(|(end, _)| end + 1);
            (file.as_path(), once(0).chain(ends).collect())
        });
        Self(lines.collect())
    }

    pub fn place(&self, file: &'a Path, offset: usize) -> Place<'a> {
        let starts = self.0.get(file);
        let line = starts.map_or(1, |starts| starts.partition_point(|start| *start <= offset));
        Place { file, offset, line }
    }
}
