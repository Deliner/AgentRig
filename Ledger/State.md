# State

## Focus

RIG-234, VAC: a name in `pub use` opens every item it stands for, not only the first one found.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 2fd763e9ab5ebff9e245d2ae7fbbe2a9e1c98c3c

## Progress

- Review 11 proved: a type and a constant of one name behind two `*`, or a visible module beside a named `pub use`,
  made `unopened-pub` report an opened item. The rule now collects every item of the name itself.
- The patch of 2fd763e in the extraction and the shared lookup is gone; the lookup is the base form plus `module_at`.
- Draft RIG-252 holds two older errors of the shared lookup; the program before the branch has both.
- Comparison 10 found no scenario of AC1–AC3 without a check; limits of the text scan go to acceptance.

## Verification

- Both tests failed before the repair; 443 tests of the lint and of visibility pass, lint is clean.
- The scripts of review 11 give no false `unopened-pub` on the repaired program.

## Blockers

None.

## Next action

Review 12 of the new commit; then results, archive, pin and merge.
