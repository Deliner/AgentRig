mod checks;
mod clippy_settings;
mod dependency_settings;
mod marks;
mod overrides;
mod revisions;
mod rules;
mod sides;

pub use revisions::{
    Marks, Revised, weakened_checks, weakened_clippy, weakened_lint, weakened_project,
    weakened_rust,
};
