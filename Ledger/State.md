# State

## Focus

RIG-229: a project declares its own agent hooks and the rig runs them. One VAC with the card's archive.

## Workspace

Branch: feature/RIG-229-project-hooks
Revision: bedc18d13091a5b6e16ea207e4447759d698467d

## Progress

Hooks declared in `.agentrig/hooks.yaml` run after the rig allows a call, their named files are protected, D280 is
recorded and the card is archived with its acceptance.

## Verification

The full `just test` passed (724 tests); `just lint` and the commit gate check the final content.

## Blockers

None.

## Next action

Commit, `just run propose-pin -- HEAD`, commit the pin, `just feature-merge`; then RIG-214 and RIG-218 from Plan.
