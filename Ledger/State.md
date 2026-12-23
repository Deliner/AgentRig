# State

## Focus

RIG-240, VAC 1: the candidate is rebuilt whenever anything it compiles changed, also during the build (p17.3, p27.1,
p27.20).

## Workspace

Branch: feature/RIG-240-safe-merge
Revision: ea3fe29
The working tree also holds the repair of the other findings, which is the next VAC and is not staged here.

## Progress

The build signature covers every file of Project and the toolchain file; a source changed since the build started
leaves no reusable signature. The launcher tests cover both.

## Verification

On the whole working tree: 854 tests and 2 of grammar_names pass, candidate lint and config-check pass.

## Blockers

None.

## Next action

Commit the repair of the remaining findings, then record the acceptance and pin the runtime. Merge only on the user's
word.
