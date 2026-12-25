---
name: sync-before-rename
description: Sync a written file to the disk before renaming it to its final name, or record why losing the file is acceptable.
---

# Put the content on the disk before the name

Writing a file under a temporary name and renaming it keeps readers from seeing
half of it, but not a power loss: the system may put the new name on the disk
before the content. After the restart the final name then holds an empty or
partial file, and the old content is gone.

1. Keep the handle of the written file and sync it after the last write:

   ```rust
   let mut file = File::create(&draft)?;
   file.write_all(text.as_bytes())?;
   file.sync_all()?;
   fs::rename(&draft, path)?;
   ```

   Replace `fs::write` by these calls. For a file that `fs::copy` made, open the
   copy for writing and call `sync_all` on that handle.
2. Pass the error of `sync_all` on: after it the content may not be on the disk,
   so the rename must not run.
3. When the project already has an owner that replaces files this way, call it
   instead of repeating the steps.
4. When the file may be lost, such as a cache that the program builds again,
   record that as a decision with edit-decisions and put its exception
   `// DECISION: DNNN RULE`, RULE being the rule ID the finding names, alone
   on the line directly above the rename. List it in the decision as
   `[exception RULE](FILE)`; the user approves a new exception through
   propose-protected-change.
5. Rerun the reported lint check and the affected behavior checks.

## Rule binding

The measurement flags every Rust `fs::rename` whose first argument is a path the
same function wrote before it: through `fs::write`, as the target of `fs::copy`,
through `File::create`, `File::create_new` or an `OpenOptions` chain that opens
for writing, or by `write`, `write_all` or `flush` on a handle one of them
returned. A write or a sync in another branch of the same `if` or `match`, or in
a block that leaves the function, ends the turn of the loop or leaves the
labelled block holding the rename, does not count. A `.sync_all()` or `.sync_data()` call between a
write and the rename clears that write, unless its handle belongs to another path
or it stands in another branch than the write; every write needs one.
A sync under a condition of its own, such as `if durable`, clears it too.
A write through `write!` or `writeln!`, also one after the sync, is not seen,
nor is a file function called with explicit type arguments or by a name that is
renamed, imported with `*` or taken from a module in another file.
Paths are compared as text without `&`, `.as_path()` and `.clone()`, and their
names must be the same variables, so a path held by another variable or bound
anew under the same name, a write inside another function and a file that
function only received are not seen. Test code is not measured. An exception
naming this rule, `unsynced-rename` by default, on the line directly above the
rename lifts the finding; a bare `DECISION:` or `INVARIANT:` reference lifts
nothing. Do not weaken the rule or its selectors merely to pass. Apply
complexity-discipline; stop when the file is synced before its rename or an
approved exception lifts the finding.
