# State

## Focus

RIG-249, know every standard Rust attribute in the architecture analysis. This VAC repairs what the fifth branch
review proved: a lookup in the project decided what a name like a tool's means in macro tokens.

## Workspace

Branch: feature/RIG-249-know-standard-attributes. Revision: 9688d53f87893c20ab955ba01dfcb1f4619df9bc. Scratch files:
.tmp/RIG-249.

## Progress

- In macro tokens a path is no reference only when it is a tool's name and stands where the language takes one: the
  name of an attribute, a lint in `allow` and its like, an instruction set. The new file macro_attributes.rs decides it.
- The target RustTool, its arms and the lookup that forgave it are removed; every other path is resolved as before.
- README states the rule and its limit: `#[…]` in macro tokens is read as an attribute.

## Verification

- The new tests failed on the code of 9688d53f; after the repair the tests of structural_lint pass and lint is silent.
- Each deliberate break in break_places.py fails its test.
- On 561 published crates no finding of the base program is lost; 90 are read whole, 33 before the branch.
- The examples of the third, fourth and fifth review keep each cycle and entry bypass, but one the README names.
- A macro of 20000 paths is analyzed about as fast as before.

## Blockers

None for this card. The text of RIG-252 needs the user's word before its delivery.

## Next action

Commit, then a new review of the whole branch and a new comparison of the scenarios with the tests by new agents.
