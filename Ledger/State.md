# State

## Focus

RIG-230, lint conformance: open the command runner into catalog commands, jobs, sandbox and tool registry,
so no directory of it is used by more directories than the limit allows.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 3cc76aa47cae4e883ef58a582b6aceebd389042b
Untracked Backlog drafts are unrelated user work and stay unstaged.

## Progress

`command_runner/mod.rs` only declares parts; the catalog files moved to `catalog_commands/`, the sandbox to
`sandbox/mod.rs`; `Sandboxing::collecting_unconfined` replaces three copies of one literal; consumers,
contracts and decision links follow. Measured users: catalog commands 5, jobs 5, sandbox 4, registry 2.

## Verification

Candidate lint reports no finding; tests of command_runner, agent_hooks, change_delivery, project_setup,
project_memory and cli_dispatch passed (278). Memory check passed. The commit gate is the remaining check.

## Blockers

None.

## Next action

Commit this change; then open the structural lint facade, the last directory over the limit.
