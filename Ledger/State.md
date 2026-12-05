# State

## Focus

RIG-230: architecture.yaml only describes a directory and only the user weakens the lint standard (AC1-AC5).
Then RIG-228. This VAC finishes AC1 and AC3.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 595055cf1ec4c66a0253ad41e56a17cdf2522ee7
Untracked Ledger/Backlog drafts belong to the user: never stage them.

## Progress

Contracts hold only purpose, files and directories: dependents and group are refused as unknown fields, the
dependents limit is a fixed 6 for directories that depend on another, and the last group and dependents lines
are gone from the repository. D260 records it.

## Verification

Candidate lint clean; 484 structural_lint, change_delivery and project_setup tests pass; memory check passes.

## Blockers

None.

## Next action

AC5: a commit that weakens the lint settings is refused in slave and master until the user approves it.
