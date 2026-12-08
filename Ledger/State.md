# State

## Focus

RIG-214: the hooks stop a change of marked code until its decision or invariant is read (AC7, AC8).

## Workspace

Branch: feature/RIG-214-live-decisions
Revision: d415480

## Progress

The registry rules and lookup commands are committed. Marked regions, the content an edit leaves and the read records
per context window are implemented.

## Verification

just test and just lint pass; agent_hooks::tests::marks covers AC7 and AC8.

## Blockers

None.

## Next action

Pin the runtime and migrate the rig registry to the new format in one commit.
