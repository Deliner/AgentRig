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
const TOOLS_IN_BRACKETS: [&str; 2] = ["arm::", "rustdoc::"];

pub(super) fn standard(path: &str) -> bool {
    NAMES.contains(&path) || TOOLS.iter().any(|tool| path.starts_with(tool))
}

pub(super) fn names_a_tool(path: &str) -> bool {
    let mut tools = TOOLS.iter().chain(&TOOLS_IN_BRACKETS);
    tools.any(|tool| path.starts_with(tool))
}
