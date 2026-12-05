# State

## Focus

RIG-230, VAC 3: a parent's line about a subdirectory equals the subdirectory's purpose (AC2). Authorized by the user:
deliver RIG-230, then RIG-228, autonomously.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 76c628ca4cbb4b48d125c90fa1fca33c78de7434
Untracked Backlog drafts RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work: never staged.

## Progress

VAC 1 (zone removal, D255) and VAC 2 (type removal, D256) are committed. VAC 3 adds the check with its test, aligns
the contracts and the test fixture and records D257.

## Verification

Candidate lint passed and `just run test -- structural_lint:: project_setup::` passed (418 tests) before the texts and
D257 were added; the commit gate runs next.

## Blockers

None.

## Next action

Commit VAC 3. Then VAC 4: openness computed from code (AC4) and the leaf and six-dependents budget (AC3) in the
candidate while `group` and `dependents` lines stay until the pin; refactor directories over the budget, then
propose-pin. Later: the strict contract schema (AC1) and the approval for softened lint settings (AC5).
