# State

## Focus

RIG-233, one VAC: `lint` denies `clippy::redundant_pub_crate` and leads to the new skill `use-plain-pub`; the seven
places the lint found in the rig read `pub`.

## Workspace

Branch: feature/RIG-233-redundant-pub-crate
Revision: 22475e56caf421695154b5b44e1b1afc2bc8fd80
Uncommitted: profile entry in `Project/structural_lint/clippy/profile.rs`, skill `signature/use-plain-pub` with its
flat symlink, architecture.yaml lines, bundle table entry, seven `pub(crate)` to `pub` replacements, one end-to-end
test in `structural_lint/tests/clippy.rs`.

## Progress

Card RIG-233 is in Plan; its criteria are the contract. D239 and D240 were read before editing the profile.

## Verification

Observed on this content: `just check --only candidate-lint` PASS (no `redundant_pub_crate` finding in the rig),
`just test` 739 passed before the new test, the new test passes by name, `just check --only rustfmt` PASS.
The commit gate has not run yet.

## Blockers

None.

## Next action

Commit this VAC. Then a plan-only VAC: record AC1 to AC4 evidence in the card's results/, archive RIG-233, run
`just propose-pin HEAD`, commit the pin and run `just feature-merge`.
