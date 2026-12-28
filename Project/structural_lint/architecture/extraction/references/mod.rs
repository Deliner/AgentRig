mod recorder;
mod reference;

pub use recorder::{ScopedName, Source, WrittenNames};
pub use reference::{
    Access, BareName, Brought, Generated, Namespace, PathEnd, PathVisibility, PropagatedCall,
    Reference, References, RustImport, RustItem, RustMacro, RustVariant, Target, WrittenIn,
};
