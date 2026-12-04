---
name: edit-backlog
description: >
  Draft and agree feature cards in chat, then save the approved version in
  Backlog. Use when capturing an idea, clarifying requirements, revising an
  existing card or preparing features for autonomous Plan execution.
---

# Preserve intent from proposal to acceptance

A recorded outcome must retain the user's meaning across drafting, agreement,
storage and execution. More detail is useful only when it removes ambiguity
without adding behavior. Apply proactively to concrete out-of-scope ideas and
when asked to prepare or revise a feature.

Read the cards in Backlog and Plan to avoid duplicates and preserve context. Distinguish current evidence, historical observations and
hypotheses. Do not investigate merely to fill a card or revive a rejected idea
without new evidence or instruction.

## Agree before saving

Show the complete current card in the user's language. After revision, explain
the substantive difference in behavior and consequence. Keep drafts in chat
until the user explicitly approves saving the shown version. Praise, discussion,
silence and elapsed time are not approval; a save instruction for the shown
version is sufficient without a special phrase or second confirmation. This
agreement belongs to mode slave: in mode master ask nothing, save the version
you settled by the repository standards and show it in the report.

Do not save an unapproved draft in State or another file. Do not reinterpret an
approved contract during saving or reopen unchanged agreement for authorized
mechanical link, identity or evidence updates. Future ideas may stay brief;
elaborate those selected for discussion or upcoming execution. Offer unrelated
ideas without stopping authorized work to seek agreement, then continue the task.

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

## Save the same contract

Below its heading and an optional After line, the shown card has the sections
Goal, Criteria and Out of scope, each present and not empty, then Constraints,
Materials and Open when it needs them, in this order and no others. Each
criterion is a heading `### ACn. Rule in one sentence` over a scenario table
with the columns Given, When and Then, holding real values in product words,
not code; no number repeats within the card. The tables may move to
scenarios.md under `## ACn` headings while each rule stays in the card.
Materials lists every file under assets/ as `- assets/NAME — requirement`
(follow exactly) or `- assets/NAME — reference` (a guide). The card holds no
history, result or course of work; a decision lives in the decision registry
and the card names its number. Preserve criterion IDs. A Backlog card may stay
unfinished, with Open or a criterion without a scenario; edit-plan describes
when it may enter Plan.

Read paths.memory and key in .agentrig/project.yaml. Save the card in Backlog/
as KEY-N.md, or as the directory KEY-N/ holding KEY-N.md and only assets/,
results/ and scenarios.md, with the first line `# KEY-N — title`. N is one above
the highest number in Backlog/, Plan/ and Archive/; never renumber other cards.
Save the approved body with only necessary identity/navigation metadata. Use
the existing memory check and report failed saves.
Ordinary editing needs no just write. Do not copy secrets or transcripts.

Backlog order is not priority or authorization. Existing saved ideas are not
automatically agreed for delivery. Agreement remains a conversational workflow,
not a new registry or proof of machine-verified understanding.

## Execute and verify the agreed result

All new product outcomes pass through Backlog before Plan. Selection requires
agreed behavior and acceptance, resolved behavior-changing questions, and the
user's selection of execution and order. Use edit-plan and execute-plan-feature.
One instruction authorizes the selected set without repeated per-card permission.

Selection moves the agreed card unchanged to Plan, so its contract and
criterion IDs stay one text. Use Git history to identify the agreed version.
Neither a saved file nor a move proves agreement; do not adjust acceptance to
fit the implementation.

Provide the executor or verifier with that version, implementation/artifacts and
means to exercise its scenarios. Delegate or review only under existing
authorization. Report each criterion as met, violated or not verified with
evidence. Unverified is not success; implementation-authored passing tests alone
do not establish every criterion. Check new rejection conditions, transformations,
formats and side effects against scope. Do not invent requirements or claim
review of criteria outside the review's actual scope.

Keep work required by current acceptance in the task. Only the user defers
execution. Then record progress, blocker, branch and resumption condition in
the card's results/, move it back to Backlog and reconcile the After lines that
name it; this record keeps the card's contract and needs no new agreement.
A blocker alone keeps the card in Plan; interruption alone is not deferral.
Preserve source context and delivery links; on completion edit-plan moves the
card to Archive, and links into it follow the move.
