# State

## Focus

RIG-216, before the runtime pin: tests for the AC3 rows of the card that no test pinned.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: 5c16d4e3f5f99e2a8450171a85300dc44a990914

## Progress

`Project/command_runner/tests/routes.rs` now also pins a declared missing file, a missing routed directory, a write
under an edit-only route and Git named by the caller against Git inside a catalog command.

## Verification

`just test command_runner::tests::routes` passed (6); candidate lint passed. Linux bwrap arguments are not run here.

## Blockers

AC4 row on this repository's memory routes needs `block: true` in `.agentrig/hooks.yaml`, a standards file that only
the user's `just approve` lands.

## Next action

Commit, run `just propose-pin HEAD`, ask the user for `! just master`, then mark `own_sandboxes` in commands.yaml.
