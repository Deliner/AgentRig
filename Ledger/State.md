# State

## Focus

RIG-247: a project with the rig hides `.tmp/` from Git in every clone. The user selected RIG-247, 248, 249, 250, 251,
252 and 254 for delivery in this order, without questions between them.

## Workspace

Branch: feature/RIG-247-ignore-scratch-in-clones
Revision: fa987926f607c4faf9a7e9da85b36225530b111c, the base of the branch

## Progress

This VAC moves the seven agreed cards from Drafts to Plan and makes `init` append the line `.tmp/` to the root
`.gitignore`. D303 records the place of the rule; I049 and I050 bind AC1 and AC2.
Found, not repaired: in a clone `.cache/` is not hidden either, so `feature-merge` refuses there because of
`.cache/runtime/checks.json`. AC2 leaves a file that has the line unchanged, so this needs a card of its own.

## Verification

55 tests of init, the clone and the oracles pass; both new tests fail when the line is not appended. Lint and
config-check pass. The full suite was not run.

## Blockers

None.

## Next action

Commit, have a new agent review the branch, compare the scenarios with the tests, archive the card, pin and merge.
Then RIG-248.
