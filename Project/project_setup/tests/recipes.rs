// DECISION: D201
use crate::shared::testing::tests::{Run, configure, hermetic, initialized, run};
use std::path::Path;

const ECHOING_READ: &str = "read:\n  purpose: Print words\n  argv: []\n  accepts_args: true\n  access: read-only\n  programs:\n    echo: {}\n";

fn just(root: &Path, args: &[&str]) -> Run {
    run(hermetic("just").args(args).current_dir(root), "")
}

#[test]
fn recipes_run_on_the_project_of_their_justfile_whatever_root_the_words_name() {
    let (_project_temp, project) = initialized();
    let (_other_temp, other) = initialized();
    configure(&other, "commands", ECHOING_READ);
    let echoed = just(&other, &["read", "echo", "moved"]);
    assert_eq!(echoed.stdout, "moved\n", "{}", echoed.output());
    let other_root = other.to_str().unwrap();
    let moved = just(&project, &["read", "echo", "--root", other_root, "moved"]);
    let given_to_the_program = format!("--root {other_root} moved\n");
    assert_eq!(moved.stdout, given_to_the_program, "{}", moved.output());
}
