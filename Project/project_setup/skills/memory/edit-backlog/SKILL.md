---
name: edit-backlog
description: >
  Keep ideas as drafts, grow them into agreed feature cards and keep those in
  Backlog. Use when capturing an idea, clarifying requirements, revising or
  deleting a card, preparing features for autonomous Plan execution, recording
  an error found after its merge or proposing a new lint rule or other check.
---

# Preserve intent from proposal to acceptance

A recorded outcome must retain the user's meaning across drafting, agreement,
storage and execution. More detail is useful only when it removes ambiguity
without adding behavior. Apply proactively to concrete out-of-scope ideas and
when asked to prepare or revise a feature.

A card goes one way, small work aside: Drafts/, where a thought waits unfinished, then Backlog/,
where an agreed card waits for resources, then Plan/. `just ledger cards` lists
them and `just ledger card KEY-N` shows one; read them to avoid duplicates and
preserve context. Distinguish current evidence, historical observations and
hypotheses. Do not investigate merely to fill a card or revive a rejected idea
without new evidence or instruction.

## Save and change on the user's word

In both modes a card is saved, changed, cleared of an open question, moved or
deleted only on the user's word, an error found by a branch review, the section
Defect of a delivered repair and the `Invariant: INNN` lines of a delivery aside;
propose in chat every change the user did not ask for. Praise, discussion,
silence and elapsed time are not that word. Offer unrelated ideas without
stopping authorized work, then continue the task.

- An older error that the review of a branch proved: save it as a draft at once,
  without asking, by review-branch, and name it in the report.
- Draft: `just ledger new "title"` creates it. Write it and show it in chat in
  the form of an agreed card, described below: every criterion, a list of ideas
  included, has its Given, When and Then table. Behavior the user has not
  settled is the agent's proposal and is named in Open. Edit it as the user
  says, without agreement on its full text and without a blind reading. Future
  ideas may stay brief: fewer scenarios, not another form.
- Small work: when the user orders the work of a settled draft at once, it needs
  no blind reading, Backlog or Plan. Start its branch from the draft, record in
  its results/ what confirms each criterion, by ACn, bind the criteria by
  edit-invariants, and run
  `just ledger archive KEY-N`, which refuses a card with Open or with a
  criterion that lacks a scenario or evidence.
- Backlog and Plan: show the complete changed card in the user's language with
  the substantive difference in behavior and consequence, repeat the blind
  reading below and save after the user confirms. A question that cannot be
  closed now sends the card to Drafts/ first, `just ledger draft KEY-N`, from
  Plan/ after `just ledger defer KEY-N`, and is written there.
- Archive: a delivered card changes only in the links a move rewrites and, until
  its branch is merged, in its section Defect and its `Invariant: INNN` lines.
- Delete: `just ledger delete KEY-N`, only when the user asks; it refuses a card
  that an After line or a link still names.

Do not reinterpret an approved contract during saving or reopen unchanged
agreement for authorized mechanical link, identity or evidence updates.

## Draft the report

The reasoning instructions below govern drafting only. Their prohibition on
file edits and implementation does not restrict an authorized save under the
following sections.

Передай намерение через конкретный функционал и наблюдаемое поведение.
Читатель должен понять, как пользоваться будущим результатом и совпадает ли
его поведение с запросом, без чтения кода и пояснений автора. Общие свойства,
гарантии и средства контроля не заменяют описания доступных возможностей.

Сначала установи требуемое изменение, его область и сохраняемые ограничения.
До перечисления действий определи, чем пользователь должен управлять:
отдельными элементами, их совокупностями, отношениями и состояниями.
По запросу и действующим правилам восстанови необходимый цикл использования,
а не только основной успешный путь или прямо названные действия.

Мысленно проверь полноту управления: как узнать доступное и текущее,
прочитать нужное, добавить, изменить или убрать элемент и связанные сведения;
как выбрать текущий элемент, изменить порядок и связи, приостановить,
продолжить, переключить или завершить работу, если это входит в её смысл.
Это вопросы к требуемому результату, а не обязательный набор функций.
Для необходимого действия укажи доступную операцию, сохраняемый существующий
способ либо существенный пробел. Не считай отсутствие действия в примерах
его исключением из заявленной области. Если прежний способ запрещается,
его необходимые возможности должны оставаться доступны через новый.

Явно перечисли в карточке необходимые действия и автоматические реакции.
Объединяй операции только при одинаковом наблюдаемом поведении; общая формула
не должна скрывать различающиеся переходы, условия или последствия.
Для каждого действия раскрой:
кто или что запускает → какие сведения и условия нужны → что происходит
и меняется → какой результат получает пользователь → какие ограничения
и значимые отказы предусмотрены. Если пользователь управляет поведением,
покажи, что он выбирает или настраивает и как это влияет на результат.

Описывай поведение продукта, а не работу по его реализации. Доступные
операции, их входы и наблюдаемые результаты относятся к функционалу;
не исключай их как внутренние детали. Не придумывай дополнительные действия,
параметры, проверки или отказы ради полноты формы. Неизвестное, влияющее
на поведение, обозначь явно. Не дублируй описание действия отдельным каталогом
и повторным пересказом в критериях.

Переносимой остаётся схема рассуждения; конкретную карточку описывай
в понятиях запроса. Не обезличивай функционал ради абстрактности.

Для каждого результата мысленно сопоставь:
— требование выполнено;
— внешне похожее состояние, в котором нарушено именно это требование.
Выводи лишь такие различия, которые следуют из исходника. Не придумывай
сценарии отказа и новые гарантии ради выразительного контраста.

Каждый основной пункт рапорта содержит требуемое состояние или поведение
и проверяемый признак его достижения. Если исходник уже содержит приёмку,
сохрани её смысл и идентификаторы. Пример допустим только как заменяемая
иллюстрация существующего различия, без новых правил.

Различай эффект и способ: выполнение предложенного действия не доказывает
достижения эффекта. Средство становится условием приёмки только при прямом
основании. Не выбирай внутреннее устройство за исполнителя и не превращай
его работу в пользовательскую функцию.

Дай название, передающее смысл изменения. В Goal изложи, что пользователь
хочет получить и зачем. В Criteria запиши каждое обязательство о доступном
поведении критерием: правило одной фразой и таблица его сценариев; то, что
должно остаться прежним, тоже критерий. В Out of scope назови, чего карточка
не делает. В Constraints запиши только способ, который пользователь задал
явно: устройство кода карточка задаёт лишь там. Существенное неизвестное,
нерешённые вопросы и недоделанные части помести в Open. Не выдавай анализ
альтернатив и ход рассуждения.

Пройди каждый критерий по списку типовых пробелов:
- пустое, отсутствующее и повторное значение;
- значение ровно на пределе и на единицу за ним;
- отказ: что видит пользователь и что остаётся неизменным;
- повтор действия и обрыв посередине;
- что продукт уже делает на этом месте;
- критерии карточек из After, на которые опирается эта.

На другую карточку ссылайся её критерием (`KEY-N ACn`), а не кодом.
В черновике в чате отмечай, где слова пользователя, а где твоё предложение;
в сохранённой карточке этих отметок нет. Большую идею записывай несколькими
карточками, связанными After; последняя несёт сквозные сценарии.

Проверь, можно ли пройти необходимый цикл по описанным операциям:
получить нужные сведения, выполнить изменения и требуемые переходы,
увидеть результат и проверить выполнение запроса. Пропущенная необходимая
операция — пробел карточки, а не деталь, которую исполнитель должен изобрести.
Если описаны только свойства, гарантии или средства контроля, а функционал
приходится угадывать, карточка не готова.

Проверь, что контрасты не усилили исходный запрос, частные примеры не сузили
общее требование, а наблюдения прошлого не стали новыми обязательствами.
Если желаемую границу определить нельзя, назови именно этот пробел.
Отсутствующие сведения о текущем состоянии отдели от решения пользователя.

Выведи только законченный рапорт на языке пользователя. Не более 1000 слов во всём итоговом сообщении, включая заголовки и таблицы; счёт по пробельным символам. Реализацию не начинай, файлы не изменяй.

## Keep the same contract

Below its heading and an optional After line, the shown card has the sections
Goal, Criteria and Out of scope, each present and not empty, then Constraints,
Materials, Open and Defect when it needs them, in this order and no others. Each
criterion is a heading `### ACn. Rule in one sentence` over a scenario table
with the columns Given, When and Then, holding real values in product words,
not code; no number repeats within the card. A criterion that no program can
check, such as a rule of a skill or the result of a study, has the line
`Check: manual` under its heading; show it with the card, for only the user's
agreement to the card allows it. The other criteria get their lines
`Invariant: INNN` there at delivery (edit-invariants). The tables may move to
scenarios.md under `## ACn` headings while each rule stays in the card.
Materials lists every file under assets/ as `- assets/NAME — requirement`
(follow exactly) or `- assets/NAME — reference` (a guide). Defect and the
`Invariant: INNN` lines aside, the card holds no history, result or course of work; a decision lives in the decision registry
and the card names its number. Preserve criterion IDs.

Read paths.memory and key in .agentrig/project.yaml. A card is KEY-N.md, or the
directory KEY-N/ holding KEY-N.md and only assets/, results/ and scenarios.md,
with the first line `# KEY-N — title`; `just ledger new` gives the number, which
never changes. The rig checks no more in a draft, whose form the agent keeps
itself. A card of Backlog/ or Plan/ is ready: no Open, and a scenario for each of at least one criterion, under it or in its
scenarios.md. Write the approved body into the draft with only necessary
identity and navigation metadata. Ordinary editing needs no just write. Do not
copy secrets or transcripts.

## Record an error found after its merge

A card that repairs an error found in the base branch carries the section Defect,
its last one, also when it repairs the error on the way to another result. An
error is a program, check or instruction that does something other than it
should; a wish for something new is none. Write the section when you deliver the
card, before `just ledger archive KEY-N`. It records the delivery, like results/:
it changes no contract and needs no agreement or new blind reading. Say in it for
each error:

- what broke;
- which check should have caught it: the compiler, a lint rule, a test, a hook,
  the gate or the review;
- why that check let it through.

If no check could have caught the error, say so in place of the last two. An error
that arose and was repaired on one branch before its merge is not recorded, and a
card that repairs no error has no Defect. The rig checks the place of the section
and that it is not empty; whether a card repairs an error only you can tell.

The journal of errors is all cards with this section, in any of the four
directories; there is no other file. Every project under the rig keeps its own.
Take MEMORY and KEY from paths.memory and key in the .agentrig/project.yaml of that
project:

```
just read -- ls MEMORY
just read -- grep -rlE "^##[[:space:]]+Defect" MEMORY --include="KEY-*.md"
```

The first fails on a wrong path, where the search alone would look as it does on an
empty journal: it prints nothing and exits with 1. A project that delivered no card
may have no Archive/, and its journal is empty too.

## Propose a new rule only on evidence

A rule here is any new check that stops or reports work: a lint rule, a hook, a
gate check. Enabling one the rig already has makes no new rule. When the user orders
a new one, make it: an order needs no evidence.
Propose one of your own only when you can name at least one of these:

- entries of the journal, by card, that the rule would have caught;
- true errors that a trial found in the code of a real project, the rig included.
  A trial runs a prototype of the rule or a search for its pattern there; name each
  error by file, line and what goes wrong. Code that only breaks the proposed form
  is no error.

Without either, also after a trial that found nothing, do not propose the rule. For
a rule of a project read the journal of that project; for a rule of the rig read
the journal of the rig and those of the projects the user named, and say which one
you could not read. The last word on a proposal is the user's.

## Read blind before Backlog

Before `just ledger accept KEY-N`, start a new subagent and give it only the
card with its scenarios.md, the North Star and the glossary of the memory
directory, with this task, kept verbatim:

> Перескажи своими словами, что изменится в продукте после этой карточки и чего она не делает. Затем перечисли каждое место, где тебе пришлось догадываться: слово без толкования, поведение, которое карточка не называет, сценарий с двумя прочтениями, противоречие между частями. Для каждого места приведи цитату и оба прочтения. Ничего не исправляй и не предлагай. Отвечай на языке карточки.

Show the user its answer in full and wait. In both modes the card enters
Backlog only after the user confirms the entry on that text, and the user
decides what the answer changes in it; if the card's text changes after the
reading, repeat the reading. The rig does not check that the reading took place.
`accept` refuses an unready card and reports the ledger check.

Backlog order is not priority or authorization. Agreement remains a
conversational workflow, not a new registry or proof of machine-verified
understanding.

## Execute and verify the agreed result

All new product outcomes but small work pass through Backlog before Plan. Selection requires
agreed behavior and acceptance, resolved behavior-changing questions, and the
user's selection of execution and order. Use edit-plan and execute-plan-feature.
One instruction authorizes the selected set without repeated per-card permission,
except the acceptance that mode slave asks before each merge.

`just ledger select KEY-N...` moves the agreed cards unchanged to Plan, all or
none, so each contract and its criterion IDs stay one text; selection needs no
new reading and no new confirmation of the text. Use Git history to identify
the agreed version. Neither a saved file nor a move proves agreement; do not
adjust acceptance to fit the implementation.

Provide the executor or verifier with that version, implementation/artifacts and
means to exercise its scenarios. The review before a merge follows
review-branch; delegate or review further only under existing authorization.
Report each criterion as met, violated or not verified with evidence. Unverified is not success; implementation-authored passing tests alone
do not establish every criterion. Check new rejection conditions, transformations,
formats and side effects against scope. Do not invent requirements or claim
review of criteria outside the review's actual scope.

Keep work required by current acceptance in the task. Only the user defers
execution. Then record progress, blocker, branch and resumption condition in
the card's results/, run `just ledger defer KEY-N` and reconcile the After lines
it names; this record keeps the card's contract and needs no new agreement.
A blocker alone keeps the card in Plan; interruption alone is not deferral.
Preserve source context and delivery links; on completion edit-plan moves the
card to Archive.
