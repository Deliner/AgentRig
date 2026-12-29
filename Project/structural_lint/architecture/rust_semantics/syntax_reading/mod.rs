mod listed_paths;
mod macro_words;
mod text_groups;
mod type_parameters;
mod written_condition;

pub use listed_paths::{WrittenPath, written_paths};
pub use macro_words::{MACRO_RULES, MacroWords, plain, string, written};
pub use text_groups::{
    TextLine, is_a_module, items_in, lines_in, open_items, own_names_in, text_lines,
};
pub use written_condition::{
    applied_attributes, applies, attributes_of, condition_of, is_built, names_a_file,
};
