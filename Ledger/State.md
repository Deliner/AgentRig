# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Thirty-second VAC, by the user's word: what the four agents of review
round 32 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 7d180b5a5e3bbe0d7bdb95618954c41d5dbccdb7
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- The findings of the four agents are repaired with tests; valid code called malformed source is in draft RIG-296.
- Crates whose tests call each other in a circle of three are read whole in any order of their names.
- A macro that one line makes several times is read under the condition of each; one that defines its own name ends.
- A near wildcard that leads through the text of a foreign macro hides a further name as the same line of code does.
- A path from the crate, a list and a new name in a macro count on the file where the name is written.
- A question asked on trial leaves no name in a foreign crate, so a macro named as its crate stays no module.
- Conditions that changed neither an answer nor the time are removed.
- Builds, tests and runs go to the computer wrx-lab, by the user's word: `just run wrx`, `just run wrx-copy`. Both
  commands stay uncommitted in .agentrig/commands.yaml. The computer of the user is to be spared.
- Commits 9f3263e and later are made on wrx-lab; the computer of the user gets them by the user's `! git fetch`.
- Notes for a continuation: .tmp/RIG-252/HANDOFF-summary.md.

## Verification

- The whole suite on wrx-lab: 1442 of 1443 tests passed. The failed one, retry_survives_running_binary_replacement
  («Text file busy»), passed alone; it is older than this branch. After the last removal the 502 tests of the
  architecture passed; own lint and config-check are clean.
- Rules added in this round were switched off one by one, and a test noticed each of them.
- 517 crates of the registry against 7d180b5: no crash, 511 the same; five differ only in the name of a temporary
  folder, getrandom gained a true dependency. The time is the same.
- Random crates written in code and in texts: 22 of 1339 differ, 25 before this round.

## Blockers

None.

## Next action

A new review of the whole branch by four new agents (.tmp/RIG-252/review33/), by the user's word. Clean: acceptance,
archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
