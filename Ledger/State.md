# State

## Focus

RIG-235, repair of the gate errors 1-6 before the `lint` rules of the card. This VAC: errors 3 and 6.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: 9781b6ac26b43a961653fb9a78eab619299ccbe9
Uncommitted: the repair of errors 3 and 6 with its tests and the gate README.

## Progress

- The errors are numbered in the card's `results/meaning.md`. The user agreed to repair 1-6 in separate commits of this
  branch and to leave 7. Errors 1 and 2 are committed in 9781b6a.
- Errors 3 and 6: the gate and the commit guard of generated files export the tree that `git write-tree` names, through
  a private index and with the export as the work tree. The build record comes from that tree, not from a later index.
- The run is divided by source: `worktree`, `index` and `revision` in `gate/run.rs`.
- The test of the removed `export_index` went with it; staged tests through the program cover the same facts.

## Verification

- `change_delivery::gate::`, `shared::vcs::`, `project_setup::tests::delivery::`: 30 tests passed. The four new tests
  failed on the earlier code: an announced file, a sparse checkout, unstaged attributes, an unresolved conflict.
- `f7_intent_to_add.sh`, `f8_exports.sh`, `f1_two_runs.sh` and `f5c_commit_forms.sh` of `.cache/review/scripts` on the
  candidate: errors 1, 2, 3 and 6 do not occur; the reuse after staged attributes, error 4, still does.
- Candidate lint and rustfmt: no findings.

## Blockers

None.

## Next action

Error 4: a changed link or `.gitattributes` must drop the recorded times. Then error 5: skipped `tools` as selective
evidence. Then report to the user; no `lint` rule of the card is written before that.
