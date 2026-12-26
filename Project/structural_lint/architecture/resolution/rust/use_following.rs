use super::name_query::{Query, Skipped, Viewer};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::RustImport;

impl Rust<'_> {
    // DECISION: D136
    pub(super) fn follow_uses(&mut self) {
        let mut waiting: Vec<usize> = (0..self.uses.lines.len()).collect();
        while let Some(first) = waiting.first().copied() {
            let settled: usize = waiting
                .iter()
                .map(|index| self.follow(*index, Skipped::Line(*index)))
                .sum();
            let stuck = settled == 0;
            if stuck {
                self.follow(first, Skipped::Waiting);
            }
            waiting.retain(|index| self.uses.lines[*index].waiting() > 0);
        }
    }

    fn follow(&mut self, index: usize, skipped: Skipped) -> usize {
        let line = &self.uses.lines[index];
        let viewer = Viewer::Module(line.module.clone());
        let query = Query { viewer, skipped };
        let RustImport { path, end, .. } = line.import;
        let found = self.meanings(&line.module, path, &query);
        let line = &mut self.uses.lines[index];
        let before = line.waiting();
        line.brings = found.imported(*end);
        before.saturating_sub(line.waiting())
    }
}
