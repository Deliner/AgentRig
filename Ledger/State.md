# State

## Focus

RIG-228, VAC11: `just sync` adds missing settings as new text (D272) and writes the running version as `runtime`
(D273).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 27a72eeac73f6cd57533d1e9221e08cc201222f4

## Progress

AC7, AC8, AC11, AC12 and the skill, link and registration rows of AC13 and AC14 committed earlier on this branch. This
VAC covers the new, kept and removed setting rows of AC14. Untracked Backlog drafts RIG-218–221, 226 and 227 are
unrelated work and stay unstaged.

## Verification

`just run test -- project_setup:: cli_dispatch:: project_config::`: 93 passed. `just candidate-lint` passed.
`just candidate sync` was not run on this repository: it would add `paths.service` and `capabilities` to
`.agentrig/project.yaml`.

## Blockers

None.

## Next action

Commit VAC11, then test the refused `init` of an installed project, check AC1, AC4–AC6 and AC9, write acceptance
records, propose-pin, feature-merge.
