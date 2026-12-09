# State

## Focus

RIG-233, closing VAC: a second end-to-end test for programs and visible modules, the acceptance record and the archive.

## Workspace

Branch: feature/RIG-233-redundant-pub-crate
Revision: 1998fa1
Uncommitted: the test `pub_crate_stays_where_a_module_is_visible_and_is_reported_in_a_program_by_the_same_rule` in
`structural_lint/tests/clippy.rs`, the card moved to Archive/RIG-233 with results/acceptance.md.

## Progress

The first VAC (profile entry, skill `use-plain-pub`, seven replacements, first test) is committed as 1998fa1 and passed
the commit gate.

## Verification

The new test passes by name. The commit gate for this VAC has not run yet.

## Blockers

None.

## Next action

Commit this VAC, run `just propose-pin HEAD`, commit the pin and run `just feature-merge`; the pin may need the user's
`! just approve`.
