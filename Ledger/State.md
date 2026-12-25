# State

## Focus

RIG-234: repair what the fifth review of the branch proved: skill texts that contradict the rule unopened-pub.

## Workspace

Branch: feature/RIG-234-visible-through-entry
Revision: 3d8c28f9770687272f44b2b733fe346a6094aff8
Base: master at c62298e.

## Progress

- The skill anchor-at-crate told to write `pub(in crate::feature)`, which unopened-pub reports; it now sends to
  narrow-visibility.
- The descriptions of use-plain-pub in two contracts now name `pub(super)` beside `pub`.
- A new test checks the skills of both rules that report `pub(in super::super)`.

## Verification

- The new test failed on the old text of anchor-at-crate and passes on the new one.
- 136 tests of project_setup, skills, discovery and source parsers pass; lint is clean.

## Blockers

None.

## Next action

A new review of the whole branch and a comparison of the scenarios with the tests; then results, archive, pin, merge.
