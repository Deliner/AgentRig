# State

## Focus

RIG-216: record in the card the two decisions of the user: `just reassess` lifts a complexity checkpoint (AC6), and
commands marked as creating sandboxes of their own run without the write denial (AC3).

## Workspace

Branch: feature/RIG-216-skill-read
Revision: 99178a9c2c15650ff42b3c7feac5f823db58249f

## Progress

AC4 (without this repository's memory routes), AC5, AC8 and AC9 are committed. AC6 is implemented in 53977c2 by the
earlier criterion, a `Reassessed:` line read from the conversation record (D249); the card now asks for `just reassess`,
so that code is to be replaced and D249 superseded. The card change is this VAC.

## Verification

The commit gate of this VAC.

## Blockers

None for RIG-216. The user asked for a further mechanism that separates commands the rig ships from a project's own and
generates the just files from that configuration; its card is being drafted in chat and is not saved.

## Next action

Implement AC6 by `just reassess` (successor of D249), then AC2 with AC7, then AC3, then this repository's blocking
memory routes, which wait for `! just approve`.
