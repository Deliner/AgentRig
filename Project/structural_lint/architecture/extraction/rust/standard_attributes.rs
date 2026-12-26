const NAMES: &[&str] = &[
    "allow",
    "automatically_derived",
    "cold",
    "collapse_debuginfo",
    "crate_name",
    "crate_type",
    "debugger_visualizer",
    "deny",
    "deprecated",
    "doc",
    "expect",
    "export_name",
    "feature",
    "forbid",
    "global_allocator",
    "ignore",
    "inline",
    "instruction_set",
    "link",
    "link_name",
    "link_ordinal",
    "link_section",
    "macro_export",
    "macro_use",
    "must_use",
    "naked",
    "no_builtins",
    "no_implicit_prelude",
    "no_link",
    "no_main",
    "no_mangle",
    "no_std",
    "non_exhaustive",
    "panic_handler",
    "proc_macro",
    "proc_macro_attribute",
    "proc_macro_derive",
    "recursion_limit",
    "repr",
    "should_panic",
    "target_feature",
    "test",
    "track_caller",
    "type_length_limit",
    "used",
    "warn",
    "windows_subsystem",
];
const TOOLS: [&str; 3] = ["clippy::", "diagnostic::", "rustfmt::"];

const NAMING_NO_CODE: [&str; 6] = [
    "allow",
    "deny",
    "expect",
    "forbid",
    "instruction_set",
    "warn",
];

pub(super) fn names_no_code(path: &str) -> bool {
    NAMING_NO_CODE.contains(&path)
}

pub(super) fn standard(path: &str) -> bool {
    NAMES.contains(&path) || TOOLS.iter().any(|tool| path.starts_with(tool))
}
