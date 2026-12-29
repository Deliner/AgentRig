mod listed_paths;
mod macro_words;
mod text_groups;
mod written_condition;

pub use listed_paths::{WrittenPath, written_paths};
pub use macro_words::{MacroWords, plain, string, written};
pub use text_groups::{TextLine, is_a_module, items_in, lines_in, text_lines};
pub use written_condition::{applied_attributes, condition_of, is_built, names_a_file};
