# State

## Focus

RIG-235, trial VAC: `Project/change_delivery/gate` follows the card's standard, converted by hand with unchanged
behavior.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: ef6b2d48583fcf3fca2e0296b990c46ea7bb89a6
Uncommitted: the gate directory with its tests and the modification time in `Project/shared/fs_with_context`.

## Progress

- `gate/mod.rs` is a table of contents; its code moved to `options.rs`, `run.rs`, `checked_files.rs` and `staged.rs`.
- One `Source` enum replaced the flags `staged`, `revision` and `base`, so the forbidden pair cannot be built.
- The clock left `staged.rs`: `fs_with_context` owns `Modified`, a modification time that is now or was recorded.
- The two gate tests that called inner code, `revision_export` and `affected_checks`, launch the program.

Left out: `lint` rules and the rest of the rig, which wait for the user's reading of the trial, and the move of
`Project/shared/testing`, which belongs to them.

## Verification

- `just test -- change_delivery::gate::`: 17 passed on the candidate. The same 17 passed on the runtime built before the
  change, `.cache/agentrig-before`.
- A script compared 29 answers of `check` of both runtimes, refusals and passing runs: no differences.
- The first commit attempt passed build, `candidate-lint`, `lint` and `ledger` and stopped at `rustfmt` on one line of
  a test. After the repair `just check --only rustfmt` and the two tests of that file pass. The other test groups have
  not run yet; the commit gate runs them.

## Blockers

None.

## Next action

Commit. Then let a new agent, which sees the card and the diff but not the author's reasoning, look for errors in this
branch, and show the user the converted gate, its findings and its cost before any `lint` rule is written.
