# State

## Focus

RIG-248: repair what the first review of the branch and the comparison of scenarios with tests found.

## Workspace

Branch: feature/RIG-248-compare-setup-byte-for-byte
Revision: f0769f342f908adcc976319911358e7d132779aa is the first commit; its base is 87b2f729.

## Progress

- I052 replaces the record of the first commit, which left out that records with an `id` are compared by it, whatever
  their order; I023 names that again. The comparison itself stays as it was before the branch.
- The test of I052 changes the order of lines, a trailing space, TOML, YAML outside the modules, a value of a module
  and a dangling link `just`, besides the examples of the card; personal settings do not count.
- The draft RIG-262 records an older gap: the test map does not run the test of I023 for the root path `just`. Its
  repair needs a new entry of `empty`, which only the user approves.

## Verification

- Both tests of `tests/rig.rs` pass; `just lint` is silent.
- Sixteen weakened comparisons each make the test of I052 fail: `.tmp/RIG-248/mutate.py`.

## Blockers

None.

## Next action

Second review of the whole branch by a new agent and a second comparison of scenarios with tests; then deliver the
card, pin and merge. The report asks the user about the missing final newline of two files. Then RIG-249.
