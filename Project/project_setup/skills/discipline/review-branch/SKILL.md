---
name: review-branch
description: Have a new agent, who did not write the branch, look for errors of meaning in it before the merge, and settle, repair or record what it proves.
---

# Have the branch read before it is merged

Lint, tests and the gate hold the form of the code; errors of meaning pass them.
`just feature-merge` refuses a branch until the results of its card hold the
answer of a reviewing agent on the current content of the branch. A branch that
changes only cards and other files of the memory directory, ordinary Markdown
documents or the pin needs no review. Markdown that instructs an agent needs one
as code does: a skill, AGENTS.md, CLAUDE.md and their override and local forms,
and every file in `.claude`, `.codex` or `.agents`.

## Give the reviewer the result, not your reasoning

Commit all work of the card first. Then build the program at the point where the
branch left the base and at its head, each into its own directory in
`.tmp/KEY-N/`, when the project builds one; for a branch that changes only
instructions the two texts are enough. Start a new subagent, not a fork of
yourself, and give it nothing but these:

- the paths of the card and its scenarios.md, the revisions of the branch point
  and of the head, and the command that prints the diff between them;
- the paths of both programs and how to run them;
- a directory of its own in `.tmp/KEY-N/` for scripts and trial projects;
- the task below, kept verbatim.

Do not tell it how you reached the solution, what you doubt or what you already
checked: your words would steer it away from the errors you did not see.

> Найди в правке ветки ошибки смысла: такие, которые пройдут мимо компилятора, линтера, тестов и гейта. Читай правку и код вокруг неё. Суди по карточке, README и записанным решениям; объяснения автора, если встретишь их, не доказательство.
>
> Спрашивай о каждом изменённом поведении:
> - не записано ли одно правило в двух местах, и не разошлись ли они;
> - что будет при сбое, повторе, другом порядке событий, двух запусках сразу и прерванном запуске;
> - не начинается ли тест с середины вместо настоящего ввода, и упадёт ли он, если сломать то, что он проверяет;
> - не изменилось ли поведение без требования, и не осталось ли требование невыполненным.
>
> Находка — только то, что доказано: падающим тестом или скриптом либо точным путём `файл:строка` от допустимого ввода до ошибки. Каждую находку сначала попробуй опровергнуть. Остальное запиши отдельно как предположения, у каждого — самая дешёвая проверка. Ноль находок — честный ответ.
>
> Для каждой находки напиши: условие и последствие; доказательство; внесла её эта ветка или она была раньше, с проверкой на программе до ветки; какое требование нарушено; почему её не поймали; самое малое исправление; чем ты пробовал её опровергнуть. В конце назови, что ты прочитал и чего не проверил. Файлы проекта не меняй, пиши только в свою папку.

An answer that breaks off, does not say what was read or reviews another
revision is no answer: start the review again.

## Settle each finding by evidence

- A finding counts when it has a failing test or script, or an exact path from
  an input to the error. Repeat the script yourself before you act on it.
- A guess is not a finding. Record it as a guess and do not act on it alone.
- If you disagree with a finding that has only a path, write a test that follows
  the path from its input. The test fails: the finding counts. It passes: the
  finding is withdrawn, and the record names the test. Without such a test the
  finding stands.
- Whether an error is old is decided by the program or code at the branch point,
  not by opinion.

An error this branch brought in is repaired before the merge, with a test that
failed without the repair, and the new commit is reviewed again. An error older
than the branch is saved at once as a draft, without asking the user:
`just ledger new "title"`, in the form of edit-backlog, with the condition, the
consequence and the evidence. It does not hold the branch. Zero findings is a
valid answer.

## Keep the answer

Write `results/review.md` of the card: the findings with their evidence and what
became of each, the guesses, what the reviewer read and did not verify, and one
line that names the full hash of the commit it read:

```
Reviewed: 0123456789abcdef0123456789abcdef01234567
```

Commit it. The rig reads only that line. Commits that change only the memory
directory, ordinary documents or the pin keep the answer valid, the hand repair
of a conflict in them too. So does a rebase when the reviewed commit and the new
base merge without a conflict in any other file; one that `.gitattributes` gives
a merge driver, such as `merge=union`, may still need another review. Every
other change of the branch, such as the hand repair of a conflict in code, needs
a new review. After a rebase merge in the clone that still holds the reviewed
commit; another clone refuses the answer.
For a second review give the new agent the same task and the diff of the whole
branch, and name the paths changed since the first; replace the old line with
the new hash. The rig cannot tell who wrote the answer: never write the line
without a review.
