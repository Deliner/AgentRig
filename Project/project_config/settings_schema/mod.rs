mod access;
pub mod arguments;
mod capabilities;
mod checks;
mod config;
mod config_files;
mod flag;
mod key;
mod shell_areas;
mod validation;
pub use access::Access;
pub use arguments::Arguments;
pub use capabilities::Capabilities;
pub use checks::{AffectedTests, Check, CheckKind};
pub use config::{
    Command, Config, Hooks, Lifetime, Oracle, Paths, Program, Removed, Route, RouteEvent, Runner,
    Rust, Tools, VERSION, View, Views,
};
pub use config_files::{FILE, files, module, project_root, read, relative, rooted, sources};
pub use flag::Flag;
pub use key::Key;
pub use shell_areas::{Area, Kind};
// DECISION: D005
pub use crate::shared::vcs::Settings as Git;
