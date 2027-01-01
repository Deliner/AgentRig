mod crate_database;
mod crate_survey;
mod file_walk;
mod meaning;
mod name_asking;
mod name_resolution;
mod opened_names;
mod syntax_reading;
mod understanding;

pub use crate_database::{STANDARD, is_language};
pub use crate_survey::{ModulePaths, module_paths};
pub use meaning::{
    Embedded, Link, Meaning, Noted, Outside, Place, Project, TestCode, Unopened, WHOLE_FILE,
};
pub use understanding::understand;
