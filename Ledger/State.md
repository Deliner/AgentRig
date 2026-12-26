# State

## Focus

RIG-247, eleventh VAC: repair of what the tenth review, of da79f3de, proved.
The set the user selected: RIG-247, 248, 249, 250, 251, 252, 254.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones, branch point fa987926f607c4faf9a7e9da85b36225530b111c.
Revision: da79f3de8f4cac3abefff22273890eb3d0a9c183 before this commit.

## Progress

- `fs_with_context/letter_case.rs` asks the names above the directory too, only on its own disk.
- `vcs/exclusion.rs` calls a rule nested only when its source is an ignore file between the root and the directory.

## Verification

- Two tests failed before the repair. 91 tests of init, clone, Git access, targeting, the file system and the runtime
  pass. `just lint` passes. The full suite did not run.
- The proofs of the review give 0 for `init` and `config-check`; 16 forms of the personal ignore file and of names
  without letters too; 250 random trees show no difference from Git. A disk that tells case apart was not available.
- The scenarios were compared with the tests on adeb3240 without a gap; the tests of I049 and I050 did not change since.

## Blockers

None.

## Next action

Eleventh review of the branch, then `results/` from `.tmp/RIG-247/acceptance.md` and `review.md`, `Invariant:` lines,
Defect and the archive. For the report: a merge also deletes untracked files in a nested `.tmp/`; in a sparse checkout
without the root `.gitignore` `init` writes a new one.
