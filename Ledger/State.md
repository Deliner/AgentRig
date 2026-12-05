# State

## Focus

RIG-228 (rig and project commands, sync, one-time user approval); VAC 7 closes two gaps of the AC12 approval (D267).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 39e8813623ca4639d425135225105473dc07efaa

## Progress

- Committed: VAC 1-3 rig command table, own recipes and drift guard (D262-D264), VAC 4 AC11 tests, VAC 5 recipe
  renewal on approve (D265), VAC 6 one-time git operation (D266).
- This VAC: approve refuses inside a catalog command and runs a proposed git operation only while no proposed file,
  protected change or new lint exception waits; negative tests; propose-protected-change skill; D267.

## Verification

- `just run test -- change_delivery:: command_runner:: agent_hooks::tests::shell`: 116 passed; after it one type
  annotation was added in approval.rs.
- `just candidate-lint` passed after that annotation.

## Blockers

None.

## Next action

Commit, then AC7: a command that lists `writes` may write only there (successor of D254, planned D268); then AC8,
AC13, AC14, acceptance records, propose-pin and feature-merge.
