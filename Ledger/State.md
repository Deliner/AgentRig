# State

## Focus

RIG-230 conformance, first move: path resolution belongs to `shared/fs_with_context`, so `shared/paths` is a leaf.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: c94a3103c2049f8e4f5ff54685aa58e0ba7ea2cd
Untracked Backlog cards RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work and stay unstaged.

## Progress

`resolve` and the link wrappers moved to `fs_with_context/symlinks.rs` with their tests. The leaves paths,
fs_with_context, console and calling_agent no longer declare budgets. The card is now a directory with the triage
table in `Ledger/Plan/RIG-230/results/dependents-triage.md`.

## Verification

Candidate lint is clean; `shared::fs_with_context::`, `agent_hooks::`, `project_memory::` and `project_config::`
tests passed (130). The commit gate checks the staged tree.

## Blockers

None.

## Next action

Make `shared/strict_yaml` a leaf by letting its callers read the file, then `shared/vcs`, `shared/diagnostics` and
`rule_identities` as the triage table names, then settle the six directories without a chosen exit.
