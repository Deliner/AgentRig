# State

## Focus

RIG-247, twelfth VAC: repair of what the eleventh review, of 88eef44d, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: 88eef44d11fd3da91244958e20fd6aa744a3b4f7 before this commit.

## Progress

- `IgnoreRules` in `vcs/exclusion.rs` carries the root line still to be added and answers for it in `files` and
  `unignored`; the filter `hide` of `project_setup/bundle/project_files.rs` is gone. A submodule named `.tmp` passes.
- `letter_case.rs` is asked only for a directory without Git and skips an entry that vanished meanwhile.
- The draft RIG-260 holds an older error: `init` stops at its last step when a tracked file became a directory.

## Verification

- The submodule case failed before the repair. 91 tests of init, clone, Git access, targeting, the file system and the
  runtime pass. `just lint` passes. The full suite did not run.
- 283 random trees, 26 edge trees and the race of the review (0 false refusals of `doctor` in 80 runs) pass. The race
  has no test of its own: a vanishing file cannot be staged without a seam in the product.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Twelfth review of the branch, then `results/` from `.tmp/RIG-247/acceptance.md` and `review.md`, `Invariant:` lines,
Defect and the archive. For the report: a merge also deletes untracked files in a nested `.tmp/`; in a sparse checkout
without the root `.gitignore` `init` writes a new one.
