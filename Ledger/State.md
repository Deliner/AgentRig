# State

## Focus

RIG-209 (D242), AC8: the rig's memory moves to one card per task, committed together with the pin of 15ec766, whose
memory check requires the card layout.

## Workspace

Branch: feature/RIG-209-one-card-per-task. Revision: 15ec7664ee1beea44555ecd11e1e295ad45c0c43 plus the migration and
`tooling/distribution/stable.txt`. `just propose-pin HEAD` installed 15ec766 and pinned it under the user's consent.

## Progress

- The eleven Backlog cards are `Backlog/RIG-N.md` with the heading `# RIG-N — …`; their texts are unchanged.
- The selected cards lie in Plan/: `RIG-140/` with `results/delivery.md`, the Delivery of P201 from `7b8e1e6` on the
  retained `feature/structure-reference-rank`; `RIG-209/` with `results/delivery.md`, the Delivery of P205; and
  `RIG-210.md`. Plan runs them in ascending order, so no card needs an `After:` line.
- `Backlog.md`, `Plan.md`, `Requests.md`, `Norms.md` and `Plan/201.md`, `205.md` and `206.md` are deleted; the old
  archive stays.
- Decision rows drop their links to the deleted files, and D242's card link names `Plan/RIG-209/RIG-209.md`.
- AGENTS.md and CLAUDE.md resume from what the session start names and route Archive instead of Archive/Plan; README
  names the three directories.

## Verification

- `just check --only memory` passes under the installed 15ec766 on the migrated memory, and `just run lint` passes.

## Blockers

- RIG-140 waits for the user's decision on its AC2.
- The consent record names P203, P205 and P206, which Plan/ no longer holds, so the pin of RIG-210 needs the user's
  `! just consent` or `! just approve`.

## Next action

Commit the migration with the pin through the gate; then record the acceptance of AC1–AC9 in `results/` and move
`Plan/RIG-209/` to Archive/ in the final VAC.
