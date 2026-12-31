# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-eighth VAC, by the user's word: what the four agents of review
round 28 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 9f3263e0fd345ed10ac3265e2f694821d0ec922f
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- 15 findings of four agents are repaired; new files: `cargo_targets.rs`, `nearer_names.rs`, `tested_targets.rs`,
  `reopened_bans.rs`.
- The gate takes the targets cargo tests: `test = false`, `harness = false`, flags for targets, files found by folder
  and the rule of edition 2015 on them, a workspace that a folder above names, the table `[project]`, all packages when
  a script calls cargo. An unread place refuses only the files it explains.
- A ban sees a foreign item that another own crate opens, and a macro written below its crate root.
- `Self::name` is not counted on a foreign trait when the type has the item. Lines of one macro body count apart.
- Conditions that no code needed are removed.
- Builds, tests and runs go to the computer wrx-lab, by the user's word: `just run wrx`, `just run wrx-copy`. Both
  commands stay uncommitted in .agentrig/commands.yaml. The computer of the user is to be spared.
- Commits 9f3263e and later are made on wrx-lab; the computer of the user gets them by `git fetch`, which waits for the
  user's `! just approve` (.cache/runtime/git-operation.json).
- Notes for a continuation: .tmp/RIG-252/HANDOFF-summary.md.

## Verification

- The whole suite on wrx-lab: 1401 tests passed; own lint and config-check are clean.
- Switching each new rule off fails a test.
- 517 crates of the registry against 9f3263e: no crash; six give other dependencies, by the repair of `Self::name`.

## Blockers

None.

## Next action

A new review of the whole branch by four new agents (.tmp/RIG-252/review29/), by the user's word. Clean: acceptance,
archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
