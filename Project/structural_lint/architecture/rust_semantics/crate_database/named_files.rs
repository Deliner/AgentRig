use crate::structural_lint::architecture::rust_semantics::meaning::{Project, folder, normal};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct AskedFile<'a> {
    pub asker: &'a Path,
    pub written: String,
}

#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(super) struct NamedFile<'a> {
    pub file: &'a Path,
    pub asked: AskedFile<'a>,
}

#[derive(Default)]
pub struct NamedFiles<'a>(BTreeMap<&'a Path, BTreeSet<NamedFile<'a>>>);

impl<'a> NamedFiles<'a> {
    pub fn learn(
        &mut self,
        project: Project<'a>,
        root: &'a Path,
        asked: &BTreeSet<AskedFile<'a>>,
    ) -> bool {
        let named = self.0.entry(root).or_default();
        let known = named.len();
        named.extend(asked.iter().filter_map(|asked| {
            let path = normal(&folder(asked.asker).join(&asked.written));
            let (file, _) = project.texts.get_key_value(&path)?;
            let asked = asked.clone();
            Some(NamedFile { file, asked })
        }));
        named.len() > known
    }

    pub(super) fn of(&self, root: &Path) -> impl Iterator<Item = &NamedFile<'a>> {
        self.0.get(root).into_iter().flatten()
    }

    pub(super) fn reached(&self, project: Project<'a>, root: &Path) -> BTreeSet<&'a Path> {
        let texts = project.texts.keys().map(|file| file.as_path());
        let inside = texts.filter(|file| file.starts_with(folder(root)));
        inside
            .chain(self.of(root).map(|named| named.file))
            .collect()
    }
}
