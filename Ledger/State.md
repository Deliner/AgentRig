# State

## Focus

RIG-234: repair what the sixth review and the fifth comparison of scenarios with tests proved.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 56b3fc5966bb03be9e9dd7e6db929126a98ef11f
Base: master at c62298e.

## Progress

- `lint` reported a Clippy finding twice when the library and a program share the file; now once, with a test.
- The test of I047 passed when a function was opened instead of lowered; it now names each function an entry opens and
  no file outside the directory writes. It found `compile_with` of the sandbox, which is private now.
- Draft RIG-251: the older advice of clarify-structure to write `pub(crate)`.

## Verification

- Both checks failed before the repair; the one of I047 fails again on a deliberate break, which is removed.
- 76 tests of discovery, Clippy, source parsers and command_runner pass; lint is clean.

## Blockers

None.

## Next action

A seventh review of the whole branch and a sixth comparison; then results, archive, pin, merge.
