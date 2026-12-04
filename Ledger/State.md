# State

## Focus

On the user's word, save the discussion of commands as the unready Backlog card RIG-228 so that compaction loses
nothing. RIG-216 stays the selected card.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: e5503ec8d07c50472df337d769658c66804d7fd3

## Progress

RIG-216 is saved with the user's two decisions in e5503ec: AC6 asks for `just reassess`, and AC3 exempts commands
marked as creating sandboxes of their own. RIG-228 now holds the separation of rig and project commands, per-command
write directories and commands in the agent context at every window start.

## Verification

The commit gate of this VAC. RIG-216 AC6 code still follows the earlier criterion (D249).

## Blockers

RIG-228 is not selected: its Open section waits for the user. Nothing blocks RIG-216.

## Next action

Implement RIG-216 AC6 by `just reassess` with a successor of D249, then AC2 with AC7, AC3, and this repository's
blocking memory routes, which wait for `! just approve`.
