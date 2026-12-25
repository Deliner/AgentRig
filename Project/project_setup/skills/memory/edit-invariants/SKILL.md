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

## Turn each criterion of a card into an invariant

A criterion is a requirement that stays checked after its card is delivered. When
you deliver a card, record what each criterion demands as an invariant with its
marked test, or take a recorded one that already demands it, and write under the
heading of the criterion, on a line of its own:

```
Invariant: INNN
```

A criterion that needs several invariants has one such line for each, and one
invariant may serve several criteria. The line records the delivery: it changes no
contract and needs no agreement or new blind reading. A record that gets another
number at a rebase gets it in these lines too: the rig sees only that the number
is recorded, not that it is the right one.

A criterion that no program can check, such as a rule of a skill or the result of
a study, has the line `Check: manual` instead and becomes no invariant. Only the
user agrees to that line, together with the card (edit-backlog). When it turns out
at delivery that a criterion without it cannot have a test, do not add it: leave
the card undelivered, tell the user why no test is possible and wait until the
user agrees to the change of the card.

`just ledger archive KEY-N` and the commit that brings a card into Archive/ refuse
a criterion with neither line, with both, or with an invariant that Invariants.md
does not hold. A card that Archive/ of the base branch holds, here or as last
fetched from the `remote` that .agentrig/git.yaml names, is not checked again;
until the merge every commit of the branch checks it. When a refusal names a card
that another branch delivered long ago, the base branch here is behind: update it
and leave that card as it is.

## Compare the scenarios with the tests

Before `just ledger archive KEY-N`, start a new subagent. Give it the card with its
scenarios.md, the tests of the invariants its criteria name, and each test of
another invariant that the branch changed together with the rule of that invariant,
and this task, kept verbatim:

> Для каждого сценария найди место в тесте, которое создаёт условия из `Given`, выполняет действие из `When` и проверяет исход из `Then` с теми же значениями. Назови сценарии без такой проверки; проверки, которые проверяют не то, что сказано в сценарии, или меньше; проверки, которые пройдут и при нарушенном сценарии. Изменённый тест другого инварианта сверь так же с его правилом. Для каждого случая приведи строку сценария или правило и место в тесте. Ничего не исправляй. Отвечай на языке карточки.

It gets no explanation of yours. A card whose criteria are all marked
`Check: manual`, on a branch that changed no test of an invariant, needs no
comparison. For each mismatch it names, repair the test and repeat the comparison.
When you disagree with one, let a run decide: break the scenario in the code on
purpose and run the test. If the test fails, the mismatch is dropped; if it passes,
repair the test and repeat the comparison. Remove the break from the code either
way. Deliver the card once no mismatch is left. When such a test changes afterwards,
as in a repair after the review, repeat the comparison before the merge. The rig
does not check that the comparison took place.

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
