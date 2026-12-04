# State

## Focus

RIG-216 AC6 and the full-refresh stop text of AC8: a checkpoint passes only after a `Reassessed:` line of the agent.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: ef06f05c0c1946ead90be137b9d144b3a723a1bf

## Progress

AC4 (without this repository's memory routes), AC5, AC8 (without the full-refresh stop) and AC9 are committed.
This VAC implements AC6 and the full-refresh stop of AC8 in Project/agent_hooks and records D249. AC6 row 2 holds
only on the retry after the one carrying the line in Claude Code, so it is not yet accepted.

## Verification

just test: 673 passed. just lint and rustfmt check passed. The Codex conversation record was not checked live.

## Blockers

AC3 waits for the user: under an outer macOS sandbox that denies writes, a child cannot apply another profile
(`sandbox_apply: Operation not permitted`, exit 71), so wrapping `just test`, `just candidate` or Codex breaks their
own sandboxes.
AC6 row 2 waits for the user: Claude Code writes the message of a call to the transcript after the PreToolUse hook,
so a line written together with the retry is seen only by the following retry.

## Next action

Ask the user about AC3 and AC6 row 2, then implement AC2 and AC7, and AC3 by the answer.
