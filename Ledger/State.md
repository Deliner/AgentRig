# State

## Focus

RIG-230 AC5 follow-up: prove the lint refusals come from the approval guard and let an unrecorded project
configuration wait for approval.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 7fd329363c354da55bd3543490525575b29c263d
The untracked Backlog drafts RIG-218 to 221, 226 and 227 are unrelated work and stay unstaged.

## Progress

AC1 to AC5 are committed. This change adds the guard message to every refusal assertion, cases for removed
exclusions and an unrecorded project configuration, and the presence check in the guard.

## Verification

Candidate lint passes and the 46 change_delivery::git tests pass on this content. The commit gate runs next.

## Blockers

None.

## Next action

Commit, run `just propose-pin HEAD`, record acceptance in the card results, archive the card and merge.
