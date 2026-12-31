# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Twenty-seventh VAC, by the user's word: what the four agents of review
round 27 proved is repaired in this branch, old errors too. Last card of the set; the other six are merged.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: 261c9efb462bb09a716eb07780dcc4f4583ebcd1
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- 11 findings of three agents are repaired; the fourth found only gaps in the tests, which have tests now.
- The gate reads a test command as cargo does: joined short flags, a glob in `-p`, a manifest above the folder of the
  command, a package that takes its values from another workspace; an unread place refuses the files it concerns.
- A ban sees a name behind the open `use` of another own crate; two bans at one facade are judged apart.
- A crate with `no_std` and a module with `no_implicit_prelude` do not get the names their prelude lacks. The macros the
  compiler builds in stay known there; this error of the repair was found by the libraries of the registry.
- Two conditions that no code needed are removed. New test file: `hidden_openings.rs`.
- Builds, tests and runs go to the computer wrx-lab, by the user's word: `just run wrx`, `just run wrx-copy`. Both
  commands stay uncommitted in .agentrig/commands.yaml. The computer of the user is to be spared.
- Notes for a continuation: .tmp/RIG-252/STATUS-47.md.

## Verification

- The whole suite: 1385 tests passed on wrx-lab, cases added later pass too; the commit gate runs the affected groups.
- Eight tests with new cases fail on 261c9ef.
- Switching each new rule off fails a test, but for two guards of a fast path that must repeat the slow one.
- 517 crates of the registry against 261c9ef: no crash, 509 give the same answer. rustls and proc-macro2 get refusals
  that follow written limits, wasmtime right dependencies; the others differ in the path of a temporary folder.

## Blockers

None.

## Next action

Commit, then a new review of the whole branch by four new agents (.tmp/RIG-252/review28/), by the user's word. Clean:
acceptance, archive with the drafts done, pin, merge. A finding: repair it with a test and review again.
