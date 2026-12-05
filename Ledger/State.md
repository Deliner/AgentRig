# State

## Focus

RIG-231: the rig stops the agent for false reasons.

## Workspace

Branch: feature/RIG-231-false-stops
Revision: 03f7700fb1f5a7015e79213429e6446825477624
The untracked Backlog drafts of other cards are in the stash rig231-drafts; restore them after integration.

## Progress

VAC AC1: the Claude Code context size comes from a response's own last request (D274).

## Verification

agent_hooks::tests::reminders: 8 passed; the new test failed before the change.

## Blockers

None.

## Next action

AC2: an unbalanced quote inside an argument alone must not refuse a call. Then AC3.
