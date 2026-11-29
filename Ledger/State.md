# State

## Focus

RIG-210 in Plan/: card sections and readiness before Plan/. VAC B: after this change edit-backlog and edit-plan
describe the card sections, criteria with scenarios, Materials, readiness for Plan/, the gap list and the blind reading
with its task verbatim, and execute-plan-feature takes Goal, Criteria, Out of scope and Constraints as the contract;
verify through a search for the prior sections in the skills and a comparison of the stored task with RIG-210 AC5.

## Workspace

Branch: feature/RIG-210-card-sections
Revision: a12e663cee8a5211f778be65049b4e15c21810b2
VAC B is uncommitted on this revision.
Installed and pinned runtime: 55fb324; consent holds while RIG-140 or RIG-210 stays in Plan/.

## Progress

- VAC A, a12e663: the memory check reads the new sections, checks readiness when a card enters Plan/ and keeps the
  prior sections in Archive/ (D245).
- VAC B: the three skills describe RIG-210 AC1 to AC5; D245 links them.
- Remaining: AC6 translation of the open cards, propose-pin, acceptance.

## Verification

- The prior sections remain in the three skills only for archived cards, in edit-plan.
- edit-plan holds the AC5 task character for character as RIG-210 gives it.
- `just check --only memory` with the installed runtime: PASS.

## Blockers

- AC6: RIG-112, RIG-126 and RIG-215 have no bounds to carry into Out of scope, which must not be empty, while AC6 keeps
  the words; RIG-140 in Plan/ also needs the new sections, which AC6 names only for Backlog/.
- The gate runs the installed runtime, so the translated cards can be committed only together with the pin.

## Next action

Commit VAC B, then record the AC6 blocker and the retained branch in RIG-210's results/ and report it.
