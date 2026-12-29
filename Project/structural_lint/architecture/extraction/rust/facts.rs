use std::ops::Range;

#[derive(Debug)]
pub struct PropagatedCall {
    pub method: String,
    pub line: usize,
}

#[derive(Debug)]
pub struct PathVisibility {
    pub written: String,
    pub line: usize,
}

#[derive(Debug, Default)]
pub struct RustFacts {
    pub propagated_calls: Vec<PropagatedCall>,
    pub path_visibilities: Vec<PathVisibility>,
    // DECISION: D146
    pub test_code: Vec<Range<usize>>,
    pub test_items: Vec<Range<usize>>,
    pub names_others: bool,
}
