# State

## Focus

RIG-249: pin the revision of the rig that knows every standard Rust attribute.

## Workspace

Branch: feature/RIG-249-know-standard-attributes
Revision: a573b6b810cbaa06c544e40070316852aaef309c

## Progress

- The card is archived with its acceptance and review; `just propose-pin HEAD` installed and pinned the revision above.
- Remaining set: RIG-250, 251, 254; RIG-252 waits for the user, its card states an outcome the analysis never records.

## Verification

- The gate accepted the revision above at its commit; propose-pin ended with exit code 0.
- The code is the one of eb3af706b42b5cc73e1c27cfd06ab4d97ad28e8f, which the seventh review read.

## Blockers

None.

## Next action

Commit the pin, run `just feature-merge`, report with the question on RIG-252, then start RIG-250.
