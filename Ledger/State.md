# State

## Focus

RIG-216 (Plan/RIG-216.md), mode master. VAC: `just skill NAME` prints a project skill and a blocking route lets a call
through only after that reading (AC9, AC4 mechanism, AC5; D247, I012).

## Workspace

Branch: feature/RIG-216-skill-read
Revision: dccfc1feafa932cde7c1efd9ebbd2392166669c8

Untracked drafts Ledger/Backlog/RIG-217…221, RIG-226 and RIG-227 are not selected and stay unstaged.

## Progress

Implemented: skills by name in shared/diagnostics, the `skill` command and recipe, readings recorded per session, agent
and context window, blocking routes held until the reading, route skills validated as readable by name.

## Verification

`just test agent_hooks project_config project_setup cli_dispatch shared project_memory`: 220 passed, before only
decision marker comments and prose changed. `just lint` and `just candidate memory-check` pass on the final content.

## Blockers

None. Hooks run the pinned runtime, so the new behaviour acts here only after `just propose-pin HEAD`.

## Next action

Commit this VAC. Then AC8 messages; AC2, AC3 and AC7 (`writes`, sandbox deny, missing paths, no opaque skill list);
AC6 `Reassessed:` line. At the end: results in the card, pin, blocking memory routes in `.agentrig/hooks.yaml` as a
proposal for `! just approve`, archive, `just feature-merge`.
