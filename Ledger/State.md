# State

## Focus

RIG-222, final VAC: acceptance in results/, card moved to Archive, glossary entry 8 shortened as the user agreed,
AC1 row 4 test case written as `course::Point::default()`.

## Workspace

Branch: feature/RIG-222-crate-entry
Revision: 4a4f8bc
Uncommitted and kept out: Backlog drafts RIG-216..RIG-221.

## Progress

- VAC 1 (`4a4f8bc`): cross-crate names opened by a crate root are charged to that root.
- This VAC: archive with results/acceptance.md and results/delivery.md; Glossary.md with six agreed entries.

## Verification

- `just test a_name_another_crate_root_opens`: passed after the row 4 change; `just run rustfmt`: clean.

## Blockers

None.

## Next action

Commit; `just propose-pin HEAD` (user `! just approve` if consent is absent); commit the pin; `just feature-merge`.
