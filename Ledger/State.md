# State

## Focus

RIG-228: rig and project commands. VAC 5: one `just approve` of a command change also renews its recipe (AC2).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: e8409d075163e0c17442a9a53ee6073f12705e8f

## Progress

- VAC 1-4 committed: rig command table and `just sync` (D262), this repository's own recipes (D263), commit
  refusal of drifted just files (D264), tests of refused git operations (AC11).
- VAC 5: `approve` renews just files that matched the previous configuration (D265); the proposal skill says so.
- Untracked Backlog drafts RIG-218-221, 226 and 227 are the user's unrelated work; never staged.

## Verification

- Tests of change_delivery, project_setup::synchronization and cli_dispatch passed (73); `just candidate-lint` passed.

## Blockers

None.

## Next action

Commit VAC 5; then AC12, the one-time approval of a forbidden git operation.
