# State

## Focus

RIG-240, VAC 2: every remaining finding of the card. A merge and the rig's Git commands keep other people's work, and
the base receives only what the gate checked and, where needed, the user approved. The parts share types and do not
compile apart, so they are one VAC.

## Workspace

Branch: feature/RIG-240-safe-merge
Revision: 29649da
Project/target, build output left by an agent's cargo call, was moved to .cache/stray-project-target.

## Progress

92 findings are closed here, 3 were closed by VAC 1; p06.20 is closed for agents, while a user's own direct
`git commit --amend` can still store the empty State. Five outdated decisions are replaced by D284 to D288.
The wording of D179 and D191 is slightly behind the code; the Git hook with their marks is closed to agents.

## Verification

Before the decision marks moved: 854 tests and 2 of grammar_names passed. After: candidate lint and ledger pass. In a
throwaway workspace a commit breaking the test of a crate outside Project was refused, a sound one passed, and a direct
commit on the base was refused.

## Blockers

None.

## Next action

Record the acceptance of each criterion, archive the card, then pin the runtime. Merge only on the user's word.
