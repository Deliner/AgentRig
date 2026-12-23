# State

## Focus

Maintenance the user asked for in the branch of RIG-235: the hook allows the `Workflow` tool. In parallel the audit of
the rig's code by many agents, also the user's request.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: 60e455828b451852dcf714ec696debb4a4af4d55
Uncommitted: `Project/agent_hooks/tools.rs` and its test.

## Progress

- `Workflow` and `StructuredOutput`, through which its agents return results, are in the list of passive tools. D200
  stays: the list is closed and an unknown tool is refused. Commands and edits of the agents reach the hook themselves.
- Audit: brief, 106 tasks, results and `status.py` are in `.cache/audit`, ignored by Git. 16 agents are started, no
  result is read yet.

## Verification

- `agent_hooks::tests::tools`: 5 tests passed.

## Blockers

None.

## Next action

`just propose-pin HEAD`, commit the pin, then try a small workflow. Then run the remaining audit tasks, merge the
findings, have other agents verify them and report. The user has not yet answered whether AC5 of RIG-235 also closes the
`Path` methods that reach the disk, and whether RIG-237 becomes a card.
