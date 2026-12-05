# State

## Focus

RIG-228, VAC10: `just sync` brings the agent hook registrations to the rig version's and keeps project entries (D271).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: b7142a313df651b98100419adeda74b531df54dd

## Progress

AC7, AC8, AC11, AC12 and the skill rows of AC13 and AC14 committed earlier on this branch. This VAC covers the
registration rows of AC13. Untracked Backlog drafts RIG-218–221, 226 and 227 are unrelated work and stay unstaged.

## Verification

`just run test -- project_setup::`: 76 passed, then one unused import was removed and `just candidate-lint` passed.
`just candidate sync` was not run on this repository.

## Blockers

None.

## Next action

Commit VAC10, then config defaults (AC14 new setting), tests for the remaining AC14 rows, AC9 check, acceptance
records, propose-pin, feature-merge.
