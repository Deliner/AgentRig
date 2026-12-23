# State

## Focus

RIG-235, repair of the gate errors 1-6 before the `lint` rules of the card. This VAC: errors 1 and 2.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: 2c932611b0bbeaaa195f66bd9a60226432c02e5a
Uncommitted: the repair of errors 1 and 2 with its tests and the gate README.

## Progress

- The errors are numbered in the card's `results/meaning.md`. The user agreed to repair 1-6 in separate commits of this
  branch and to leave 7.
- Errors 1 and 2: a run over the index takes the record of its builds at the start, ends with code 2 when its inputs
  changed, and leaves its own record only after unchanged inputs. An unknown check is refused before the lock is taken.
- The tests of reused builds moved to `gate/tests/staged_builds.rs`.

## Verification

- `change_delivery::`, `project_memory::check_evidence::`, `project_setup::tests::delivery::`: 78 tests passed. The two
  new ones failed on the earlier code, and the second half of each failed with the refusal alone.
- `f1_two_runs.sh`, `f5_commit_race.sh`, `f5b_fixing_check.sh` and `f5c_commit_forms.sh` of `.cache/review/scripts` on
  the candidate: the broken code is refused in every case; the runtime from before the card still accepts it.
- Candidate lint and rustfmt: no findings.

## Blockers

None.

## Next action

Errors 3 and 6: export the tree that `git write-tree` names, for the gate and for the commit guard of generated files,
and take the build record from that tree. Then error 4: links and `.gitattributes` in the record. Then error 5: skipped
`tools` as selective evidence. Then report to the user; no `lint` rule of the card is written before that.
