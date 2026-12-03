# State

## Focus

RIG-222, VAC 1: a name another crate's root opens with `pub use` is charged to that root (entry), not to the file
that defines it.

## Workspace

Branch: feature/RIG-222-crate-entry
Revision: bdb1612
Uncommitted and kept out of this VAC: Backlog drafts RIG-216..RIG-221 and Ledger/Glossary.md (awaits user
agreement on shortening entry 8, which exceeds 120 characters).

## Progress

- use_aliases.rs: Query asks as `Asker::File` or `Asker::OtherCrate`; `Rust::exported` resolves a path as another
  crate does, so every `pub use` is a facade; a foreign name keeps resolving for validation.
- analysis.rs `linked`: files come only from the first local crate; a foreign name opened there charges its root.
- entry_bypass.rs: test of AC1-AC3 with findings and `lint-edges` targets; coupling.rs `edges` opened to siblings.

## Verification

- `just test structural_lint::`: 361 passed (includes the crate-cycle row of crates.rs).
- `just lint`: only glossary-width on Ledger/Glossary.md:8, outside this VAC.

## Blockers

None for this VAC.

## Next action

Commit VAC 1; agree the glossary wording; final VAC: glossary, results/ per AC, archive, propose-pin.
