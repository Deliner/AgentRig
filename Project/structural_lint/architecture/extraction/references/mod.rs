mod recorder;
mod reference;

pub use recorder::{ScopedName, Source, WrittenNames};
pub use reference::{
    Access, BareName, Namespace, PathEnd, PathVisibility, PropagatedCall, Reference, References,
    RustImport, RustItem, RustMacro, Target, WrittenIn,
};
