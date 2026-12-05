# State

## Focus

RIG-228: rig and project commands. VAC 3: a commit whose just files differ from the configuration is refused (AC3).

## Workspace

- Branch: feature/RIG-228-rig-commands
- Revision: 8a2eb0a466a9b1e1f4fe4b21a60ab928414bb9e9

## Progress

- VAC 1-2 committed: table of rig commands, `just sync`, two groups (D262); this repository generates its own
  recipes, the installer recipe runs without the rig (D263).
- VAC 3: `guard-commit` compares staged just files with the staged configuration (D264); delivery fixtures that
  change commands now run `sync`; AC2 slave refusal also names project.just.
- Do not hand-edit `.agentrig/just/*.just`: the runtime pinned at the end will refuse a drifted commit.
- In mode slave a project command now needs approval twice when proposed: the catalog, then the synced recipe.
- Untracked Backlog drafts RIG-218-221, 226 and 227 are the user's unrelated work; never staged.

## Verification

- `just candidate-lint` passed; tests of change_delivery, project_setup and cli_dispatch passed (136).

## Blockers

None.

## Next action

Commit VAC 3; then AC11 tests of refused git operations, AC12 one-time approval of a forbidden git operation.
