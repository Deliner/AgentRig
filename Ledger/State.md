# State

## Focus

RIG-249, know every standard Rust attribute in the architecture analysis. This VAC repairs what the fourth branch
review proved: dependencies lost in macro tokens because of their place in an attribute.

## Workspace

Branch: feature/RIG-249-know-standard-attributes. Revision: f3a79fe18df15a33bea3f2bace37914d4951143a. Scratch files:
.tmp/RIG-249.

## Progress

- In macro tokens a path in an attribute that starts like the name of a tool is the new target RustTool: it is
  resolved as any path and is no reference only when the project lacks it. Nothing there is hidden by its place.
- The reading of attributes, repetitions and lint names in macro tokens is removed.
- README states the rule. RIG-265 drafts the older error with an attribute on a closure parameter.

## Verification

- The new tests failed on the code of f3a79fe1; after the repair the tests of structural_lint pass and lint is silent.
- Each deliberate break of the new code in break_tools.py fails its test.
- The examples of the third and fourth review keep every cycle and entry bypass the base program sees.

## Blockers

None for this card. The text of RIG-252 needs the user's word before its delivery.

## Next action

Commit, then a new review of the whole branch and a new comparison of the scenarios with the tests by new agents.
