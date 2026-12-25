---
name: testing-discipline
description: Place a test by the behavior it exercises and assert observable behavior through the public surface.
---

# Test the behavior a user sees, through the public surface

A test states what the code does for its caller, not how it is built. Written
this way it survives refactoring and never forces internals to leak.

1. Place the test by the behavior it exercises. Put it beside the unit it
   checks. If it exercises behavior spanning several units, raise it to their
   common owner; if it checks one narrower unit, lower it there. Derive the
   level from the owning directory and its architecture contract, not from
   convenience.
2. Enter only through the public surface. Call the public entry points of the
   thing under test. An item made public solely so a test can reach it is a
   defect: make it private, crate-local or test-scoped, or exercise it through a
   public path. Do not keep the widened visibility.
3. Assert observable behavior, not internal state. Check the result the caller
   observes, not private fields, intermediate values or representation.
4. Use no back doors. Do not reach private internals through direct field
   access, reflection or test-only hooks; that re-creates the coupling points 2
   and 3 remove.
5. Name the behavior, not the mechanism. The test name states the capability it
   pins, so a reader learns the contract without reading the body.
6. Do not duplicate coverage downward. When a behavior is covered at its proper
   level, do not re-assert it through a lower level's internals; keep one
   behavioral test at the owner.
7. Make each test deterministic. Pin behavior through injected or fixture values,
   not wall-clock time, random seeds, the network, the filesystem outside a temp
   area, or another test's side effects or order. A test that turns on anything
   but the code under test is a defect; fix the dependence rather than disabling
   the test.
8. Keep test seams out of production code. A hook, override, environment
   switch or `cfg!(test)` branch that exists only so a test can steer the code
   is a defect: pass the dependency (clock, filesystem root, command runner)
   through the public surface, so production and tests take the same path. A
   seam at a security, linker or test-runtime boundary is the exception and
   carries the decision that names that boundary: as the exception
   `// DECISION: DNNN RULE` above a line a rule such as `test-substitution`
   reports, otherwise as a `// DECISION: DNNN` reference.
9. Test a criterion of a card with the values of its scenarios. The test of the
   invariant that a line `Invariant: INNN` names creates what Given states, does
   what When states and checks what Then states: a refusal at 101 characters is
   tested at 101, not at 200. Before the card is delivered, a new subagent
   compares the scenarios with the tests by edit-invariants. A criterion marked
   `Check: manual` has no test; only the user agrees to that mark.

Stop when each changed behavior is pinned through its public surface at its
owner. Apply complexity-discipline. A no-op or pure prose change needs no test.

## Enforcement

A principle can become a lint rule only when it can be checked statically without
false positives, and an agent proposes one only on the evidence edit-backlog names.
The decidable parts are rules: `test-placement` reports Rust and Python test code
outside a `tests/` directory (1), `test-in-code-file` Rust test code inside a code file, where it reaches the file's private items (2, 4),
`untargeted-panic` a `#[should_panic]` without `expected` (3),
`fixed-test-port` a test bound to a fixed port (7), `test-substitution` an item
compiled only outside tests, such as under `cfg(not(test))` (8), and
`disabled-test` a test disabled without an approved exception.

The rest are review norms. The level of a test (1) is not decidable: an import
edge shows that a test depends on code, not whether that code is the behavior
under test or an incidental shared type. Public surface and back doors beyond
test code in a code file (2, 4) need symbol visibility or reverse-reference analysis, which does not exist.
Determinism beyond a fixed port (7) is not syntactic: a call to a clock, RNG or
the network is not by itself a nondeterminism bug. Seams beyond test-only
compilation (8) are not either: a parameter or `cfg` branch does not say
whether a test is its only caller. A finding of either kind is repaired here.
