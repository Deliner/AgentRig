# State

## Focus

RIG-230, приведение к лимиту 6: четвёртый VAC разбора `project_config` — открытый вход с тремя частями.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: d925d2632767f5c073be9cb5a8e835e3bbc5769b
Черновики Ledger/Backlog/RIG-218..227 не относятся к карточке и не индексируются.

## Progress

Готов к коммиту. `project_config` только объявляет `settings_load`, `runtime_records` и `shell_areas`; `Context`,
`Protection`, `Mode`, `Kind` и имена файлов настроек переехали в лист `shared/project_model`, карта проверок
запускает для него те же группы, что для `project_config`. Из `dispatch.rs` команды над загруженным проектом
вынесены в `loaded_commands.rs`: перенос поднял число его папок с 10 до 11. Выполнено 9 из 11 папок. Остались
`command_runner` (7) и `structural_lint` (10).

## Verification

На этом содержимом: линт кандидата без ошибок; пользователи `settings_load` 6, `runtime_records` 3, `shell_areas`
2, `project_model` 18 при нуле зависимостей; 289 тестов по project_config, command_runner, agent_hooks,
change_delivery, project_setup, project_memory, cli_dispatch прошли; память и конфигурация PASS.

## Blockers

Нет.

## Next action

Закоммитить VAC; затем `command_runner`.
