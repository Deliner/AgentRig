use super::name_answer::Meanings;
use super::name_query::{Query, Skipped, Viewer};
use super::resolver::Rust;
use crate::structural_lint::architecture::extraction::RustImport;

struct Followed {
    line: usize,
    brings: Meanings,
}

impl Rust<'_> {
    // DECISION: D136
    pub(super) fn follow_uses(&mut self) {
        let mut waiting = Vec::from_iter(0..self.uses.lines.len());
        while !waiting.is_empty() {
            let mut stuck = true;
            for line in &waiting {
                let settled = self.follow(*line);
                stuck &= !settled;
            }
            if stuck {
                self.give_up(&waiting);
            }
            waiting.retain(|line| self.uses.lines[*line].waiting() > 0);
        }
    }

    fn follow(&mut self, line: usize) -> bool {
        let brings = self.followed(line, Skipped::Line(line)).brings;
        let line = &mut self.uses.lines[line];
        let before = line.waiting();
        line.brings = brings;
        line.waiting() < before
    }

    fn give_up(&mut self, waiting: &[usize]) {
        let (learned, rest): (Vec<Followed>, Vec<Followed>) = waiting
            .iter()
            .map(|line| self.followed(*line, Skipped::Waiting(*line)))
            .partition(|followed| followed.brings.container.tells());
        let (called, rest): (Vec<Followed>, Vec<Followed>) = rest
            .into_iter()
            .partition(|followed| followed.brings.value.tells());
        let mut settled = [learned, called, rest].into_iter();
        let settled = settled.find(|lines| !lines.is_empty());
        for Followed { line, brings } in settled.into_iter().flatten() {
            self.uses.lines[line].brings = brings;
        }
    }

    fn followed(&self, line: usize, skipped: Skipped) -> Followed {
        let using = &self.uses.lines[line];
        let viewer = Viewer::Module(using.module.clone());
        let query = Query { viewer, skipped };
        let RustImport { path, end, .. } = using.import;
        let brings = self.meanings(&using.module, path, &query).imported(*end);
        Followed { line, brings }
    }
}
