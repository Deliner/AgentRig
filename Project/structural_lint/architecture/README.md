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

Every selected directory needs a contract, including documentation, resource and empty directories. Select a parent
and its descendants (`.` is the root); exclude a subtree with both patterns. `extensions` selects the immediate files
parsed for dependencies; inventory coverage does not depend on it. Resolution uses Git's tracked and unignored files,
or regular non-symlink files outside Git; Git metadata and symlinked directories are skipped.

`architecture` and explicit extensions are required. `python_root` defaults to the project root. `rust_roots` lists
the actual crate roots (`[]` without Rust); `rust_crates` maps further local crate names to roots also listed there.
External names are literal module or package prefixes; Rust defaults to `std`, `core` and `alloc`, and none hides a
locally resolved path. `disallowed` entries (`path`, `reason`, `replacement`, `allow` globs, optional `methods`) flag,
outside `allow`, references to the path or a `::` subpath and bare calls of listed methods whose result goes straight
to `?` or `.map_err(Into::into)`, by name. `warning` level only reports; `error` exits 1, configuration errors 2.

## Directory contracts

```yaml
purpose: Orders application service
files:
  api.py: Public entry for the orders scenario
directories:
  tests: Behavior checks owned by orders
```

A contract has `purpose`, one nonempty line, and `files` and `directories`, which register every immediate entry
except the contract by literal name with a nonempty responsibility; stale entries, wrong kinds and any other field are
errors, and so is a `directories` line that differs from the child's own `purpose`. At most 6 other directories may use
the files of a directory whose own files use another project directory, its own subdirectories included; no contract
changes the limit. Module declarations, `tests/` and `#[cfg(test)]`/`#[test]` items count on neither side. A Rust
directory whose only own code is a `mod.rs` of submodule declarations is open to `entry-bypass`: outside code takes the
entry of each subdirectory. Contracts stay in the project.

## Cycles and fan-out

Cycles use resolved edges and cite source evidence across sibling subsystems; Rust `mod child;` forms none. A file may
use source files in at most `fan_out` (default 10) other project directories; crate roots and `__main__.py` are exempt.

## Visibility

`unopened-pub` reads the same modules. It reports a `pub` item at the top level of a Rust file when the entry `mod.rs`
or `lib.rs` of that file's directory opens it with no `pub use`, and every `pub(in path)`. A name opens every item it
stands for, also one that a nearer item of the same name shadows. The rule does not check items of a nested `mod`, of
a macro call, an `extern` block or a file taken by `include!`. It skips a directory whose entry opens names by an
import it cannot resolve, or by a path through a name that `*` or a macro in that file may bring as a module; a
module or type the file declares and an import of a module of the crate leave no such doubt.

## Analysis limits

Tree-sitter extracts references without executing project code. Malformed syntax, unresolved references and
unsupported forms are incomplete-analysis findings at the configured level; this is not a compiler.

- Rust 2018+: modules, literal `#[path]`, imports, aliases, globs and `Self`; paths in macro arguments and
  `macro_rules!` bodies, literal `include!` and resource includes, standard derives, serde callbacks and external
  attribute macros. A name means what the asking code sees: before `::` a module or type, last in a path a function
  first, in a `use` a module first, unless its scope calls the bare name or passes it to a call. Attributes of the Rust
  Reference for the rig's Rust version and any name after `clippy::`, `diagnostic::` or `rustfmt::` are no references.
  An attribute in `cfg_attr` counts as written without it, but a module file chosen by a condition (`path`) is
  incomplete, and a test mark such as `cfg_attr(unix, test)` leaves its item code of the program. `OUT_DIR` includes and
  item-position macro calls leave unresolved names in their module. `#[cfg]` over test and platform predicates keeps
  every branch; duplicate bindings under exclusive predicates fail. Metavariable paths and one-word attributes in macro
  tokens are invisible. `#[…]` in macro tokens is read as an attribute whatever the macro takes it for: the name after a
  tool above, a lint after `clippy::` or `rustdoc::` in `allow(…)` and its like and `arm::…` in `instruction_set` are no
  references; every other path is. Unresolved macros, local attribute macros and computed includes are incomplete.
- Python: one import root, absolute and relative imports, package initializers, namespace submodules and literal
  runtime imports. Ambiguous members, wildcard exports, namespace-only imports and loader aliases fail or are
  incomplete. `.pyi` is parsed but is not a runtime target.
