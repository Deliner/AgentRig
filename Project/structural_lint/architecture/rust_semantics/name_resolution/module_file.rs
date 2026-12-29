use base_db::EditionedFileId;
use hir_def::{Lookup, MacroId, ModuleId, nameres::ModuleOrigin};
use ide_db::RootDatabase;
use std::iter::successors;

pub fn module_file(db: &RootDatabase, mut module: ModuleId) -> Option<EditionedFileId> {
    loop {
        let map = module.def_map(db);
        let data = &map[module];
        module = match &data.origin {
            ModuleOrigin::CrateRoot { definition } | ModuleOrigin::File { definition, .. } => {
                return Some(*definition);
            }
            ModuleOrigin::Inline { .. } => data.parent?,
            ModuleOrigin::BlockExpr { .. } => map.parent()?,
        };
    }
}

pub(super) fn macro_file(db: &RootDatabase, called: MacroId) -> EditionedFileId {
    let file = match called {
        MacroId::Macro2Id(called) => called.lookup(db).id.file_id,
        MacroId::MacroRulesId(called) => called.lookup(db).id.file_id,
        MacroId::ProcMacroId(called) => called.lookup(db).id.file_id,
    };
    file.original_file_respecting_includes(db)
}

pub(super) struct Route {
    pub declaring: ModuleId,
    pub asking: ModuleId,
}

impl Route {
    pub fn entered(&self, db: &RootDatabase) -> ModuleId {
        let declaring = from_the_root(db, self.declaring);
        let asking = from_the_root(db, self.asking);
        let pairs = declaring.iter().zip(&asking);
        let shared = pairs.take_while(|(one, two)| one == two).count();
        let near = shared.checked_sub(1).and_then(|last| declaring.get(last));
        let near = near.and_then(|module| module_file(db, *module));
        let mut below = declaring.iter().skip(shared);
        let entered = below.find(|module| module_file(db, **module) != near);
        entered.copied().unwrap_or(self.declaring)
    }
}

fn from_the_root(db: &RootDatabase, module: ModuleId) -> Vec<ModuleId> {
    let around = successors(Some(module), |module| {
        let map = module.def_map(db);
        map[*module].parent.or_else(|| map.parent())
    });
    let mut around = Vec::from_iter(around);
    around.reverse();
    around
}
