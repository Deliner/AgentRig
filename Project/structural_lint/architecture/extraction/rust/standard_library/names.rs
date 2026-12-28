const STANDARD: [&str; 3] = ["std::", "core::", "alloc::"];

// DECISION: D136
pub fn origin(path: &str) -> Option<String> {
    let (name, suffix) = path.split_once("::").unwrap_or((path, ""));
    let owner = owner(name)?;
    Some(match suffix.is_empty() {
        true => format!("::{owner}::{name}"),
        false => format!("::{owner}::{name}::{suffix}"),
    })
}

fn owner(name: &str) -> Option<&'static str> {
    Some(match name {
        "String" | "ToString" => "std::string",
        "Vec" => "std::vec",
        "Box" => "std::boxed",
        "Default" => "std::default",
        "Option" => "std::option",
        "Result" => "std::result",
        "ToOwned" => "std::borrow",
        "Clone" => "std::clone",
        "Into" | "From" | "AsRef" | "AsMut" | "TryFrom" | "TryInto" => "std::convert",
        "Copy" | "Send" | "Sized" | "Sync" | "Unpin" => "std::marker",
        "Drop" | "Fn" | "FnMut" | "FnOnce" => "std::ops",
        "PartialEq" | "PartialOrd" | "Eq" | "Ord" => "std::cmp",
        "Iterator"
        | "IntoIterator"
        | "Extend"
        | "DoubleEndedIterator"
        | "ExactSizeIterator"
        | "FromIterator" => "std::iter",
        "Future" | "IntoFuture" => "std::future",
        "str" | "bool" | "char" | "i8" | "i16" | "i32" | "i64" | "i128" | "isize" | "u8"
        | "u16" | "u32" | "u64" | "u128" | "usize" | "f32" | "f64" => "core::primitive",
        _ => return None,
    })
}

pub fn standard_macro(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "format"
            | "format_args"
            | "print"
            | "println"
            | "eprint"
            | "eprintln"
            | "write"
            | "writeln"
            | "vec"
            | "matches"
            | "panic"
            | "unreachable"
            | "todo"
            | "unimplemented"
            | "cfg"
            | "env"
            | "option_env"
            | "include_str"
            | "include_bytes"
            | "column"
            | "compile_error"
            | "concat"
            | "dbg"
            | "file"
            | "line"
            | "module_path"
            | "stringify"
            | "thread_local"
    )
}

// DECISION: D105
pub fn standard_path(path: &str) -> bool {
    standard_macro(within_standard(path))
}

pub fn gives_its_names(path: &str) -> bool {
    within_standard(path) == "thread_local"
}

pub fn without_code(path: &str) -> bool {
    matches!(within_standard(path), "cfg" | "stringify")
}

fn within_standard(path: &str) -> &str {
    let path = path.trim_prefix("::");
    let mut names = STANDARD.iter().filter_map(|owner| path.strip_prefix(owner));
    names.next().unwrap_or(path)
}
