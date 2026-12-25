# State

## Focus

RIG-239, VAC 20: repair the two findings of the eighteenth review of the three rules.

## Workspace

- Branch: feature/RIG-239-inputs-errors-sync, from master 3afefc00
- Revision: 83c6c054c35b43a4dd3b5d25cf2e5f89fa88eefd before this VAC

## Progress

- The import search follows `crate::` only in a file named `lib.rs` or `main.rs`; elsewhere it names another file.
- A name bound by a parameter, `let`, a loop, a closure or an arm is never taken for an imported function.
- The input test wrote code that does not compile; it now checks both the crate root and a file that is not one.
- The gate README and the skills name `*` imports of a standard module and the value of a plain block as unseen.
- Bound for the results: `crate::` in other roots, such as `src/bin/x.rs`, is not followed.

## Verification

- 240 tests of the languages, the input check, the marks and the skills passed; `just lint` clean; the samples of
  reviews 16, 17 and 18 give the expected lines.
- The new build linted 924 files of the Cargo cache in 4 seconds with the same number of findings as before.

## Blockers

None.

## Next action

Nineteenth review of the whole branch by a new agent; then results, archive, pin and merge. Then RIG-234, RIG-207.
