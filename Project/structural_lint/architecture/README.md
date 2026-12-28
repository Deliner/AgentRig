# Directory architecture lint

`directory-architecture` (opt-in in `agentrig lint` and `agentrig-lint`) checks contracts and cycles.

## Configuration

```yaml
- id: architecture
  kind: directory-architecture
  target: directory
  include: [src, 'src/**']
  exclude: ['src/generated', 'src/generated/**']
  extensions: [.rs, .py]
  level: error
  architecture:
    python_root: src
    rust_roots: [src/lib.rs]
    external: {rust: [std, core, alloc], python: [json]}
  error_skill: .agentrig/skills/refactor-large-directory/SKILL.md
```

Every selected directory needs a contract, even an empty one. Select a parent and its descendants (`.` is the root);
exclude a subtree with both patterns. `extensions` selects the files parsed for dependencies, not the inventory.
Resolution uses Git's tracked and unignored files, or regular files outside Git, and follows no symlink.

`architecture` and `extensions` are required. `python_root` defaults to the project root. `rust_roots` lists the crate
roots (`[]` without Rust); `rust_crates` maps further local crate names to roots also listed there. External names are
literal module or package prefixes (Rust: `std`, `core` and `alloc` by default); none hides a local path. `disallowed`
entries (`path`, `reason`, `replacement`, `allow` globs, optional `methods`) flag, outside `allow`, references to the
path or a `::` subpath, also a used name that a `*` brings, and bare calls of listed methods whose result goes to `?` or
`.map_err(Into::into)`, by name. `warning` only reports; `error` exits 1, configuration errors 2.

## Directory contracts

```yaml
purpose: Orders application service
files:
  api.py: Public entry for the orders scenario
directories:
  tests: Behavior checks owned by orders
```

A contract has `purpose`, one nonempty line, and `files` and `directories`, which register every immediate entry except
the contract by literal name with a nonempty responsibility; stale entries, wrong kinds and any other field are errors,
and so is a `directories` line that differs from the child's own `purpose`. At most 6 other directories may use the
files of a directory whose own files use another project directory, its own subdirectories included; no contract changes
the limit. Module declarations, `tests/` and `#[cfg(test)]`/`#[test]` items count on neither side. A Rust directory
whose only own code is a `mod.rs` of submodule declarations is open to `entry-bypass`: outside code takes the entry of
each subdirectory. Contracts stay in the project.

## Cycles and fan-out

Cycles use resolved edges and cite source evidence across sibling subsystems; Rust `mod child;` forms none. A file may
use source files in at most `fan_out` (default 10) other project directories; crate roots and `__main__.py` are exempt.

## Visibility

`unopened-pub` reads the same modules. It reports a `pub` item at the top level of a Rust file when the entry `mod.rs`
or `lib.rs` of that file's directory opens it with no `pub use`, its own or that of a `pub mod` written inside it, and
every `pub(in path)`. A name opens every item it stands for, also one that a nearer item of the same name shadows. Items
of a nested `mod`, of a macro call, an `extern` block or a file taken by `include!` are not checked. A directory is
skipped when its entry opens names by an import that is not resolved, or by a path through a name that `*` or a macro
there may bring as a module, unless the file declares it or imports it from the crate.

## Analysis limits

Tree-sitter extracts references without executing project code. Malformed syntax, unresolved references and unsupported
forms are incomplete-analysis findings at the configured level; this is not a compiler.

- Rust 2018+: modules, literal `#[path]`, imports, aliases, globs and `Self`; paths in macro arguments and
  `macro_rules!` bodies, literal `include!` and resource includes, standard derives, serde callbacks and external
  attribute macros. A name means what the asking code sees, the nearest block first, a type parameter its bounds: before
  `::` or as a type no function, last in another path a function first, in a `use` a module first, unless its scope
  calls the bare name or passes it to a call; a closed `use` its scope never writes is a module only when a path below
  goes through it; macro text has to call the name and name nothing else so, where a path is a type only by a sign
  beside it. The line `extern crate` counts on no file. Attributes of Rust and names after `clippy::`, `diagnostic::` or
  `rustfmt::` are no references. An attribute in `cfg_attr` counts as without it, but a `path` there is incomplete and a
  test mark marks no test. `OUT_DIR` includes and macro calls among items leave names of a module unresolved. `#[cfg]`
  over tests, platforms and features keeps each branch: a closed name there hides no open one, a `use` precedes a type
  or value under another, two `use` or modules of one name fail. In macro text metavariable paths and one-word
  attributes are unseen; in `#[…]` names after these tools, lints in `allow(…)` and `arm::…` in `instruction_set` are no
  references. Unresolved macros, local attribute macros, computed includes and other `#[cfg]` are incomplete.
- Python: one import root, absolute and relative imports, package initializers, namespace submodules and literal runtime
  imports. Ambiguous members, wildcard exports, namespace-only imports and loader aliases fail or are incomplete. `.pyi`
  is parsed but is not a runtime target.
