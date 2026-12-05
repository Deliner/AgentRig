# State

## Focus

RIG-228: rig and project commands. VAC 4: tests of the git operations `just write` refuses (AC11).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 5b0c0d8b5590b042feb3a40c4bd6d64ea8a8ff06

## Progress

- VAC 1-3 committed: rig command table and `just sync` (D262), this repository's own recipes (D263), commit
  refusal of drifted just files (D264).
- VAC 4: a delivery test shows the existing subcommand list and denied flags refuse every spelling of AC11.
- Untracked Backlog drafts RIG-218-221, 226 and 227 are the user's unrelated work; never staged.

## Verification

- `just run test -- write_commands` passed (2); `just candidate-lint` passed before the marker was removed.

## Blockers

None.

## Next action

Make one `just approve` of a command change also regenerate the just files (AC2); then AC12.
