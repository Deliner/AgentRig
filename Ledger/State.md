# State

## Focus

RIG-235, plan-only VAC: the card is in Plan, the drafts RIG-234 and RIG-236 to RIG-238 and three glossary entries are
recorded.

## Workspace

Branch: feature/RIG-235-project-structure
Revision: ea595ac5054baeaf43c114998ee1b3299dc8cd2d
Uncommitted: `Ledger/Plan/RIG-235/`, `Ledger/Drafts/RIG-234.md`, `RIG-236.md`, `RIG-237.md`, `RIG-238.md` and
`Ledger/Glossary.md`.

## Progress

The user approved the card's text on 2026-12-23, waived its last blind reading and asked to start with the trial; the
words are quoted at the end of the card's `results/meaning.md`. The glossary entries were approved in chat earlier.

## Verification

`just ledger select RIG-235` reported PASS [ledger]. The commit gate has not run yet.

## Blockers

None.

## Next action

Commit this VAC. Then bring `Project/change_delivery/gate` to the card's standard by hand with unchanged behavior, let a
new agent read that branch, and show the user both results before any `lint` rule is written.
