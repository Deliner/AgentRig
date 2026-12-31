# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Thirty-third VAC, by the user's word: what the four agents of review
round 33 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: fd20ca8dc374520232f703fa46e1c3640986aae2
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- The findings of the four agents are repaired with tests; eleven more forms of valid code called malformed source are
  in draft RIG-296.
- A named line hides a wildcard only for the same meaning of the name and only from the same or a nearer scope.
- A link that closes a circle of crates leads to a further layer of copies, so no crate loses one it needs, whatever the
  crates, their variables and modules are called. Links that only tests name are joined last.
- A closed wildcard leaves an item open that an open wildcard of the same module gives, unless they give two items.
- A named line in the text of a foreign macro closes the wildcard beside it as the same line of code does.
- Three conditions that changed neither an answer nor the time are removed.
- Builds, tests and runs go to the computer wrx-lab, by the user's word: `just run wrx`, `just run wrx-copy`. Both
  commands stay uncommitted in .agentrig/commands.yaml. The computer of the user is to be spared.
- Commits 9f3263e and later are made on wrx-lab; the computer of the user gets them by the user's `! git fetch`.
- Notes for a continuation: .tmp/RIG-252/HANDOFF-summary.md.

## Verification

- The whole suite on wrx-lab passed, 1447 tests. After it one question was moved to save time; the 506 tests of the
  architecture passed again; own lint and config-check are clean.
- New rules were switched off one by one and a test noticed each, but for two that only save time and memory: tests
  joined last, and no further copies for their links (40 crates in a circle: 0.5 s with them, 3 s without).
- 517 crates of the registry against fd20ca8: no crash and the same answers; five differ only in the name of a
  temporary folder. ash, wgpu and wasmtime, timed again after the last change, take the time they took before.
- 600 random projects of crates with namesakes and 600 whose tests call upper crates: no refusal. On fd20ca8 the
  reviewer counted 33 of 300 and 22 of 300.

## Blockers

None.

## Next action

A new review of the whole branch by four new agents (.tmp/RIG-252/review34/), by the user's word. Clean: acceptance,
archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
