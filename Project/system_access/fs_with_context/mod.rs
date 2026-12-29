// DECISION: D290
mod contained;
mod file_operations;
mod letter_case;
mod modification_time;
mod path_errors;
mod symlinks;
#[cfg(test)]
mod tests;

pub use contained::{granted, relative, rooted, traced};
pub use file_operations::{
    Move, create_dir_all, file_metadata, first_line, lock, metadata, open, open_with, read,
    read_dir, read_text, read_to_string, remove_dir, remove_dir_all, remove_file, rename,
    set_permissions, symlink, try_exists, try_lock, write,
};
pub use letter_case::ignores_case;
pub use modification_time::{Modified, set_modified};
pub use path_errors::{Error, Result, file, present};
pub use std::fs::{File, OpenOptions, Permissions};
pub use std::os::unix::fs::PermissionsExt;
pub use symlinks::{Trace, canonicalize, read_link, resolve, symlink_metadata};
