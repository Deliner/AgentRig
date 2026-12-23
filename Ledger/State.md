# State

## Focus

RIG-235, repair of the gate errors 1-6 before the `lint` rules of the card. This VAC: error 5, the last of them.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: a34ae558235d167bf4c6076bd7a5c035e75a7815
Uncommitted: the repair of error 5 with its test, the gate README and the outcome in the card's `results/meaning.md`.

## Progress

- Repaired before this VAC: 1 and 2 in `9781b6a`, 3 and 6 in `34af169`, 4 in `a34ae55` with D283. Error 7 stays by the
  user's word.
- Error 5: a staged run that leaves `tools` to the merge is saved as selective, so its evidence claims no full pass. A
  check without selected files still leaves the pass full, since the full gate skips it too.

## Verification

- `change_delivery::gate::`, `command_runner::tool_registry::`, `project_memory::check_evidence::`: 34 tests passed. The
  new test failed on the earlier code with `full_gate_passed: true`.
- `f4_skipped_tools.sh` of `.cache/review/scripts` on the candidate: `selective: true`, `full_gate_passed: false`.
- `matrix.sh` (61 commands) and `merge_matrix.sh` (26 commands) against the runtime from before the card: the logs
  differ only where a repaired error showed and in what follows from it.
- Candidate lint and rustfmt: no findings.

## Blockers

None.

## Next action

Run the candidate's `check --staged` on this repository, then `just propose-pin HEAD`, so that the repaired gate judges
the rest of the card. Then report to the user, who has not yet answered two questions: RIG-237 as a card and the `Path`
methods in AC5. No `lint` rule of the card is written before the user has seen the result.
