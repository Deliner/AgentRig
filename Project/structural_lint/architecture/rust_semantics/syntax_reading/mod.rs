mod listed_paths;
mod macro_words;
mod standard_attributes;
mod text_groups;
mod type_parameters;
mod written_condition;

pub use listed_paths::{Opens, WrittenPath, written_paths};
pub use macro_words::{MACRO_RULES, MacroWords, plain, spaced, string, written};
pub use standard_attributes::{is_a_tool, is_standard, tells_of_names};
pub use text_groups::{
    TextLine, is_a_module, items_in, lines_in, open_items, own_names_in, text_lines,
};
pub use written_condition::{
    applied_attributes, applies, attributes_of, condition_of, is_built, names_a_file,
};
