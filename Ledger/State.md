# State

## Focus

RIG-234, VAC: `unopened-pub` finds the module of a path by what its scope binds and reads included files.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 8ae81ffc0f207a3dbc4bab1d68db645f5f105f48

## Progress

- Review 13 proved three errors of the branch: a private import of another module behind `*` gave a false refusal;
  so did a `pub use` in a file brought by `include!`; a module of the same name anywhere in the crate silenced the rule.
- The rule now takes a declared module or an explicit import, and is silent where only `*` or a macro may bring it.
- The shared lookup is the base form with one extracted function; the search over the crate is gone.

## Verification

- Three new tests failed before the repair; 447 tests of the lint and of visibility pass, lint is clean.
- The scripts of reviews 11, 12 and 13 give no false refusal, and the real violation in them is reported.
- No marked test of an invariant changed since comparison 10.

## Blockers

None.

## Next action

Review 14 of the new commit and the comparison of AC4 on it; then results, archive, pin and merge.
