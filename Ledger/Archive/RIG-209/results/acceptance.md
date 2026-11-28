# RIG-209 — приёмка

Проверено на ветке `feature/RIG-209-one-card-per-task` при коммите `55fb324` под установленным рантаймом `15ec766`;
проверка памяти у них одна: после `15ec766` менялись только `init` и его тесты. Гейт `55fb324` прошёл: `PASS [memory]`,
652 теста.

## Критерии

- **AC1 — выполнен.** `init --key RIG` пишет `key: RIG` в `.agentrig/project.yaml`
  (`init_writes_the_queue_key_it_is_given_and_refuses_none_or_another_before_writing`); ключ принимается только из 2–10
  заглавных латинских букв (`project_key_takes_two_to_ten_uppercase_latin_letters`). Без ключа и с `--key rig-1`
  `init` отказывает с кодом 2, существующий каталог не меняет, а отсутствующий не создаёт
  (`init_creates_a_missing_root_only_when_it_accepts_the_key`). При приёмке нашлось нарушение: `init --root НОВЫЙ` без
  ключа создавал пустой `НОВЫЙ` до отказа. Исправлено в `55fb324`; вручную проверено через `just candidate init` в
  отсутствующий каталог, в том числе через ссылку `/tmp`. Ключ рига — `RIG` (`.agentrig/project.yaml`).
- **AC2 — выполнен.** Каталог карточки с `RIG-207.md`, `assets/`, `results/` и `scenarios.md` проверка памяти принимает
  (`a_card_directory_holds_its_card_and_materials`); первая строка `# KEY-N — название` и разделы Context, Proposal и
  Expected benefit проверяются (`card_text_is_checked`). `file-size` пропускает `Ledger/**/assets/**` и
  `Ledger/**/results/**` в конфигурации рига и в той, что пишет `init`
  (`shipped_file_size_skips_the_memory_indexes_and_card_materials_but_not_the_records`). Так устроены `Plan/RIG-140/` и
  эта карточка.
- **AC3 — выполнен.** Карточке в двух каталогах проверка отказывает и называет оба пути
  (`misplaced_cards_are_refused_by_name`). При переводе каждая карточка переехала тем же файлом: Git видит
  переименование с одной изменённой строкой, заголовком (`git show -M --stat 8f9eb8f`). Эта карточка ушла в
  `Archive/RIG-209/` тем же каталогом. Индексов карточек в риге нет.
- **AC4 — выполнен.** Правило номера записано в `edit-backlog`: N на единицу больше наибольшего в `Backlog/`, `Plan/`
  и `Archive/`; механической проверки номера нет, и критерий её не требует. Строки 1–4 таблицы — случаи `MISPLACED` в
  `Project/project_memory/tests/cards.rs` с точными отказами проверки памяти, которую гейт коммита запускает как
  `memory`:
  - `RIG-207 lies in both notes/Backlog/RIG-207.md and notes/Plan/RIG-207.md`;
  - `notes/Plan/207.md: a card is named RIG-207.md or RIG-207/`;
  - `notes/Plan/RIG-207: a card directory holds its card RIG-207.md`;
  - `notes/Plan/RIG-207/notes.txt: a card directory holds only RIG-207.md, assets/, results/ and scenarios.md`.

  Строка 5 проверена в AC1.
- **AC5 — выполнен.** `plan_delivery_contract` (оракул I009) принимает порядок по номерам и строки `After:` и
  отказывает, когда `After` называет не карточку (`After names RIG-1, which is no card`), не имя карточки
  (`After names P001, which is not a card name`) или образует круг (`After forms a cycle that leaves RIG-1, RIG-2
  waiting`). `Plan/` рига держал RIG-140, RIG-209 и RIG-210 по возрастанию без строк `After`.
- **AC6 — выполнен.** На ветке `feature/RIG-7-slow-checks` старт сессии называет `Ledger/Plan/RIG-7.md`, на
  `feature/slow-checks` — `Ledger/Plan` (`the_session_start_names_the_card_of_the_branch_or_else_the_plan`); `resume`
  называет ту же карточку (`resume_names_the_card_whose_number_the_branch_carries`). Вживую старт этой сессии на
  `feature/RIG-209-one-card-per-task` назвал `Ledger/Plan/RIG-209`.
- **AC7 — выполнен.** Согласие держится, пока в `Plan/` лежит названная им карточка; после её ухода `propose-pin`
  только готовит предложение, а при пустом `Plan/` `consent` отказывает (`Plan/ holds none`)
  (`without_consent_after_its_cards_leave_the_plan_or_once_revoked_propose_pin_prepares_a_proposal`,
  `under_consent_propose_pin_installs_and_pins_a_gated_head_and_lists_it`). Вживую запись согласия рига называет P203,
  P205 и P206, которых в `Plan/` нет, и `just propose-pin HEAD` подготовил предложение `55fb324`, не закрепив его.
- **AC8 — выполнен.** `8f9eb8f` удаляет `Ledger/Backlog.md`, `Ledger/Plan.md` с журналом выбора, `Ledger/Requests.md`
  и `Ledger/Norms.md`, а также карточки Plan прежнего вида `Plan/201.md`, `205.md` и `206.md`; записи Delivery P201 и
  P205 перенесены в `results/delivery.md` карточек RIG-140 и RIG-209. Открытые карточки переехали с одним изменённым
  заголовком: `Backlog/NNN.md` для 107, 112, 126, 139, 141, 207 и 211–215 стали `Backlog/RIG-NNN.md`, выбранные 140,
  209 и 210 — `Plan/RIG-140/RIG-140.md`, `Plan/RIG-209/RIG-209.md` и `Plan/RIG-210.md`. `Archive/Plan.md`,
  `Archive/Backlog.md`, их карточки и `Ledger/Assets/` не тронуты, и проверка памяти принимает их (гейты `8f9eb8f` и
  `55fb324`, `the_registries_before_cards_stay_in_the_archive`). Эта карточка — первая сданная в `Ledger/Archive/`
  рядом с прежним архивом.
- **AC9 — выполнен.** `init` создаёт `Ledger/Backlog`, `Ledger/Plan` и `Ledger/Archive` без `Backlog.md` и `Plan.md`
  (`init_creates_backlog_plan_and_archive_without_card_indexes`; вручную — `just candidate init --key RIG` в
  отсутствующий каталог). `edit-backlog`, `edit-plan` и `execute-plan-feature` описывают одну карточку, её имя, номер
  и переезд, и `init` ставит их проекту в `.agentrig/skills` со ссылками `.agents/skills` и `.claude/skills`. AC2–AC7
  проверены на проектах со своими каталогом памяти и ключом, в том числе на созданном `init`
  (`initialized_memory_accepts_a_card`).

## Границы

Разделы карточки прежние. Реестры решений и инвариантов и `State.md` не меняют вида: в `Decisions.md` убраны только
ссылки на удалённые файлы и добавлены D242–D244, а I008 и I009 пересмотрены по D242. Команды смены ключа нет, кода
перевода прежнего проекта нет (D185).
