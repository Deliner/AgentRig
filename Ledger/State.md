# State

## Focus

RIG-230, VAC 2: remove the `type` field of directory contracts and the `feature_root` setting with the type checks.
Authorized by the user: deliver RIG-230, then RIG-228, autonomously.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 39081c2ea5c0eb7349ad4fd3b33317b0d1e4a3be
Untracked Backlog drafts RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work: never staged.

## Progress

VAC 1 (zone removal, D255) is committed. VAC 2 removes `type`, `feature_root`, the feature checks and their tests,
the init line, the `type` lines of every contract and the texts; D256 supersedes D044 and D189's feature root clause.

## Verification

Run before the commit: candidate lint, rustfmt and the commit gate.

## Blockers

None.

## Next action

Commit VAC 2. Then VAC 3 (RIG-230 AC2): compare each parent line about a subdirectory with the child's purpose and
align the contracts. Later VACs: openness from code and the leaf limit, propose-pin, the strict contract schema, the
approval for softened lint settings.
