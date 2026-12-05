mod actionable_findings;
mod architecture;
mod clippy;
mod languages;
mod lint_files;
mod reporting;
mod rule_evaluation;
mod rule_identities;
// DECISION: D007
mod rule_set;
mod source_reading;
mod targeting;
#[cfg(test)]
mod tests;

pub use actionable_findings::Diagnostic;
pub(crate) use actionable_findings::print_diagnostics;
pub use architecture::{CargoLayout, Rooted, cargo_layout, cargo_modules};
pub use clippy::Clippy;
pub use lint_files::only_adds_rules;
pub use reporting::{
    Format, check, discovery, execute, failure, inspection, lint_structure, run, standalone,
};
pub use rule_evaluation::{Location, Mode, error_count};
pub use rule_identities::{Kind, Level, RUST_SEED, Structure};
pub use rule_set::capabilities::{RULE_KINDS, example_rule};
pub use targeting::file_discovery::maintained_files;
