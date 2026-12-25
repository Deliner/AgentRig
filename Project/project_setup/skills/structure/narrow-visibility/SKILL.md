---
name: narrow-visibility
description: Replace pub on a Rust item its directory's entry does not open with pub(super) or no modifier, open a type an opened function names with pub use, and replace pub(in path), so that a modifier shows how far an item reaches.
---

# Let the modifier show how far an item reaches

The modifier of a Rust item states whom the item is for:

| Modifier | The item serves |
| --- | --- |
| none | its own file |
| `pub(super)` | the files of its directory, `tests/` included |
| `pub` | other directories: the entry opens it with `pub use` |

A `pub` item the entry does not open claims to be the API of its directory
while nobody outside may use it, so a reader cannot tell what may change freely.

## Repair

1. Search for the uses of the reported item.
2. Only its own file uses it: remove the modifier.
3. Other files of its directory in the same crate use it: write `pub(super)`.
4. In both cases leave the entry `mod.rs` or `lib.rs` as it is. Never open an
   item only so that the finding passes.

Open the item in the entry with `pub use file::Item;` and keep its `pub` in three
cases, because it already is part of the API:

- It is a type or trait in the signature of an opened function, in a `pub` field
  or method of an opened type, or in a bound. The compiler names such an item in
  its `private_interfaces` and `private_bounds` lints once it is lowered.
- Code outside the directory uses it through `pub mod`. Open it, let that code
  name it through the entry and declare the module with a private `mod`, unless
  the next case needs it `pub`.
- Another crate inside the directory uses it, such as `main.rs`, a file in `bin/`
  or a nested package below `lib.rs`. `pub(super)` does not reach another crate.
  Open the item and leave that crate and `pub mod` as they are: there the code
  names the file, `package::file::item`, since `entry-use` refuses a name taken
  from the entry of its own directory or one above.

When nobody outside writes the name of an opened type, `cargo build` warns that
its `pub use` is unused. Keep the line: the lint check drops that warning when an
entry `mod.rs` names the type through the file beside it that declares the type,
`pub use file::Type;`, and reports it for any other name or path.

An entry line `pub(super) use` or `pub(crate) use` does not open an item. Write
`pub use`: the modules above already limit where the name is seen.

For `pub(in path)` write `pub(super)` when that reaches every user, `pub` on a
field or a method, whose type already limits it, and otherwise decide as for an
item above.

Lowering an item can make the compiler report it as unused: then delete it.

## Rule binding

The rule `unopened-pub` reports a `pub` function, type, trait, constant or
static at the top level of a Rust file whose directory has an entry `mod.rs` or
`lib.rs` in the same crate, when that entry has no `pub use` that leads to the
item by name, in a group, under a new name or through a glob. Only the entry of
the file's own directory decides. It also reports every `pub(in path)`. Fields,
methods, macros, items inside a nested `mod` or a file taken by `include!`,
files in a directory without an entry and test code keep their `pub`. A needless `pub(crate)` is left to
`clippy::redundant_pub_crate`. The modules come from the project's
directory-architecture rule, and the rule accepts no exception. Do not exclude
the file or weaken the rule merely to pass. Build, run the affected tests and
rerun the reported lint check. Apply complexity-discipline; stop when every
`pub` is opened by its entry.
