# State

## Focus

RIG-230 AC5: weakened lint settings and new lint exceptions wait for `just approve` in both modes (D261).

## Workspace

Branch: feature/RIG-230-folder-description
Revision: faea77618f8793ffb16f991a27d965ab9b67c65d
The untracked Backlog drafts RIG-218 to 221, 226 and 227 are unrelated work and stay unstaged.

## Progress

AC1 to AC4 are committed. AC5 is implemented: the tightening comparison in structural_lint/lint_files, the commit
guard in both modes, the repointed project configuration, the mode message, the skill text, tests and D261.

## Verification

Candidate lint, memory check and config-check pass. 577 tests of change_delivery, structural_lint, project_setup,
agent_hooks and shared passed; after them only decision markers changed. The commit gate runs next.

## Blockers

None.

## Next action

Commit AC5, run `just propose-pin HEAD`, record acceptance in the card results, archive the card and merge.
