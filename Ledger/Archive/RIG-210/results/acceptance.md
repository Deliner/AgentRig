# RIG-210 — приёмка

Проверено на ветке `feature/RIG-210-card-sections` при `5d735fd` под установленным рантаймом `5d735fd`, который
`just propose-pin HEAD` поставил и закрепил по согласию пользователя. Код `Project/` после `5d735fd` не менялся. На
рабочем дереве коммита приёмки `just test project_memory::tests::cards` прошёл (11 тестов), а
`just check --only memory` вывел `PASS [memory]`.

## Критерии

- **AC1 — выполнен.** Проверка памяти (`Project/project_memory/card_text.rs`) требует непустые разделы `Goal`,
  `Criteria` и `Out of scope`, затем `Constraints`, `Materials` и `Open`, каждый не более раза, в этом порядке и без
  других. `card_text_is_checked` отказывает карточке без `Out of scope`, с разделом `Result`, с повторным `Goal` и с
  пустым `Out of scope` и называет файл и раздел. Каждый файл `assets/` стоит в `Materials` записью
  `- assets/ИМЯ — requirement` или `— reference` (`each_asset_of_a_card_is_named_in_its_materials`). Что в карточке
  нет истории, итога и хода работы, а решение названо номером, — правило `edit-backlog` (строки 142–144): смысл
  текста риг не проверяет.
- **AC2 — выполнен.** Критерий — заголовок `### ACn. правило`: `### AC1` без точки и правила отвергается как не
  критерий, повтор номера — сообщением `AC2 heads two criteria` (`card_text_is_checked`). Сценарий — строка из трёх
  заполненных ячеек в таблице с шапкой `Given`, `When`, `Then` под критерием или под `## ACn` в `scenarios.md`
  (`the_scenarios_of_a_criterion_may_lie_in_its_scenarios_file`). Настоящие значения и слова продукта — правило
  `edit-backlog` (строки 137–140).
- **AC3 — выполнен.** Строки таблицы сценариев AC1–AC3 по порядку проверяют тесты
  `Project/project_memory/tests/cards.rs`:
  1. `card_text_is_checked`: `notes/Backlog/RIG-1.md: a card needs the section Out of scope`;
  2. `card_text_is_checked`: `Result is no card section; a card has the sections Goal, Criteria, Out of scope, then
     Constraints, Materials, Open`;
  3. `card_text_is_checked`: `AC2 heads two criteria`;
  4. `each_asset_of_a_card_is_named_in_its_materials`: `Materials names no assets/mockup.png`;
  5. `a_card_with_open_questions_does_not_enter_the_plan` и `readiness_is_checked_when_a_card_enters_the_plan`:
     `a card enters Plan/ only without the section Open`;
  6. `a_criterion_without_a_scenario_keeps_its_card_out_of_the_plan`: `notes/Plan/RIG-2.md: AC2 has no scenario`;
  7. `the_scenarios_of_a_criterion_may_lie_in_its_scenarios_file`: проходит;
  8. `a_criterion_without_a_scenario_keeps_its_card_out_of_the_plan`: карточка с AC2 без сценария в `Backlog/`
     проходит.

  Входит в `Plan/` карточка, номера которой нет в `Plan/` родительской ревизии (`history.rs`, D245): карточку, уже
  лежавшую в `Plan/`, проверка готовности при правке не останавливает.
- **AC4 — выполнен.** `edit-backlog` (строки 105–116) велит пройти каждый критерий по списку типовых пробелов из тех
  же шести пунктов, что в AC4, ссылаться на другую карточку её критерием (`KEY-N ACn`), а не кодом, отмечать в
  черновике слова пользователя и свои предложения без отметок в сохранённой карточке и записывать большую идею
  несколькими карточками, связанными `After`, где последняя несёт сквозные сценарии.
- **AC5 — выполнен.** `edit-plan` (строки 27–37): перед входом в `Plan/` новый субагент получает только карточку с
  `scenarios.md`, North Star и словарь, задание стоит слово в слово, как в AC5. Ответ показывается пользователю
  целиком, карточка входит после его подтверждения, после правки текста чтение повторяется, и риг не проверяет,
  было ли чтение.
- **AC6 — выполнен.** Переведены все двенадцать карточек `Backlog/`: RIG-107, RIG-112, RIG-126, RIG-139, RIG-140,
  RIG-141, RIG-207, RIG-211, RIG-212, RIG-213, RIG-214 и RIG-215. `git diff --word-diff` показывает только новые
  заголовки, перенос строк между разделами и снятые метки «Границы.», «Неизвестное.» и «Открытые вопросы.»; слова
  прежние, сценариев агент не дописывал. `Out of scope` у RIG-112, RIG-126 и RIG-215 — границы, которые утвердил
  пользователь (`5d735fd`, см. `delivery.md`). Прежний архив не переведён. Решения перевода, которых AC6 не называет:
  - `Goal` — `Context`, затем `Expected benefit`; вводная строка `Proposal` стоит в `Criteria` до первого `###`.
  - Пункт `- **ACn. Название.** текст` стал заголовком `### ACn. Название` с текстом под ним; у пункта без названия
    заголовок — его первая фраза. Строки таблицы критериев RIG-107 стали заголовками `### ACn. Сценарий — признак`.
  - Пункты без номеров получили номера по порядку: у RIG-126 один AC1, у RIG-215 идеи 1–41 стали AC1–AC41, метки
    групп А–Д остались.
  - Общая таблица сценариев осталась под критерием, за которым стояла: RIG-211 AC7, RIG-212 AC2, RIG-214 AC4.
  - Абзац над разделами RIG-107 «Код рига ищет конструкции…» открывает `Goal`. Пометки о готовности ушли в `Open`:
    «Требует дополнительного согласования…» у RIG-107, «Ждёт доступа к машине…» из `Proposal` RIG-112, «Список идей
    для обсуждения; в работу брать нельзя.» у RIG-215, вводная строка «Карточка не доработана…» у RIG-207 и RIG-213.
  - Пункт RIG-107 «Неизвестно, как сверять имя…» стоял в «Границах» и остался в `Out of scope`; слово «Context» в
    абзаце о фреймворке RIG-215 осталось, теперь это `Goal`.
- **AC7 — выполнен.** Проверка `memory` идёт в гейте коммита рига и в конфигурации, которую пишет `init`
  (`Project/project_setup/bundle/template.rs`); `initialized_memory_checks_its_cards` создаёт проект `init --key RIG`,
  принимает в нём карточку нового вида и отказывает ей без `Out of scope`. Гейты `a12e663`, `aba697e` и `5d735fd`
  прошли. `edit-backlog` описывает AC1–AC4 (строки 96–116 и 134–146), `edit-plan` — AC3, AC5 и вид карточки
  (строки 27–37 и 59–68); `init` ставит оба навыка проекту.

## Границы

Смысл текста риг не проверяет. Строки `After:` и `Mode:`, остановку карточки вопросом и связь сценариев с тестами
карточка не меняла. Прежний архив остался в прежних разделах; эта карточка ушла в `Archive/` без изменений, тоже в
них.
