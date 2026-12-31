mod local_names;
mod name_tree;
mod spelling;
mod stand_in;
mod written_names;
mod written_tokens;

pub use name_tree::EVERYTHING;
pub use stand_in::only_named;
pub use written_names::{STANDARD, WrittenNames, is_language};
pub use written_tokens::{Begins, Tokens};
