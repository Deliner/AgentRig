# State

## Focus

RIG-228, VAC9: `just sync` brings the rig's skills and Claude mods and restores a missing agent skill link (D270).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 5a698be69b30ae479a6ce2bdf34c7a0b0a72b2d9

## Progress

AC7, AC8, AC11, AC12 committed earlier on this branch. This VAC covers the skill rows of AC14 and the skill-link row
of AC13. Untracked Backlog drafts RIG-218–221, 226 and 227 are unrelated work and stay unstaged.

## Verification

`just run test -- project_setup::synchronization`: 8 passed. `just run test -- project_setup::` before the last test
fix: 72 passed, 1 failed (that synchronization test). `just candidate-lint` passed. `just candidate sync` was not run
on this repository.

## Blockers

None.

## Next action

Commit VAC9, then VAC10: `just sync` updates agent hook registrations (AC13) with an approve-wait test; then config
defaults and the remaining AC14 rows, AC9 check, acceptance records, propose-pin, feature-merge.
