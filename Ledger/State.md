# State

## Focus

RIG-235, structure of a Rust project. VAC: skills and glossary describe the standard (AC1, AC10, rest of AC13).

## Workspace

Branch: feature/RIG-235-structure-rules
Revision: 0b79571

## Progress

- refactor-large-directory describes the closed directory, the entry as a table of contents, the program root, the place
  of tests and helpers and the error each limit prevents, and names `just lint-explain PATH`.
- break-file-cycle and clarify-structure no longer call main.rs an entry.
- The glossary has «корень программы», and «вход» no longer names main.rs; the user approved both texts in chat.

## Verification

- Candidate lint of the rig reports nothing.
- Project/shared is not named in the instructions, READMEs, .agentrig, tooling or decisions; the test map still selects
  change_delivery::gate:: for change_delivery/gate/check.rs.

## Blockers

None.

## Next action

1. Go through the card's criteria against the code and record the acceptance.
2. Archive the card, run `just propose-pin HEAD`, commit the pin, then `just feature-merge`.
