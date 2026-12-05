# State

## Focus

RIG-230 conformance, third move: `shared/vcs` only asks Git and depends on no directory.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: f0de4f7b364ee50ea1545effb832572aa0decba4
Untracked Backlog cards RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work and stay unstaged.

## Progress

Revision export moved to `change_delivery/gate`, ignored removal to `change_delivery/git`, the directory walk to
`targeting/file_discovery`, whose budget line is gone. Path validation lists every component kind, so its D156
exception is gone.

## Verification

Candidate lint was clean before the budget line of `file_discovery` was removed; `shared::vcs::`, `change_delivery::`
and `structural_lint::` tests passed (425). Memory check passed. The commit gate checks the staged tree.

## Blockers

None.

## Next action

Make `shared/diagnostics` and `rule_identities` conform as the triage table names, then settle the six directories
without a chosen exit.
