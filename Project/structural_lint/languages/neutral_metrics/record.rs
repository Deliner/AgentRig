use crate::structural_lint::rule_identities::{Measurement, Pair};
use crate::structural_lint::source_parsers::Exception;
use crate::structural_lint::source_reading::Project;
use std::collections::BTreeSet;

// DECISION: D156
// DECISION: D229
#[derive(Clone, Copy)]
pub struct Context<'a> {
    pub pairs: &'a [Pair],
    pub project: &'a dyn Project,
}

#[derive(Default)]
pub struct Analysis {
    pub measurements: Vec<Measurement>,
    // DECISION: D156
    pub mixed_junctions: Vec<usize>,
    pub parse_error: Option<usize>,
    // DECISION: D222
    pub exceptions: Vec<Exception>,
    pub lifted: BTreeSet<usize>,
}
