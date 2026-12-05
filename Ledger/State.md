# State

## Focus

RIG-228: rig and project commands. VAC 6: the user allows a refused git operation once with `just approve` (AC12).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: f4533a8f1866db139e4cc825f246347251a69802

## Progress

- VAC 1-5 committed: rig command table and `just sync` (D262), this repository's own recipes (D263), commit
  refusal of drifted just files (D264), tests of refused git operations (AC11), recipe renewal on approval (D265).
- VAC 6: git's arguments in `.cache/runtime/git-operation.json` run once on `approve` (D266); the refusal and the
  proposal skill name it. AC12 row 4 is covered by the existing hook test that refuses `just approve` to an agent.
- A forgotten operation file still runs at the next approval without proposed files, such as of a lint exception.
- Untracked Backlog drafts RIG-218-221, 226 and 227 are the user's unrelated work; never staged.

## Verification

- Tests of change_delivery, command_runner and agent_hooks::tests::shell passed (115); `just candidate-lint` passed
  after a later import spelling change in catalog_commands.

## Blockers

None.

## Next action

Commit VAC 6; then AC7 `writes` allow-list in the sandbox, AC8 session command list, AC13-AC14 in `sync`.
