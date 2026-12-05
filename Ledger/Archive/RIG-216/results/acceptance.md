# RIG-216 — приёмка

Проверено на ветке `feature/RIG-216-skill-read`. Установлен и закреплён рантайм `f3e058e`; его гейт ветки прошёл все
проверки и 681 тест. Гейт коммита с пином и настройками репозитория также прошёл 681 тест. Код `Project/` после
`f3e058e` менялся только в `rig_differences.yaml`.

Файлы тестов: `hooks` — `Project/agent_hooks/tests/skill_requirements.rs`, `reminders` —
`Project/agent_hooks/tests/reminders.rs`, `routes` — `Project/command_runner/tests/routes.rs`, `commands` —
`Project/command_runner/tests/commands.rs`, `delivery` — `Project/project_setup/tests/delivery.rs`.

## Критерии

- **AC1 — выполнен.** `hooks`: `a_stop_says_what_it_stopped_why_which_skills_and_what_to_do` называет до правки путь,
  скиллы и `just skill`; `a_hint_a_protected_refusal_and_the_session_start_explain_themselves` — то же для Plan. Файл
  без маршрута не получает ничего (`contradictory_route_order_is_rejected_until_repaired`, последняя проверка).
- **AC2 — выполнен.** `hooks`: `a_command_that_declares_writes_names_their_skills_before_it_runs` — названы только
  скиллы объявленных путей, блокирующий останавливает до `just skill`, неблокирующий подсказывает.
  `routes`: `a_run_writes_under_a_shell_route_only_what_its_command_declares` — объявленная запись проходит. Строку с
  объявлением только `.cache/` отдельный тест не проверяет: путь без маршрута проверен на операнде `mkdir`
  (`path_program_writes_name_only_the_routes_their_paths_reach`), объявления идут тем же путём.
- **AC3 — выполнен на macOS.** `routes`: отказ в записи и сообщение с путями и скиллами; отмеченная команда пишет;
  отсутствующий файл останавливает запуск, объявившую его команду — нет; отсутствующий каталог создаётся пустым и
  остаётся; `read` ничего не создаёт; запись под маршрутом только на правку проходит; git, названный вызывающим,
  пишет, git внутри команды каталога — нет (`only_git_that_the_caller_names_writes_routed_files`); переименованием и
  ссылкой запрет не обходится. `test` и `candidate` этого репозитория отмечены в `commands.yaml`; `init` отметку не
  ставит (`Project/project_setup/bundle/template.rs`). `candidate` без объявлений не называет скиллы
  (`a_catalog_command_that_declares_no_write_names_no_skill`). В самом репозитории
  `just write -- sh -c 'echo probe >> Ledger/Decisions.md'` получил `Operation not permitted` и сообщение рига.
- **AC4 — выполнен.** `hooks`: `a_blocking_route_stops_until_its_skill_is_read_in_this_context` (чтение файла не
  засчитывается, сжатие требует нового чтения), `a_reading_counts_only_for_the_session_and_agent_that_ran_it`,
  `each_agent_is_sent_to_the_skill_through_its_own_directory`, `a_route_without_block_hints_until_its_skill_is_read`;
  защищённый файл остаётся закрыт после чтения (сообщение отказа в тесте AC1 выше и
  `Project/agent_hooks/tests/protected.rs`). Маршруты памяти этого репозитория стали блокирующими с согласия
  пользователя (`! just approve`): `just write -- touch Ledger/Invariants.md` остановлен до `just skill
  edit-invariants` и прошёл после него.
- **AC5 — выполнен.** `a_route_without_block_hints_until_its_skill_is_read`: после чтения правка идёт без подсказки.
- **AC6 — выполнен.** `reminders`: `a_checkpoint_waits_for_a_reassessment_run_after_it`,
  `a_full_refresh_needs_the_skill_read_before_the_reassessment`,
  `a_subagent_stop_is_lifted_only_by_the_subagent`.
- **AC7 — выполнен.** `a_catalog_command_that_declares_no_write_names_no_skill`; `vac_check_entry_stops_until_state_is_read`
  не получает списка записи.
- **AC8 — выполнен.** `hooks`: остановка, подсказка, защищённый файл и начало сессии;
  `invalid_configuration_leaves_only_its_repair_and_check_available` — конфигурация; провал проверки в самом
  репозитории (`just check --only nosuchcheck`) объяснил навык `repair` и назвал `just skill repair`; полное
  обновление называет `just skill complexity-discipline` и абсолютность (`reminders`).
- **AC9 — выполнен.** `delivery`: `just skill` печатает весь SKILL.md, отмечает его и отказывает незнакомому имени со
  списком; чтение другой сессии не считается (`hooks`). Повторный запуск в самом репозитории вывел текст снова.
- **AC10 — выполнен.** `commands`: `read_commands_cannot_write`,
  `any_program_changes_sources_but_nothing_closed_to_the_agent` (включая `.git`),
  `write_runs_git_and_its_hooks_outside_the_sandbox`.

## Решения доставки и границы

- Аргументы bwrap для Linux не запускались: машины с Linux нет (B112).
- Отметку `own_sandboxes` получила и команда `propose-pin`, которой карточка не называет: её гейт запускает тесты со
  своими песочницами, а sandbox-exec внутри песочницы не стартует.
- Проверки, оракулы и установщик, которые запускает сам риг, под запрет записи не попадают (D254).
- В `CLAUDE.md` и `AGENTS.md` с согласия пользователя заменены две фразы, ставшие неверными.
