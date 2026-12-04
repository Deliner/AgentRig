# State

## Focus

Maintenance on the user's word while RIG-216 waits for answers: remove the catalog command `codex`.

## Workspace

Branch: feature/RIG-216-skill-read
Revision: 53977c27f1077f6b622f118c3c16c2e7e328af30

## Progress

AC4 (without this repository's memory routes), AC5, AC6 (as D249, reading the conversation record), AC8 and AC9 are
committed in 53977c2. This VAC deletes `codex` from .agentrig/commands.yaml; nothing else referred to it.

## Verification

The commit gate of this VAC.

## Blockers

RIG-216 waits for the user: whether `just reassess` replaces the `Reassessed:` line in AC6, and whether commands that
create sandboxes of their own (`test`, `candidate` here) run without the write denial of AC3, because a macOS sandbox
that denies writes lets no child apply another profile (`sandbox_apply: Operation not permitted`, exit 71).

## Next action

Get both answers, change the card, then implement AC6, AC2, AC7 and AC3.
