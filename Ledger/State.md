# State

## Focus

RIG-234, VAC: a private namesake behind another `*` no longer hides an opened item; the scan of I047 is stricter.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: c4d2f409ad7f8a0aaded1626fbcc1bda19e8e381

## Progress

- Review 10 proved: with two `pub use …::*` in one file a private item of the first hid the opened one of the second.
  The lookup through `*` now takes a name with a visibility modifier first and any other name after it.
- Comparison 9 named gaps of the scan of I047: a word of a signature, a `pub use` in the first line, `*`, a directory
  of the same name. All closed; the scan found `settings_load::read`, opened only for a test, now `pub(super)`.

## Verification

- The new test failed before the repair. 555 tests of the touched modules passed, then 146 after the last change.
- Five deliberate breaks of I047 were named by its test; the code was restored exactly. Lint is clean.

## Blockers

None.

## Next action

Review 11 and comparison 10 of the new commit; then results, archive, pin and merge.
