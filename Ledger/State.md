# State

## Focus

RIG-230 conformance, second move: `shared/strict_yaml` decodes what its caller reads and depends on no directory.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 2eb9d5967331f611b320016abdf74e66fc6e6666
Untracked Backlog cards RIG-218 to RIG-221, RIG-226 and RIG-227 are unrelated user work and stay unstaged.

## Progress

`strict_yaml::read` takes the file reader from its caller; `read_document` had no other user and is gone.

## Verification

Candidate lint is clean; `shared::strict_yaml::` and `project_config::` tests passed (16). The commit gate checks the
staged tree.

## Blockers

None.

## Next action

Make `shared/vcs`, `shared/diagnostics` and `rule_identities` conform as the triage table names, then settle the six
directories without a chosen exit.
