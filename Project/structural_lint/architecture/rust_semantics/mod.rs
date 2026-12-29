mod crate_database;
mod crate_survey;
mod file_walk;
mod meaning;
mod name_asking;
mod name_resolution;
mod opened_names;
mod syntax_reading;
mod understanding;

pub use crate_database::shown_owner;
pub use crate_survey::{ModulePaths, module_paths};
pub use meaning::{Embedded, Link, Meaning, Noted, Place, Project, Unopened};
pub use understanding::understand;
