# State

## Focus

RIG-235, structure of a Rust project. VAC: dissolve Project/shared into directories named by meaning (AC2, AC12) and
record the standard and the moved decisions (part of AC13).

## Workspace

Branch: feature/RIG-235-structure-rules
Revision: 89a681e

## Progress

- system_access holds files, digests, Git, console, threads and program options; settings_model holds settings types,
  strict YAML, paths and diagnostics; source parsers went to structural_lint, mods and skills to project_setup, the
  compaction texts and requirement to change_delivery/compaction, test helpers and examples to Project/tests.
- `shared` joins the names that dump-name refuses; Project/README.md is now cli_dispatch/README.md.
- The skills link, test map, lint paths, commands and tooling settings name the new places.
- D289 records the standard; D290 to D293 repeat four cancelled choices without the old paths. The user approved the
  moved exceptions, the lint paths and the instructions.

## Verification

- Candidate lint of the rig reports nothing; config-check passes with the installed runtime 0bbe00c.
- The gate's first run passed lint, ledger, rustfmt and all 863 tests and stopped at ruff: the per-file ignore for test
  code still named `testing`. It names `tests` now, and ruff, ruff-format, mypy, vulture and typos pass.

## Blockers

None.

## Next action

1. Skills (AC1, AC10): refactor-large-directory still lets entries wire parts, names main.rs an entry and moves wiring
   into a crate root; add the closed directory, the program root, the place of tests and `just lint-explain PATH`.
2. Glossary (AC13): «корень программы» and «вход» without main.rs, each text approved by the user in chat.
3. Acceptance record, archive, pin, merge.
