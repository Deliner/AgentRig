---
name: move-out-of-entry
description: Move code out of a directory entry into a file named by its meaning, and let the directory's own code use the file that defines an item instead of the entry, so the entry stays the directory's table of contents, never by moving the item into a types, common or utils dump.
---

# Keep the entry a table of contents

The entry `mod.rs`, `lib.rs` or `__init__.py` tells a reader what a directory
holds and what it gives to other directories: its parts and its API. A Rust
entry holds only module declarations, `use` and `pub use` lines, attributes,
documentation and comments. Code in it hides from the names of the files, and
when files of the directory, or of a directory below it, take items from the
entry, a change to it can break the code it describes.

1. Read the finding. `entry-code` names an item the entry defines: go to
   step 3. `entry-use` names a `file:line` that uses the entry: find the item
   the source takes from it. A reexport in the entry counts as a use of the
   entry.
2. When the entry only reexports the item, change the use to the file that
   defines it, such as `super::job::Job` instead of `super::Job`, or
   `from jobs.job import Job` instead of `from jobs import Job`.
3. When the entry defines the item, move it into a file of the directory
   named by its meaning, an existing file that owns the responsibility or a
   new one named for it, and let the directory's own code use that file.
   Move a function that wires the parts together the same way, into a file
   named for the step it performs. Give the body of `mod inner { .. }` its
   own file.
   Keep a reexport in the entry only when the item is the directory's API
   for other directories. Choose the file so that the directory's files do
   not come to use each other in a cycle, which file-cycle reports.
4. When a subdirectory that the entry uses needs the item too, place the
   item in a separate sibling part that both use. Leaving it in the entry
   would make the entry and the subdirectory a directory cycle.
5. Update the architecture.yaml inventory for each new or moved file, build,
   run the affected tests and rerun the reported lint check.

Never move the item into a file named `types`, `common`, `utils`, `helpers`
or another name that says where items lie rather than what they do. A Python
`__init__.py` may keep functions that form the directory's API, but the
directory's own code does not call it.

## Rule binding

`entry-code` reports every item of a `mod.rs` or `lib.rs` outside a `tests`
directory, at its line, other than a module declaration without a body, a
`use`, an attribute, documentation or a comment. A function under
`#[proc_macro]`, `#[proc_macro_derive]` or `#[proc_macro_attribute]` stays in
`lib.rs`, where the compiler requires it; it only calls the file that holds
the work. A program root such as `main.rs` is not an entry.

`entry-use` reads the dependencies the project's directory-architecture
rule resolves and reports every use, outside test code, of the entry of the
using file's directory or of a directory above it, with `file:line` and the
entry. Module declarations such as `mod child;` and the packages a Python
import initializes on its way, such as `jobs/__init__.py` for
`from jobs.job import Job`, are not uses. Test code may use the entry. Neither
rule accepts an exception. Do not exclude the directory or weaken the rule
merely to pass. Apply complexity-discipline; stop when the entry holds no
code, the directory's own code does not use it and the affected tests pass.
