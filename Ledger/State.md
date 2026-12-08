# State

## Focus

RIG-218: drafts, backlog and plan kept by `just ledger`. VAC: the commands, the Drafts section, the readiness of
Backlog, the skill stops and D282 for the four card sections.

## Workspace

Branch: feature/RIG-218-ledger-commands
Revision: e9a5cf9

## Progress

Code, tests, skills, READMEs and installed instructions are written. The user approved CLAUDE.md, AGENTS.md and the
`Ledger/Drafts` exclusion in `.agentrig/lint.yaml` with `! just approve`. The installed runtime cannot generate the
`ledger` recipe, so `just sync` adds it after the pin.

## Verification

`just check --staged` passed whole, 739 tests included, before CLAUDE.md and AGENTS.md change. A trial
`just candidate ledger draft` of the 13 old Backlog cards passed the ledger check. The installed runtime does not
know Drafts, so the cards move in the commit after the pin.

## Blockers

None.

## Next action

Commit, `just propose-pin HEAD`, `just sync`, `just ledger draft` for the 13 old Backlog cards, record
`results/acceptance.md`, `just ledger archive RIG-218`, commit with the pin, `just feature-merge`.
