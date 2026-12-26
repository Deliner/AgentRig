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
        let settled = match learned.is_empty() {
            true => rest,
            false => learned,
        };
        for Followed { line, brings } in settled {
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
