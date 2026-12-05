# State

## Focus

RIG-230, VAC 4b first half: a directory that depends on no other project directory has no dependents limit (AC3, D259).

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 3c5b4d0717f8bd9bcae03fa73e89c53fddcfb18a
Untracked Backlog cards RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work and stay unstaged.

## Progress

The leaf exemption is in the candidate. Declared `dependents` budgets still apply to every other directory, because the
installed runtime enforces them and would refuse the moves that remove them.

## Verification

`structural_lint::` and `project_setup::` tests passed (423). The commit gate checks the staged tree.

## Blockers

None.

## Next action

`just propose-pin HEAD`. Then bring the eleven non-leaf directories with more than six users into conformance:
command_runner, project_config, shared/diagnostics, shared/paths, shared/strict_yaml, shared/vcs, structural_lint,
languages, neutral_metrics, rust/exemptions and rule_identities. Only then ignore `dependents`. VAC 5 and 6 follow.
