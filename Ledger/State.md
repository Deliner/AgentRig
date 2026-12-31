# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Thirtieth VAC, by the user's word: what the four agents of review
round 30 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 9e09376a3e3ac0f15bc3e9823b683a0a956e20e5
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- The findings of the four agents are repaired with tests; one older error of the parser is saved as draft RIG-296.
- An import in the text of a foreign macro closes, opens and hides names as the same line of code does, and a wildcard
  there counts on the module it opens.
- A closed module does not come through a wildcard with the function of its name. A foreign module opened only by
  `use NAME::*` is known as a place.
- A ban reads strings, shadowed variables and own macros at the place that names them. `$crate`, a file named to an own
  macro and helper attributes behind a feature are told by the crate that owns them.
- `exclude` of a workspace compares member paths as they are written. Conditions that changed no answer are removed.
- Builds, tests and runs go to the computer wrx-lab, by the user's word: `just run wrx`, `just run wrx-copy`. Both
  commands stay uncommitted in .agentrig/commands.yaml. The computer of the user is to be spared.
- Commits 9f3263e and later are made on wrx-lab; the computer of the user gets them by the user's `! git fetch`.
- Notes for a continuation: .tmp/RIG-252/HANDOFF-summary.md.

## Verification

- The whole suite on wrx-lab: 1419 tests passed; own lint and config-check are clean.
- Switching each repair of this round off fails a test, except two conditions that only spare a reading. They and eight
  older rules that no test holds are named in .tmp/RIG-252/make31.py.
- 517 crates of the registry against 9e09376: no crash; the differences are the line on which an included file counts
  and names of temporary folders.

## Blockers

None.

## Next action

A new review of the whole branch by four new agents (.tmp/RIG-252/review31/), by the user's word. Clean: acceptance,
archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
