# State

## Focus

RIG-230, mid-branch pin after the leaf exemption (D259); next the conformance of the rig to the limit of six.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: d1fff9a195e001f6df6b3793c2b747264ed0e832
Untracked Backlog cards RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work, set aside in the stash
`rig230-backlog` during the pin; restore with `git stash pop`.

## Progress

The installed and pinned runtime is d1fff9a: contracts have no zone or type, parent lines equal child purposes,
openness follows from code and a directory without dependencies of its own has no dependents limit.

## Verification

`just propose-pin HEAD` ran the whole gate on d1fff9a with 678 Rust tests passing.

## Blockers

None.

## Next action

Bring the eleven directories with more than six users and dependencies of their own into conformance:
command_runner, project_config, shared/diagnostics, shared/paths, shared/strict_yaml, shared/vcs, structural_lint,
languages, neutral_metrics, rust/exemptions and rule_identities. Then ignore `dependents`, then VAC 5 and VAC 6.
