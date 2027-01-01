# State

## Focus

RIG-252 (Plan): a closed name hides no open one. Thirty-fifth VAC: the test of I069 checks in which builds an attribute
inside `cfg_attr` counts, as the comparison of the scenarios with the tests asked. Last card of the set.

## Workspace

- Branch: feature/RIG-252-resolve-private-namesakes
- Revision: f3b19fb518f27ea5fdaea138037da0819ae9132c
- Branch point: 77a3e03f77325d330a95e72a781b309ee8ee9cd6

## Progress

- A new agent compared the eight scenarios of the card and the changed tests of invariants with their rules. Every
  scenario is checked with its values; six places were named as weak.
- Three, all on I069, were right and the test is repaired: code under a `cfg` and both files of a module path are asked
  in the builds that have them and in those that do not, in a nested `cfg_attr` too.
- Three, on I066 and I068, are dropped by runs. A use counted on a second file, or on the entry too, makes the tests
  fail. A call after a `use` line of its function is not counted apart from that line, so none can be lost.
- The repeated comparison named three smaller gaps of the same test; they are closed too.
- One test moved from attributes.rs to namesakes.rs and one to builds.rs, for the first file had no room.
- Commits are made on wrx-lab and come here by `just run wrx-fetch`; the commands `wrx`, `wrx-copy` and `wrx-fetch` stay
  uncommitted in .agentrig/commands.yaml.
- Notes for a continuation: .tmp/RIG-252/HANDOFF.md and HANDOFF-summary.md.

## Verification

- The tests of attributes.rs, namesakes.rs and builds.rs pass on wrx-lab.
- The product code is that of f3b19fb, whose gate passed.

## Blockers

None.

## Next action

Repeat the comparison of the changed test. One agent reads what came after 4c56fcf, for the merge needs an answer on the
last content. Then acceptance, archive with the drafts done, pin and merge.
