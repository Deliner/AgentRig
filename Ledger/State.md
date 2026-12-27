# State

## Focus

RIG-252, eleventh VAC: repair the errors that the tenth review proved.

## Workspace

Branch: `feature/RIG-252-resolve-private-namesakes`, point `77a3e03f77325d330a95e72a781b309ee8ee9cd6`.
Revision: `dd7db20d863ad9bc7f18a946d4b6674c1796d210`, reviewed with one error of the branch, one against its README
rule and two rules without a test.

## Progress

- `name_bindings.rs`: a name asked directly goes past an import that the asker does not see to what a `*` brings; a
  name asked through a `*` does not, as the compiler does.
- `calls.rs`: a local name hides a call only when the block that imports the name opens outside its reach.
- `bindings.rs`, `circles.rs`, `called_names.rs`: tests of both and of the two rules without one.
- RIG-280 drafts the two older errors that the review named.

## Verification

- The new tests fail without the repairs; `just test structural_lint`: 513 of 513 passed; `just lint` clean.
- Each of seven breaks of these rules fails a test.
- Random crates with many closed imports: 2500 and 1500, wrong 5 and 1 at the revision above, none now.
- The forms of the review answer right in each of 120 orders of the modules.
- 517 real crates answer as at the revision above; the processor time is the same.

## Blockers

None.

## Next action

Commit and have a new agent review the whole branch, then archive the card.
