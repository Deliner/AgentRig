# State

## Focus

RIG-252, ninth VAC: repair the four errors that the eighth review proved.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`, point `77a3e03f77325d330a95e72a781b309ee8ee9cd6`.
Revision: `f42caa95314693cfbb9b6f9436ded3ea9b1389a8`, reviewed with four findings of the branch.

## Progress

- `name_answer.rs`: a found item keeps its own openness beside that of the line; a `{self}` import takes the own one.
- `calls.rs`: a constant, a static, a foreign function and a constant parameter are names of their scope; the text of
  `cfg!` and `stringify!` holds no call.
- `name_bindings.rs`: a count of disputes followed replaces the mode of the search, so a rival that its own file
  disputes hides no name.
- RIG-277 and RIG-278 draft the older errors that the review proved.
- The Oracle of I066 and I068 says what the test does; their tests are unchanged since the eighth comparison.

## Verification

- `just test structural_lint::tests::architecture`: 137 of 137 passed; `just lint` clean.
- Each of 13 breaks of the new rules fails a test.
- Random crates against `rustc`: of 399 with disputed lines 3 are wrong, 202 before the branch; of 1100 others 5, before
  337. All are circles of RIG-274.
- 517 real crates answer as at the revision above.
- 320 files opened by `*` in one entry take 2.9 s, 0.2 s before the branch.

## Blockers

None.

## Next action

Commit and have a new agent review the whole branch, then archive the card.
