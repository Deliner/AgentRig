# State

## Focus

RIG-234, first VAC: the rule kind `unopened-pub` with its skill `narrow-visibility`, not yet enabled.

## Workspace

Branch: feature/RIG-234-visible-through-entry, started from master dd061e7.

## Progress

The rule reads the modules of the directory-architecture rule and reports a `pub` item that its directory's entry does
not open and every `pub(in path)`. The skill tells how to lower or open an item; `use-plain-pub` agrees with it.
Neither `.agentrig/lint.yaml` nor the init catalog names the rule: the installed runtime does not know the kind yet.

## Verification

Tests of structural_lint::tests::architecture, discovery, source_parsers and project_setup pass; `just lint` is clean.
A copy of the rig with the rule enabled has 269 findings in 115 files, all of this rule, and no resolver failure.

## Blockers

None.

## Next action

Pin this revision, bring the code of the rig in line with the rule, then enable it in the rig and in the init catalog.
