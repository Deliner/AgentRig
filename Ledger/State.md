# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-sixth VAC, by the user's word: what the four agents of review
round 26 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: a39b2e68dacd66a8d70b79f40e7b4f0b033aba8d
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- 15 findings of the four agents, some of them the same error, are repaired.
- The gate and `init` read the packages of a workspace by the rules of cargo: root, members, exclusions, the packages
  that the test command names. A name that two packages give a different meaning stays external.
- A `use` line with two meanings counts for what its own module and the modules inside it use, and for each build. Test
  code counts only for a line that stands in test code.
- The arms of `cfg_select!` are read with comments and without commas; a derive under a full path or another name too.
- Two errors of the repair itself were found by the libraries of the registry and repaired with tests.
- New files: `cargo_command.rs`, `cargo_workspace.rs`.
- The user limited the load of this project to four cores and the size of its folder: .tmp/RIG-252/LIMIT.md.
- Notes for a continuation: .tmp/RIG-252/STATUS-46.md.

## Verification

- The whole suite passed: 1383 tests in two runs of `just test` by groups; the commit gate runs the affected groups.
- Ten tests with new cases fail on a39b2e6. Two new tests pass there: they hold rules that the repair could break.
- Switching each new rule off fails a test.
- 517 crates of the local registry, before the last repair of style: no crash; three differ from a39b2e6. Both versions
  of rustix gain a right dependency, rayon-core a superfluous one, a limit written down for the review.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review27/), by the user's word. Clean:
acceptance, archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
