# State

## Focus

RIG-230, authorized with RIG-228 after it, autonomously. VAC: shared/diagnostics and structural_lint/rule_identities
meet the dependents limit of 6.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 7a4f916312af0fb328c4bd2b088d62e01d74057a
Untracked Ledger/Backlog drafts RIG-218..221, 226, 227 are the user's work and stay unstaged.

## Progress

diagnostics only declares guidance, named_skills and rerun_command. The finding record moved to
structural_lint/actionable_findings, the severity level to rule_identities, which is now a leaf. A catalog run with
its failed-check guidance moved to cli_dispatch/catalog_run.rs. Application links and the impact map follow.

## Verification

just candidate lint --root . passes. just run test -- structural_lint:: cli_dispatch:: agent_hooks:: command_runner::
passed 459 tests.

## Blockers

None.

## Next action

Commit, then the next directory over the limit from Ledger/Plan/RIG-230/results/dependents-triage.md.
