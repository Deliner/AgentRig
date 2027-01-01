# Gate checks and affected tests

`check` runs the configured checks over the worktree, `--staged` over the exported index and `--revision REV` over a
commit; `--only ID` selects one check. The pre-commit hook runs `check --staged`, and `feature-merge` runs the gate on
the integration candidate. Lint, ledger and `tools` checks always run in full, but a staged run leaves `tools` to the
merge. A run over an export ends with code 2 when its inputs changed meanwhile: the index or HEAD moved, or a check
edited the export or added a file to it that the exported ignore rules do not cover. A signal ends a run after the
check it reached, whatever code that check returns. A merge refuses a tree whose sparse checkout leaves files out.

The exported index holds what a commit of it would hold: a file only announced by `git add -N` is absent, a file that a
sparse checkout leaves out is present, and line endings and filters follow the staged `.gitattributes`. An index with
unresolved conflicts is refused.

A staged run keeps cargo builds between commits. It moves its export to the temporary path the previous staged run used,
so paths compiled into reused builds stay valid, and takes a new path when that one is unknown or already exists. At the
same path and with the same links and `.gitattributes` files, each exported file whose staged content is unchanged since
the previous staged run gets that run's modification time; any other file gets the current time. The commands build into
`<runtime>/staged/target` through `CARGO_TARGET_DIR`; worktree builds never write there, so an old time always means the
content that target was built from. A run takes this record at its start and leaves its own only when it ended on
unchanged inputs, so after an interrupted or refused run, or one that a clock set back shows as later, the next one
builds anew. Staged runs of one project wait for each other, and each removes its tree before the next one starts.

A command check runs its whole command unless it declares `affected` groups:

```yaml
- id: tests
  kind: command
  command: test
  skill: .agentrig/skills/repair/SKILL.md
  affected:
  - include: [src/lint/**, tests/lint/**]
    targets: [tests/lint]
  - include: [src/hooks/**, tests/hooks/**]
    targets: [tests/hooks]
  - include: [docs/**]
    targets: []
```

On commit, groups match the staged paths against the previous commit; on merge, after any rebase, every path changed
between the base branch and the feature head. Added, deleted and both sides of renamed paths participate. When every
changed path matches a group, the deduplicated union of targets is appended to the command as literal arguments,
interpreted from its working directory, and an empty union skips the command. Any unmatched path, or no groups, keeps
the full command; `check` and `check --revision` always do. This is an explicit impact map, not dependency or coverage
analysis: include consumer tests when a change can affect them.

The console prints `SELECT [id]` with the chosen targets. A run that narrows a check or leaves one to the merge is saved
with `selective: true` and never sets `full_gate_passed`; `feature-merge` needs only its selected gate to pass on
unchanged inputs. The command must accept arguments, includes must be nonempty valid globs and targets nonempty NUL-free
strings.

Keep pytest targets apart: a file beside a node inside it collects only that node, and other overlaps can drop cases.

`config-check`, and every gate before its first check, refuse an entry of `include`, of a check or of a group, that
selects no file of the project. An entry whose files do not exist yet is listed under `empty` beside its `include`, and
is refused there once it selects a file. The lint check of a gate refuses such entries of the lint rules the same way.

They refuse as well a check with tests, whose command runs `cargo … test` or `pytest` or which has groups, that does
not see a project file whose path its included Rust sources hold: the file is outside `include`, or the groups matching
it have no targets, leave out a test of that source or select none of the tests that its change runs. Nothing is run,
the code gives the paths: a literal or a `concat!` of literals in `include!`, `include_str!`, `include_bytes!`, relative
to the source, and in `fs::read`, `fs::read_to_string` and `File::open`, relative to the package;
`env!("CARGO_MANIFEST_DIR")` may start the `concat!`. A path through a symlink names the file it leads to. A path
built at run time, held by a constant, wrapped in a call such as `Path::new`, written with an escape such as a line
broken by `\` or read by another program is not seen, nor one read by an imported name that is renamed, comes by `*`
from a standard module or is taken from a module in another file; a `.rs` file that is not UTF-8 holds no path.

They also refuse the gaps a map leaves for a check whose command runs `cargo … test` or `pytest`; for another command
they print `UNCHECKED [id]`. Among the inventory files with that language's extension (`.rs` or `.py`) that the check's
include matches, they name each file that matches only groups without targets and each test that no target of the groups
matching it selects: a `test_*.py` or `*_test.py` file outside those target paths, resolved from the command's working
directory, or a Rust function marked `#[test]`, `#[rstest]` or a path ending in `test`, such as `#[tokio::test]`, whose
full path contains no target and is not the function whose case a target names. So `::` selects no function outside a
module of a crate root. The full path follows `mod` declarations and `#[path]` from the crate roots whose tests Cargo
runs for the packages (`--workspace`, `--exclude`, `-p`) and targets (`--lib`, `--test NAME` and the like;
`required-features` is not read) of the command, so `game::tests::` selects the tests of `native::host::game`. A file
with tests that none of them reaches is refused only when those crates could not be read whole, with the place left
unread, unless `::` covers it, another crate root reaches it, its own untested package has an unread place or it lies in
`tests/`, `examples/` or `benches/`; a test inside a macro call other than `proptest!` is not reported. A target that
names no module, test or path of the project is refused too. Repair by adding the path to a group whose targets exercise
it, or by mapping it to `::` or `.` when its consumers are unknown. A file that matches no group is not reported, since
it already runs the whole command.
