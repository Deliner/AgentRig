# State

## Focus

RIG-249, know every standard Rust attribute in the architecture analysis. This VAC accepts two rare spellings of
standard attributes that the sixth branch review proved to be still refused.

## Workspace

Branch: feature/RIG-249-know-standard-attributes. Revision: b393c64f8006dd2b5f88a348ca3529b9929a17de. Scratch files:
.tmp/RIG-249.

## Progress

- In macro tokens an attribute also starts after a repetition that ends in a comma; after any other repetition not.
- A comment inside the path of an attribute outside macro tokens is no part of its name.
- `unsafe` no longer carries the place of a tool's name: the compiler accepts none there.
- The comparison of the scenarios with the tests on b393c64f found all nine scenarios checked.

## Verification

- The new cases failed on the code of b393c64f; after the repair the tests of structural_lint pass and lint is silent.
- Each deliberate break in break_places.py fails its test.
- The proof of the review is clean on the new program; a macro of 20000 paths takes as long as before.

## Blockers

None for this card. The text of RIG-252 needs the user's word before its delivery.

## Next action

Commit, then a new review of the whole branch and a new comparison of the scenarios with the tests by new agents.
