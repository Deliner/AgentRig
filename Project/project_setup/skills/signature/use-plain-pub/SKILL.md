---
name: use-plain-pub
description: Replace a pub(crate) item inside a module that is not visible outside the crate with pub when its directory's entry opens it and with pub(super) otherwise, since the module already limits where the item is seen.
---

# Let the module limit an item

A `pub(crate)` item inside a module that no other crate can reach is visible
exactly where `pub` would make it visible: the module already ends the item's
reach. The modifier limits nothing and only reads as a limit that is not there.

1. Read the reported line and the module declarations above it, up to the crate
   root. The finding means that some module on that path is not visible outside
   the crate.
2. Replace `pub(crate)` with `pub` on a `use`, a `mod` or an item that the entry
   `mod.rs` or `lib.rs` of its directory opens with `pub use`. On any other item
   write `pub(super)`, or no modifier when only its file uses it: the rule
   `unopened-pub` rejects a `pub` the entry does not open. Change nothing else
   on it: other modifiers, attributes and the item's body stay as they are.
3. Rerun the reported lint check and the affected behavior checks.

## Rule binding

The rig's Clippy profile turns on `clippy::redundant_pub_crate` in the library,
binaries and examples of the configured Cargo manifest; tests are outside the
profile. Clippy decides what counts as redundant: an item, `use` or `mod` marked
`pub(crate)` inside a module that is itself not visible outside the crate.
A field is not reported, nor is `pub(super)` beside the crate root, where
both modifiers reach the same files. The lint check reports each message as an error naming
this skill. Do not weaken the profile merely to pass. Apply
complexity-discipline; stop when no reported item
reads `pub(crate)`.
