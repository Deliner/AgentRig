---
name: gate-the-tests
description: Declare a Rust tests directory under cfg(test), so that it is compiled only into the test build, and move code that working code uses out of it into the directory that owns it.
---

# Keep tests out of the product

A `tests` directory declared without `#[cfg(test)]` is compiled into the
program its users run. Working code can then call a helper written for tests,
with its fixed values and its panics, and nothing stops it.

1. Find who uses the module: working code, tests of this crate or tests of
   another crate.
2. When only tests of this crate use it, declare it as
   `#[cfg(test)] mod tests;` in the directory entry `mod.rs` or `lib.rs`.
3. When working code uses an item of it, move the item into the file of the
   working code that owns its meaning, and let the tests use it from there.
   Then declare the rest under `#[cfg(test)]`.
4. When a feature such as `testing` opens the module to another crate, remove
   the feature: `#[cfg(any(test, feature = "testing"))]` compiles the tests
   into every build that enables it. Give the tests of the other crate their
   own helpers in its `tests` directory, or test the behavior through the API
   the crate promises.
5. Keep helpers that several directories' tests share in the `tests` directory
   beside `lib.rs`. When Cargo would take the files there for integration
   tests, set `autotests = false` in the `[package]` table and list real
   integration tests as `[[test]]`.
6. Build the product and the tests, run the affected tests and rerun the
   reported lint check.

## Rule binding

The measurement reports each Rust module declaration outside a `tests`
directory whose name, `#[path]` value or enclosing inline module names a
`tests` directory, unless the declaration or a module around it carries a
condition that holds only in the test build: `#[cfg(test)]` or
`#[cfg(all(test, ..))]`. A condition that another build can meet, such as
`any(test, feature = "testing")`, does not count. The rule accepts no
exception. Do not rename the directory, exclude the file or weaken the rule
merely to pass. Apply complexity-discipline; stop when the product builds
without the `tests` directory and the affected tests pass.
