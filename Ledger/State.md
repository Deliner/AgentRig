# State

## Focus

RIG-210 in Plan/: card sections and readiness before Plan/. Plan-only VAC: after this change RIG-140, deferred by the
user, lies in Backlog/ with its blocker record, and RIG-210's results/ gives the resume order that the pin allows;
verify through `just check --only memory`.

## Workspace

Branch: feature/RIG-210-card-sections
Revision: 5a6aa3563421e6ff481635d0ba3d9dbfd5bd725f
The plan-only VAC is uncommitted on this revision.
Installed and pinned runtime: 55fb324; consent holds while RIG-210 stays in Plan/.

## Progress

- a12e663: the memory check reads the new sections, checks readiness when a card enters Plan/ and keeps the prior
  sections in Archive/ (D245).
- aba697e: edit-backlog, edit-plan and execute-plan-feature describe RIG-210 AC1 to AC5; D245 links them.
- 5a6aa35: RIG-210's results/ records the AC6 blocker, the options and the retained branch.
- This VAC: RIG-140 moves to Backlog/ unchanged, its results/ keep the AC2 blocker and the retained branch
  feature/structure-reference-rank; no After line names it.
- Not done: the AC6 translation, propose-pin, acceptance, the move to Archive/ and the merge.

## Verification

- The commit gate passed for 5a6aa35.
- `just check --only memory` with the installed runtime on this VAC: PASS.
- Under consent propose-pin requires a clean tree at HEAD and runs the branch gate of the installed runtime before it
  installs and pins HEAD (Project/change_delivery/git/consent.rs).

## Blockers

- AC6 contradicts AC1 and the first scenario of AC3: RIG-112, RIG-126 and RIG-215 have no bounds to carry into the
  required Out of scope. The user asked to see option a), Out of scope texts for the three cards, drafted in chat.

## Next action

Commit this VAC; after the user approves Out of scope texts, save them as bounds, pin, then translate the cards.
