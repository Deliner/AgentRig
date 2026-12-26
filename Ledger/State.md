# State

## Focus

RIG-248: repair what the second review of the branch and the second comparison of scenarios with tests found.

## Workspace

Branch: feature/RIG-248-compare-setup-byte-for-byte
Revision: 5c4b0ef9ec3c5939845688b6b668dfa360a4eb63 is the second commit; the base is 87b2f729.

## Progress

- The test of I053 also reverses a hook that holds an allowed line, changes the target of a link, removes a module that
  holds only defaults and adds a file named like the personal settings elsewhere; the nested YAML lies in `.agentrig`.
- I053 replaces the record of the second commit, which left out that modules read by the settings loader are compared
  as it normalizes them.
- The items of a list are compared as values, so the number 1 and the text "1" differ.
- The reason of the missing final newline in `rig_differences.yaml` names `sync` beside `init`.
- The draft RIG-262 names both ways to repair the test map.

## Verification

- Both tests of `tests/rig.rs` pass.
- 21 weakened comparisons each make the test of I053 fail: `.tmp/RIG-248/mutate.py`.

## Blockers

None.

## Next action

Third review of the whole branch by a new agent and a third comparison of scenarios with tests; then deliver the card,
pin and merge. The report asks the user about the final newline that `init` and `sync` leave out. Then RIG-249, whose
trial and draft code lie in `.tmp/RIG-249/`.
