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
literal module or package prefixes (Rust: `std`, `core` and `alloc` by default); none hides a local path. These three
are one library for a banned item, but three crates for the list and for a ban of a whole one, and a prelude name
belongs to none. `disallowed` entries (`path`, `reason`, `replacement`, `allow` globs, optional `methods`) flag, outside
`allow`, uses of the path or a `::` subpath, also renamed by `use … as`, behind a `*` or in a macro, where a `use` that
names the path answers for its users, and bare calls of listed methods whose result goes to `?` or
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
whose only own code is a `mod.rs` of submodule declarations is open to `entry-bypass`: outside code takes their entries.

## Cycles and fan-out

Cycles use resolved edges and cite source evidence across sibling subsystems; Rust `mod child;` forms none. A file may
use source files in at most `fan_out` (default 10) other project directories; crate roots and `__main__.py` are exempt.

## Visibility

`unopened-pub` reads the same modules. It reports a `pub` item at the top level of a Rust file when the entry `mod.rs`
or `lib.rs` of that file's directory opens it with no `pub use`, its own or that of a `pub mod` written inside it, and
every `pub(in path)`. A name opens every item it stands for. Items of a nested `mod`, of a macro call, an `extern` block
or a file taken by `include!` are not checked, nor is a directory whose entry has an unresolved import.

## Analysis limits

No project code runs. Malformed syntax, unresolved references and unsupported forms are incomplete-analysis findings.

- Rust: rust-analyzer resolves names as edition 2021 and expands `macro_rules!`. A path counts on the file of the module
  it takes its item from, so a facade that opens the item with `pub use` counts itself, and a macro on the file that
  writes it. A name in a macro body that the calling file gives counts at the call. A `use` whose name has several
  meanings counts on those the file uses, else on each; a name below `Self` or a type parameter counts where its bound
  takes the trait that has it; a bare name in code and an `extern crate` line count on none. `#[cfg]` is read in at most
  16 builds that together hold and leave out each conditional line; a line that needs one more is incomplete, and so is
  a name the chosen mix lacks. Code that `rustc` rejects may pass. No procedural macro is expanded: an attribute of
  another crate leaves its item as written; local ones and derives but the standard and serde ones are incomplete. In
  the text of another crate's macro a type declared in a statement hides its name in the whole block, and a word before
  `=>` and a path in a serde string are not read; nor is a bare type in the body of a macro nobody calls. Other crates
  and `std` are known by the names the project writes: an unknown name behind their `*`, beside code from `OUT_DIR` or
  where a macro of another crate makes items counts on no file. Crates of a project share a feature of one name. Imports
  by `*` in a circle, a closed import that hides a name from a `*`, an import of a foreign function named as an own
  module, a macro with several definitions called in a function, and a module file declared by a macro beside `include!`
  may mean another item than for `rustc`; a chain of more than 101 `*` is an error.
- Python: one import root, absolute and relative imports, package initializers, namespace submodules and literal runtime
  imports. Ambiguous members, wildcard exports, namespace-only imports and loader aliases fail or are incomplete. `.pyi`
  is parsed but is not a runtime target.
