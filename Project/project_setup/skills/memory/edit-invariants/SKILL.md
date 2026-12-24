---
name: edit-invariants
description: Maintain observable predicates linked to exact executable tests.
---

# Bind an enduring requirement to evidence that can refute it

An invariant states an observable property that must hold within a defined scope.
Its check must distinguish that property from a superficially successful result.
Apply norm-or-choice.

Establish the predicate and the exact verification that would fail if it were
violated. Keep the requirement, marked test and executable selection aligned.
Finding a test is not evidence that it ran; a passing unrelated or weaker test
does not establish the predicate.

A committed rule is not rewritten: to change it, cancel it with every mention
and record a new one under the next number. Its test may change while the rule
stays; do not weaken the test merely to obtain a passing result. If the evidence
is unavailable, retain that distinction rather than reporting verification.

## Repository binding

`Invariants.md` holds a line `Next: INNN` and the table
`| ID | Invariant | Enforced by |`, whose ID links the record and whose last cell
links the test function. A new invariant takes the number of the Next line;
numbers are never issued again. `Invariants/NNN.md` holds the line `# INNN` or
`# INNN — TITLE`, no other text above the first section, `## Predicate`,
`## Oracle` and `## Почему`, which says why the rule must hold; links to
decisions and invariants stand there.

Place `INVARIANT: INNN` before the test declaration, which in Rust carries a
test attribute and a module path that no other test of the workspace has.
Configure the exact runner target and check in .agentrig/oracles.yaml, including
class/module scope. Verify discovery and execution of that target. An edit of the marked test is stopped
until the rule has been read with `just invariant INNN`.
