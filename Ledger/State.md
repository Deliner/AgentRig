# State

## Focus

RIG-228 VAC A: one table of rig commands, generated project recipes, `just sync`, `just list` in two groups.

## Workspace

Branch: feature/RIG-228-rig-commands
Revision: c8222f791a850bc5b661893efedaa261bc6d5d63

## Progress

Done: rig command table with `build` and `sync`; recipe generator writes `project.just` and refuses rig or invalid
names; `sync` writes only differing just files; shell guard reads the table; unconfigured rig commands explain where to
declare them; `list` shows rig and project groups; D262. The repository got only the `build` and `sync` recipes; its
own project commands stay in `development.just`, listed as a temporary setup difference.

## Verification

`just run test -- project_setup tool_registry agent_hooks command_runner`: 168 passed. `just candidate lint --root .`
and `just check --only memory` pass.

## Blockers

None.

## Next action

VAC B: commit guard refuses just files that differ from the configuration (AC3), AC2 approval tests, AC11 spellings.
Then `just propose-pin HEAD` before the repository adopts new settings.
