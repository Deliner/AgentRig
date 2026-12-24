# State

## Focus

RIG-235, structure of a Rust project. VAC: pin the runtime that knows entry-code, program-root and tests-in-product.

## Workspace

Branch: feature/RIG-235-structure-rules
Revision: 0bbe00c5964af7382915535cb76a8e9feb857bf6

## Progress

- `just propose-pin HEAD` gated the branch, installed 0bbe00c and wrote it into tooling/distribution/stable.txt.

## Verification

- The branch gate inside propose-pin passed on 0bbe00c.

## Blockers

None.

## Next action

1. Enable the three rules in .agentrig/lint.yaml and in `cataloged` of Project/project_setup/bundle/lint.rs.
2. Dissolve Project/shared (AC2, AC12), then skills (AC1, AC10), decisions, instructions and glossary (AC13).
   The exceptions of D106 and D109 lie in Project/shared, so moving them needs `! just approve` again.
