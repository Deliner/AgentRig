# State

## Focus

RIG-228 (rig and project commands, sync, one-time user approval); VAC 8 makes `writes` the only paths a command
writes (AC7, D268).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 2e868621f93e1cddc3d02f6b8851ca79ac98f729

## Progress

- Committed: VAC 1-3 rig command table, own recipes and drift guard (D262-D264), VAC 4 AC11 tests, VAC 5 recipe
  renewal on approve (D265), VAC 6-7 one-time git operation (D266, D267).
- This VAC: sandbox variant for a listed command on macOS and Linux, path resolver for project, absolute and `~/`
  entries, missing entries created, configuration refusals, explanation after a failed run, doctor, README, tests.

## Verification

- `just run test -- command_runner:: agent_hooks::tests:: project_config:: project_setup::`: first run failed two
  background tests at job-start with "No such file or directory"; those alone and the same selection then passed
  (186). Cause not established. After it only a named condition, a README line and a D254 marker changed.
- `just candidate-lint` and `just check --only memory` passed.
- The Linux sandbox branch is not compiled or run on this machine.

## Blockers

None.

## Next action

Commit, then AC8 (session command list, context mark with limit 16, init AGENTS.md without the list), AC13, AC14,
acceptance records, propose-pin and feature-merge.
