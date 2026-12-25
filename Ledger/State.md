# State

## Focus

RIG-238, the journal of errors found after a merge. VAC: a card may carry the section Defect, and the skills say
when it is written, what it holds and on what evidence an agent proposes a new rule.

## Workspace

Branch: feature/RIG-238-defect-journal
Revision: 26fbd92

## Progress

- `card_text.rs`: Defect is the last optional section; empty or out of order it is refused as the others are.
- edit-backlog: sections on the journal and on evidence for a rule; edit-plan and execute-plan-feature point there.
- The set selected by the user goes on after this card: 211, 212, 239, 234, 207.

## Verification

- `just test project_memory::tests::cards`: 12 passed; two of them failed before the code changed.
- `just lint`: exit 0.
- New project made by `init`, a card with Defect archived: the old program refuses it, the new one passes.

## Blockers

None.

## Next action

Commit, have a new agent review the branch, write results/ of the card, archive it, move the pin and merge.
