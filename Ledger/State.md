# State

## Focus

RIG-230 conformance: the structural_lint facade becomes declarations only, the last of 11 over-limit directories.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: dffc4d6f325740b1ebf9ff57109c221f7af2f8d4
Untracked Backlog drafts RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated work and stay unstaged.

## Progress

structural_lint declares its parts only; Inventory is the leaf targeting/inventory (D016), the program-language check
has rule_evaluation/program_languages.rs (D198), clippy settings take the manifest path and the dependents budget of
structural_lint is removed. Consumers use the parts directly.

## Verification

Candidate lint, config check, format check and memory check pass; 587 tests of the affected areas pass.

## Blockers

None.

## Next action

Make contract rules ignore the dependents field and apply the fixed limit 6, after removing the last budget line
in shared/testing/architecture.yaml; then the strict architecture.yaml schema of AC1 and the lint weakening
approval of AC5.
