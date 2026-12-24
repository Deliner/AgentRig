---
name: refactor-large-directory
description: Choose responsibility and change boundaries before structural work, or repair directory size, architecture inventory and dependency findings while preserving behavior.
---

# Organize by responsibility and reason to change

Make a small part of the structure sufficient to identify its responsibility,
what can change independently, how consumers reach it and the minimum context
needed to continue work. Reduce the cost of finding, reading and reasoning about
the relevant behavior while preserving its contract.

Read the task or finding, affected architecture.yaml contracts and enclosing
boundaries. Establish behavior, consumers, state, tests, actual dependencies and
required path compatibility before choosing a partition. Technology, existing
entity names or historical location alone do not establish ownership.

## The structure lint holds

Write code that fits this structure at once. Each limit closes one place where
errors arise:

| Limit | Error it prevents |
| --- | --- |
| size of a file and a function, nesting, branches | a branch nobody noticed or tested |
| number of parameters | swapped arguments, a function with several duties |
| no cycles, a bounded number of directories a file uses | an edit that breaks a distant place |
| a closed directory whose entry is a table of contents | outside code holding an inner detail, which then cannot change |
| no `shared`, `common`, `utils`, `helpers` or `misc` directory | a dump that everything depends on |
| `tests` compiled only for tests | the program calling code written for tests |

`just lint-explain PATH` shows the rules and limits in force for a file or
directory.

- **Closed directory.** Code outside uses a directory only through its entry. A
  Rust directory whose only own code is a `mod.rs` of submodule declarations is
  open: outside code goes to the entries of its subdirectories.
- **Entry.** `mod.rs`, a crate's `lib.rs` or `__init__.py` is the table of
  contents of its directory. In Rust it holds module declarations, `use` and
  `pub use` lines, attributes and documentation, never a function, type,
  constant or implementation; those live in files named by their meaning. The
  directory's own code uses those files, not the entry.
- **Program root.** The file Cargo starts a program from, such as `main.rs`,
  is not an entry. It starts the program and may wire its parts, but declares no
  modules: the crate's `lib.rs` does, so tests and other programs reach them.
- **Tests.** Tests of a directory and their helpers live in its `tests`
  directory, declared `#[cfg(test)] mod tests;` in the entry. Helpers that
  several directories' tests use live in `tests` beside `lib.rs`.

## Semantic roles

These roles describe responsibility and dependency relationships. They do not
prescribe directory names, a fixed tree or a separate container for each role.

- Area: a broad responsibility whose changes share a common cause.
- Unit: the smallest autonomous behavior that can be understood, changed and
  verified locally; autonomy does not require copying the capabilities it uses.
- Public: the unit's sole surface for external interaction.
- Application: scenario orchestration and coordination of internal capabilities.
- Core: rules and models meaningful independently of invocation and infrastructure.
- Adapters: the connection between the internal model and the external environment.
- Tests: local verification of the unit's contract and behavior.
- Capability: a responsibility with independent meaning and multiple consumers.

Choose physical structure according to actual behavioral complexity. A simple
unit may keep its implementation together; separate internal roles only when
they need independently meaningful boundaries. Containers may have different
depths while components with the same role retain equivalent architectural
relationships. Every additional level must have a responsibility explainable
without referring to its position in the tree.

## Ownership and dependencies

Keep behavior, data, adapters and tests with their owner and common reason to
change. Owning a scenario does not imply owning every capability it uses.
Behavior that several units use needs an independent responsibility, and its
directory is named by that responsibility, not by the reuse.

Direct dependencies from concrete details toward stable responsibilities:
external toward internal, consumer toward capability, implementation toward
contract. Consumers use the owner's public surface without reaching through to
internal parts. Introduce a contract or abstraction only for a real relationship;
the role vocabulary does not require an extra interface or build package.

Keep the actual architectural dependency graph acyclic. Direct and indirect
cycles are violations. Check measured source dependencies, not intended ones.

The structure, its description and actual dependencies must express the same
ownership. A wider description cannot justify an accidental arrangement.

## Choose the relevant repair

- Missing or stale description: establish intended ownership from implementation
  and consumers before updating it. Do not approve misplaced elements merely
  by recording their current location.
- Excessive size: use the ownership and semantic roles above to find the
  smallest meaningful partition that resolves the finding.
- Cycle: trace actual consumers and targets. Repair the relationship at its
  owner, use an existing public boundary, or relocate misplaced responsibility
  or a genuinely shared contract when that corrects dependency direction. Add an
  interface only for a current need.
- Wide file: a file that uses many other directories usually mixes
  responsibilities or performs program wiring. Split it by responsibility so
  each part uses its owners' public surfaces, or move the wiring into the
  program root, such as `main.rs` or `__main__.py`. Do not route uses through
  reexports or raise the budget merely to pass.
- Incomplete analysis: inspect the reported source and resolver limits. An
  unresolved local relationship cannot be called external or excluded merely
  to obtain a clean graph.

Move complete responsibilities when needed and update directly affected
consumers and references. Do not split by position or count, rename unrelated
parts, or add layers for symmetry. A separate build package requires a real
dependency, infrastructure, build or test boundary. Do not hide cycles behind
reexports or relax exclusions merely to pass. Policy changes require an actual
change in responsibility or contract.

## Repository binding and completion

Give each scoped directory one line of purpose. Register files other than the
contract individually with what belongs in each and describe children in the
separate directories block; each child has its own architecture.yaml contract,
and its line in the parent repeats the child's purpose word for word.
Express ownership through these contracts without requiring role-named directories.

A reexport in the entry is API when other directories rely on the item as the
directory's promise; a reexport added only so a finding passes, or one that
opens every part, is not.
When a finding may describe module wiring rather than an architectural
dependency, inspect the measured edge and analyzer semantics before moving code.

Lint enforces the inventory, acyclic measured dependencies among directories and
among one directory's files, entry content, use and bypass, program roots, the
place of tests, refused directory names and file fan-out; the meaning of a
public surface follows from ownership. Depth, extensive sharing, abstraction
and asymmetry prompt analysis; they are not violations by themselves.
Preserve configured hard size limits. Inventory and measured edges are mechanical
evidence; the meaning of ownership requires inspecting implementation and consumers.

Rerun lint and affected behavior checks. Verify that responsibility, independent
change and the public boundary can be recovered from a small relevant part of
the structure without tracing arbitrary fragments. Stop when the authorized
structural outcome or reported violation is resolved with preserved contracts.
If no defensible repair preserves them, report the conflict. Apply
complexity-discipline; further possible decomposition is not further required work.
