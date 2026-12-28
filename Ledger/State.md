# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Seventeenth VAC: repair what the sixteenth review proved, and the older
errors of the drafts RIG-284, RIG-285, RIG-286, RIG-287. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: ac6620475e42bfe952d86756f1ed15ed114c11b8
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- A condition of `include!` reaches the included files; a `*` over a conditional module is conditional.
- RIG-284: a `*` in a block brings names; a standard macro beside it is understood.
- RIG-285: an inline open module of an entry opens what it brings; `const _` offers nothing.
- RIG-286: `extern crate … as` gives a name; a ban sees a bare name that an external `*` brings.
- RIG-287: a rival that got the name back from the disputed file is none, so four files in a circle have an answer.
- RIG-287 AC2 asks for the message of RIG-274 AC1; that stays with RIG-274.

## Verification

- `just test structural_lint system_access parallel_map`: 607 of 607. `just lint`: clean.
- Each of 54 breaks of the changed places fails a test, measured on a copy while the change grew.
- 517 crates of the local registry: no crash; new and lost lines read by sample, none wrong.
- 400 random crates around RIG-287: 32 answers became right, none that compiles became worse.
- Time against ac66204: a wide entry 17 % more, deep trees 22 to 54 % more.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review17/), by the user's word. Clean:
acceptance, archive with the four drafts, pin, merge. A finding: repair it with a test and review again.
