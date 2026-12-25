---
name: move-into-lib-rs
description: Move the module declarations of a Rust program root such as main.rs into the crate's lib.rs, and give a crate that builds a program without lib.rs one, so that the root only starts the program and tests and other programs reach the same code.
---

# Let the program root only start the program

Cargo starts a program from its root file, such as `src/main.rs`. Modules
declared there belong to that program alone: another program of the crate and
an integration test cannot reach them, and a module declared both there and in
`lib.rs` is compiled twice as two different modules. Declared in `lib.rs`, the
code has one place and one entry.

1. When the crate has no `lib.rs`, create it beside the package's sources:
   `src/lib.rs`, or the file the `[lib]` table of `Cargo.toml` names with
   `path`.
2. Move every `mod x;` of the program root into `lib.rs` with its attributes.
   The module files stay where they are when the root and `lib.rs` share a
   directory; otherwise declare in `lib.rs` the directory that holds them and
   give that directory a `mod.rs` that declares them.
3. In the program root use the modules through the crate's name, such as
   `use tool::args::Args;`. Open to the program only what it uses: declare the
   module with `pub mod` and, when its file and the program both lie in the
   directory of `lib.rs`, open the item there with `pub use` too, as
   narrow-visibility says. Paths `crate::` inside the moved modules stay valid.
4. Move the code of a module with a body, `mod x { .. }`, into a file of that
   name before declaring it in `lib.rs`.
5. Move a test module the root declares together with the code it tests, into
   the `tests/` directory of that code.
6. Keep in the root `fn main` and what only starting the program needs.
7. Update the `architecture.yaml` contracts and the crate roots of the
   directory-architecture rule, build, run the affected tests and rerun the
   reported lint check.

## Rule binding

The measurement reads each selected `Cargo.toml`. A program is a file of a
`[[bin]]` table, `src/main.rs`, `src/bin/NAME.rs` or `src/bin/NAME/main.rs`,
the last three unless `autobins = false`. The rule reports the `Cargo.toml` of
a package that builds a program when its library file is missing or is not
named `lib.rs`, and every top-level module declaration of a program's root
file at its line. Build scripts, examples, benches and integration tests are
not programs here. The rule accepts no exception. Do not exclude the manifest
or weaken the rule merely to pass. Apply complexity-discipline; stop when the
root declares no module and the affected tests pass.
