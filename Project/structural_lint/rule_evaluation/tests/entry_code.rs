use super::findings;

const RULE: &str = "id: entry, kind: entry-code, target: file, include: ['**'], \
    extensions: [.rs], level: error";
const CODE: &str = "fn run() {}
struct Job;
const LIMIT: u8 = 1;
impl Job {}
macro_rules! job { () => {} }
mod inner {}
";

fn lines(path: &str, source: &str) -> Vec<Option<usize>> {
    let found = findings(&[(path, source)], RULE);
    found.into_iter().map(|(_, line, _)| line).collect()
}

#[test]
fn every_item_of_code_in_a_rust_entry_is_reported_at_its_line() {
    let expected = [1, 2, 3, 4, 5, 6].map(Some);
    assert_eq!(lines("jobs/mod.rs", CODE), expected);
    assert_eq!(lines("src/lib.rs", CODE), expected);
}

#[test]
fn a_table_of_contents_and_files_that_are_not_entries_are_accepted() {
    let table = "//! Jobs.
#![allow(dead_code)]
/// The job.
mod job;
#[cfg(test)]
mod tests;
// DECISION: D001
use job::Hidden;
/* open */
pub use job::Job;
";
    assert_eq!(lines("jobs/mod.rs", table), []);
    assert_eq!(lines("src/main.rs", CODE), []);
    assert_eq!(lines("jobs/job.rs", CODE), []);
}

#[test]
fn compiler_macro_functions_are_accepted_only_in_lib_rs() {
    let source = "#[proc_macro]
pub fn call(input: TokenStream) -> TokenStream { input }
#[proc_macro_derive(Job, attributes(job))]
pub fn derive(input: TokenStream) -> TokenStream { input }
#[proc_macro_attribute]
pub fn mark(a: TokenStream, b: TokenStream) -> TokenStream { b }
fn helper() {}
";
    assert_eq!(lines("src/lib.rs", source), [Some(7)]);
    assert_eq!(lines("jobs/mod.rs", source), [2, 4, 6, 7].map(Some));
}
