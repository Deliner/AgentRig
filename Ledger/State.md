# State

## Focus

RIG-230, VAC 4a: a directory is open to `entry-bypass` only by its own code (AC4, D258).

## Workspace

Branch: feature/RIG-230-folder-description
Revision: b0d0f9c694e6c1fb6b509be9bb350c69fa922c3a
Untracked Backlog cards RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work and stay unstaged.

## Progress

Openness is computed from `mod.rs` and the files beside it; `group` in a contract is read and ignored. `resolved` is
its own directory, `shared/testing` has a declaring `mod.rs` and callers use `shared::testing::tests`. `group` lines
stay until the new runtime is pinned, because the installed lint still reads them.

## Verification

Candidate lint of the tree passed; `structural_lint::` and `project_setup::` tests passed (421) before the last text
edits. The commit gate checks the staged tree.

## Blockers

None.

## Next action

VAC 4b (AC3): a directory that depends on no other project directory has no dependents limit, every other directory
the fixed limit 6; then `just propose-pin HEAD`, VAC 5 strict contract fields (AC1), VAC 6 lint softening (AC5).
