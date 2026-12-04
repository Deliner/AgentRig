# State

## Focus

RIG-225: agent behavior in modes master and slave, recorded in CLAUDE.md, AGENTS.md and skills.

## Workspace

Branch: feature/RIG-225-mode-behavior. Revision: ec08224 plus this VAC.

## Progress

CLAUDE.md and AGENTS.md gained the modes paragraph (user-approved); edit-backlog, edit-glossary,
propose-protected-change and repair limit asking to slave. Card archived with results/acceptance.md.

## Verification

Commit gate of this VAC.

## Blockers

None.

## Next action

Run `just propose-pin HEAD` (skills live in Project), ask the user for `! just approve`, commit the pin, then
`just feature-merge`.
