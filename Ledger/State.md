# State

## Focus

RIG-234: repair what the seventh review and the sixth comparison of scenarios with tests proved.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: b442b980f5d3d26497b2e8e487ad6cf4f8b0e3b8
Base: master at c62298e.

## Progress

- narrow-visibility had no working advice for an item that a program of the package uses: both cases ended in a new
  refusal. It has that case now, and move-into-lib-rs no longer offers `pub mod` alone.
- The test of I047 also reports a type opened without need and finds the manifests itself; its scan of the sources
  lives in structural_lint/tests/opened_names.rs. Limit: a name also written elsewhere beside the directory's name
  counts as used.

## Verification

- Both visibility tests failed on the old skill texts; the I047 test failed on a type and a function opened on purpose.
- 271 tests of project_setup, structural_lint, skills, source parsers and the sandbox pass; lint is clean.

## Blockers

None.

## Next action

An eighth review of the whole branch and a seventh comparison; then results, archive, pin, merge.
