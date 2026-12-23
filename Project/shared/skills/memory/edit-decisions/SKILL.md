---
name: edit-decisions
description: Record the choices that still hold and why.
---

# Keep only choices that still hold

A decision records one choice between implementations and why it holds. The
registry is the current state, not a history: Git keeps what was cancelled.
Apply norm-or-choice first: a rule about how the system behaves is an invariant,
not a decision.

Establish the choice, its reasons and the rejected alternatives from the actual
evidence. A committed choice is not rewritten. To change it, remove its row, its
record and every mention, and record the new choice under the next number in the
same commit. Only a line that names a cancelled number may be rewritten.

## Record

`Decisions/NNN.md` holds the line `# DNNN`, no other text above the first
section, and these sections, none empty:

- `## Область`: структура, модель данных, алгоритм, исполнение, хранение, обмен,
  зависимость or сборка.
- `## Мотив`: производительность, безопасность, корректность, цена для агента,
  простота, кроссплатформенность, качество результата or внешнее ограничение.
- `## Замер` after Мотив when it is производительность: the measured figures.
- `## Граница доверия` after Мотив when it is безопасность: who is not trusted
  and what the choice keeps from them.
- `## Решение`: the choice itself.
- `## Почему`: checkable facts. Links to other decisions and invariants, DNNN or
  INNN, stand only here.
- `## Отвергнуто`: what each alternative offered and why it was not taken.
- `## Исключения`, only when the decision justifies lint exceptions: only lines
  `[exception RULE](FILE)`, one per file, FILE relative to the Decisions
  directory.

## Index

`Decisions.md` holds a line `Next: DNNN` and the table
`| ID | Решение | Область | Мотив |`: the number, one phrase, and the area and
motive of the record. It names no files. A new decision takes the number of the
Next line, which then moves past it; numbers are never issued again. `just ledger
decision-number` prints that number.

## Marks in code

Every decision is marked in code with a `DECISION: DNNN` comment: above the
function or type it governs, or at the start of a file it governs as a whole.
An edit of marked code is stopped until the record has been read with
`just decision DNNN`, which also shows what the decision stands on and what
stands on it. `just check --only ledger` checks the records, numbers and marks.
