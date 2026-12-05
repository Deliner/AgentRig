# State

## Focus

RIG-231: the rig stops the agent for false reasons.

## Workspace

Branch: feature/RIG-231-false-stops
Revision: eeb844e9e66e2ed669ffceac04b95fc2457c9fa4
The untracked Backlog drafts of other cards are in the stash rig231-drafts; restore them after integration.

## Progress

AC1 and AC2 are committed (D274, D275). VAC AC3: an invalid configuration keeps the edit rights of the mode (D276),
and the repair skill says the same.

## Verification

agent_hooks::tests: 66 passed; the new mode test failed before the change.

## Blockers

None.

## Next action

Check READMEs and skills for contradictions, propose the pin, record acceptance, archive the card and merge.
