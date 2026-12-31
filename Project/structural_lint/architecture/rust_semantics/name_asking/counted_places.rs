use super::{asked_names::Written, asker::Asker, hearing::Heard};
use crate::structural_lint::architecture::rust_semantics::{
    meaning::Place,
    name_resolution::{
        FirstName, ImportLine, LinePlace, OwnFile, Question, first_name, is_one_word,
        line_by_a_crate,
    },
};
use base_db::EditionedFileId;
use hir_def::per_ns::Namespace;
use hir_expand::mod_path::PathKind;
use std::rc::Rc;

impl<'a> Asker<'_, 'a> {
    pub(super) fn own_file(&mut self, written: &Written<'_>) -> OwnFile {
        let body = self.sources.written_at(written.file, written.range).file_id;
        match written.path.kind {
            PathKind::Crate | PathKind::DollarCrate(_) | PathKind::Abs => OwnFile::Written(body),
            PathKind::Plain => {
                let caller = written.file.original_file_respecting_includes(self.db);
                let asks = body != caller && !is_one_word(&written.path);
                let given = asks.then(|| self.file_of_the_first_name(written, body));
                given
                    .flatten()
                    .map_or(OwnFile::OfTheModule, OwnFile::Written)
            }
            PathKind::Super(_) => OwnFile::OfTheModule,
        }
    }

    fn file_of_the_first_name(
        &mut self,
        written: &Written<'_>,
        body: EditionedFileId,
    ) -> Option<EditionedFileId> {
        match self.first_name(written, Namespace::Types)? {
            FirstName::OfACrate => Some(body),
            FirstName::ByALine(line) => {
                let LinePlace { file, range } =
                    line_by_a_crate(self.db, line, &mut self.module_lines)?;
                Some(self.sources.written_at(file, range).file_id)
            }
            FirstName::Local | FirstName::InScope | FirstName::Unseen => None,
        }
    }

    fn first_name(&mut self, written: &Written<'_>, space: Namespace) -> Option<FirstName> {
        let resolver = self.resolver(written)?;
        let question = Question {
            resolver: &resolver,
            path: written.path.clone(),
            space,
            hygiene: self.hygiene(written),
            line: written.line,
            last_writers: &[],
            judge: None,
        };
        Some(first_name(self.db, &question, &mut self.module_lines))
    }

    pub(super) fn counted_at(&mut self, written: &Written<'_>, heard: &Heard) -> Option<Place<'a>> {
        let place = self.place(written.file, written.range)?;
        let caller = written.file.original_file_respecting_includes(self.db);
        let in_its_own_file = self.file(caller) == Some(place.file);
        if in_its_own_file {
            return Some(place);
        }
        let first = self.first_name(written, heard.space)?;
        let call = self.call_place(written.file).unwrap_or(place);
        match first {
            FirstName::Local => None,
            FirstName::InScope => Some(call),
            FirstName::ByALine(line) => {
                let given = self.given_in_a_body(line);
                Some(given.map_or(call, |given| match given.file == place.file {
                    true => place,
                    false => given,
                }))
            }
            FirstName::OfACrate => Some(place),
            FirstName::Unseen if heard.answer.lines.is_empty() => Some(place),
            FirstName::Unseen => Some(call),
        }
    }

    fn given_in_a_body(&mut self, line: Rc<ImportLine>) -> Option<Place<'a>> {
        let LinePlace { file, range } = line_by_a_crate(self.db, line, &mut self.module_lines)?;
        self.place(file, range)
    }
}
