use super::{asked_names::Written, asker::Asker};
use crate::structural_lint::architecture::rust_semantics::name_resolution::guessed_place;

impl Asker<'_, '_> {
    pub fn learn_opened(&mut self, written: &Written<'_>) {
        let resolver = self.resolver(written);
        let db = self.semantics().db;
        let opened = resolver.and_then(|resolver| guessed_place(db, &resolver, &written.path));
        self.records().lacking.extend(opened);
    }
}
