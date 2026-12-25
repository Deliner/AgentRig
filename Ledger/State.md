# State

## Focus

RIG-234, VAC: a type the file declares settles a path of `pub use`; the limit of included files is written down.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 1d8edd93b4ecdb44deab0cf5e42f65d9609e52f6

## Progress

- Review 14 found no false refusal and two misses. An entry that opens variants of an enum silenced the rule for its
  directory when the file of the enum had a macro call or `*`; now the declared type settles the path.
- A `pub` in a file taken by `include!` is not checked; README and the skill narrow-visibility now say so.
- The comparison of AC4 on 1d8edd9: 64 equal warnings on the base code; on the branch code only sizes differ.

## Verification

- The extended test failed before the repair; 546 tests of the lint and of the project setup pass, lint is clean.
- The scripts of reviews 11 to 14 give no false refusal and report each real violation.
- No marked test of an invariant changed since comparison 10.

## Blockers

None.

## Next action

Review 15 of the new commit; then results, archive, pin and merge.
