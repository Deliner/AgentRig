# State

## Focus

RIG-216, assigned by the user, mode master. VAC: AC6, a complexity checkpoint is lifted by `just reassess` (D251
superseding D249); the conversation-record line and its readers are removed.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: abd4b1c20b6a2e222bfad116e3d6f28485392412

Untracked Backlog cards RIG-218, 219, 220, 221, 226 and 227 are not part of this VAC and stay unstaged.

## Progress

AC4 (without this repository's memory routes), AC5, AC8 and AC9 are committed; D250 keeps the diagnostics budget at 12.
This VAC implements AC6. AC10 is new in the card. RIG-228 and RIG-230 wait in Backlog, not selected; until RIG-230 is
delivered no lint setting, exception or budget is weakened without the user, and dependents findings are repaired in
code.

## Verification

`just test agent_hooks` (60 passed), `just test project_setup` (65 passed) and `just lint` pass on the working tree; the
README line the named-command test refused was repaired before the agent_hooks run that passed. `just reassess` has not
run live: the installed runtime is older until the branch pins one.

## Blockers

None.

## Next action

AC10 with AC3, then AC2 with AC7; propose this repository's blocking memory routes for `! just approve` after the pin;
propose-pin, archive the card and `just feature-merge`.
