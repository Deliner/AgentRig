# State

## Focus

RIG-210 in Plan/: card sections and readiness before Plan/. VAC A: after this change the memory check accepts only
cards in the sections Goal, Criteria, Out of scope, Constraints, Materials and Open, refuses a card entering Plan/ with
Open or with a criterion without a scenario, and keeps the prior sections only in Archive/; verify through the eight
scenario rows of AC3 as memory-check tests and the updated card and plan tests.

## Workspace

Branch: feature/RIG-210-card-sections
Revision: 532f771e3bccd6f535206af0b3086c8afa2d2509
VAC A is uncommitted on this revision.
Installed and pinned runtime: 55fb324; consent holds while RIG-140 or RIG-210 stays in Plan/.

## Progress

- card_text.rs reads sections, criteria, scenario tables, scenarios.md and the Materials list; cards.rs applies them per
  directory; history.rs names the cards that the parent revisions hold in Plan/, so readiness is checked on entry.
- D245 records the choice and supersedes D242's sections; markers in card_text.rs, cards.rs, history.rs, tests/cards.rs.
- Remaining: VAC B (skills describe AC1 to AC5), AC6 translation of the open cards, propose-pin, acceptance.

## Verification

- `just run build`, `just run rustfmt` and `just run lint` pass; lint warns as before, project_memory has 15 entries.
- `just run test -- project_memory::`: 51 passed.
- `just check --only memory` with the installed runtime: PASS.

## Blockers

- AC6: RIG-112, RIG-126 and RIG-215 have no bounds to carry into Out of scope, which must not be empty, while AC6 keeps
  the words; RIG-140 in Plan/ also needs the new sections, which AC6 names only for Backlog/.
- The gate runs the installed runtime, so the translated cards can be committed only together with the pin.

## Next action

Commit VAC A, then VAC B: describe the card sections, the AC4 gap list and the AC5 prompt verbatim in edit-backlog,
edit-plan and execute-plan-feature.
