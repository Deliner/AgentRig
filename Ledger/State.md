# State

## Focus

RIG-210 in Plan/: card sections and readiness before Plan/. Plan-only VAC: after this change RIG-210's results/
records the AC6 blocker, the retained branch and the resume condition; verify through `just check --only memory`.

## Workspace

Branch: feature/RIG-210-card-sections
Revision: aba697e539339dad18c5765eb94b30bc19fe79de
The plan-only VAC is uncommitted on this revision: the card moves to Plan/RIG-210/ with results/delivery.md, and
D245 links the moved card.
Installed and pinned runtime: 55fb324; consent holds while RIG-140 or RIG-210 stays in Plan/.

## Progress

- a12e663: the memory check reads the new sections, checks readiness when a card enters Plan/ and keeps the prior
  sections in Archive/ (D245).
- aba697e: edit-backlog, edit-plan and execute-plan-feature describe RIG-210 AC1 to AC5; D245 links them.
- Not done: the AC6 translation, propose-pin, acceptance, the move to Archive/ and the merge.

## Verification

- The commit gate passed for aba697e: 154 selected Rust tests, ruff-format, ruff, mypy, typos, vulture.
- `just check --only memory` with the installed runtime on this VAC: PASS.

## Blockers

- AC6 contradicts AC1 and the first scenario of AC3: RIG-112, RIG-126 and RIG-215 have no bounds to carry into the
  required Out of scope, and AC6 keeps the words of the cards. The user chooses among the options in results/.
- The gate runs the installed runtime, so the translated cards can be committed only together with the pin.
- RIG-140 waits for the user's decision on its AC2.

## Next action

Commit this VAC, then report the batch: no authorized card can proceed until the user decides on RIG-210 AC6 and
RIG-140 AC2.
