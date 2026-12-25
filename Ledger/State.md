# State

## Focus

RIG-234: repair what the eighth review and the seventh comparison of scenarios with tests proved.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 212c447a8ff4be2ce6bb4d9b0c68ebfdeadbfa8f
Base: master at c62298e.

## Progress

- narrow-visibility now divides by place: another crate inside the directory names the file, any other code outside
  goes through the entry. The text of 212c447 divided by the word program and led one outside into entry-bypass.
- The scan of the I047 test follows paths instead of words, reads lib.rs entries, and counts a signature only when the
  entry opens its owner. It found two items opened without need, jobs::status and catalog_commands::execute: lowered.

## Verification

- Both tests about a program failed on the old skill text; the I047 test named all five items opened on purpose: a
  coinciding name, a type of a private field, its holder, a type of an unopened owner, an item of a lib.rs entry.
- 321 tests of project_setup, structural_lint, skills and command_runner pass; lint is clean.

## Blockers

None.

## Next action

A ninth review of the whole branch and an eighth comparison; then results, archive, pin, merge.
