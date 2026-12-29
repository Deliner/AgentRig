mod crate_database;
mod file_walk;
mod meaning;
mod module_paths;
mod name_asking;
mod name_resolution;
mod opened_names;
mod syntax_reading;
mod understanding;

pub use crate_database::shown_owner;
pub use meaning::{Embedded, Link, Meaning, Place, Project, Unopened};
pub use module_paths::module_paths;
pub use understanding::understand;
