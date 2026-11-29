# State

## Focus

RIG-210 in Plan/: card sections and readiness before Plan/. VAC: after this change RIG-112, RIG-126 and RIG-215
carry the bounds the user approved in chat, in the prior layout, so the AC6 translation moves them into Out of scope
without new words; verify through `just check --only memory`.

## Workspace

Branch: feature/RIG-210-card-sections
Revision: 2429b18d876a85775ae0efda2270ca3bc1a2d4b3
The VAC is uncommitted on this revision.
Installed and pinned runtime: 55fb324; consent holds while RIG-210 stays in Plan/.

## Progress

- a12e663 and aba697e deliver RIG-210 AC1 to AC5 and AC7; 5a6aa35 and 2429b18 record the AC6 blocker, the
  deferral of RIG-140 to Backlog/ and the resume order.
- The user approved option a) and asked to keep the three cards out of work, only in the new layout.
- This VAC: the approved bounds; the second sentence above the sections of RIG-215 moves into its bounds.
- Not done: propose-pin, the AC6 translation, acceptance, the move to Archive/ and the merge.

## Verification

- `just check --only memory` with the installed runtime on this VAC: PASS.

## Blockers

None.

## Next action

Commit this VAC, run `just propose-pin HEAD` on the clean tree, then translate the Backlog cards, record acceptance,
move RIG-210 to Archive/ and commit all of it with the pin.
