# State

## Focus

RIG-230, приведение к лимиту 6: третий VAC разбора `project_config` — лист `shared/project_model`.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 30e1c6ccae6b95c457699dff5d61af8152038799
Черновики Ledger/Backlog/RIG-218..227 не относятся к карточке и не индексируются.

## Progress

Чистые файлы схемы настроек и `shared/calling_agent` переехали в `shared/project_model`; потребители берут типы
оттуда, `project_config` их не реэкспортирует. Вызывающий агент объединён с моделью: `Context` держит `Caller`,
а его каталоги скиллов выводятся из настроек проекта. По измерению у модели 0 исходящих зависимостей.

## Verification

`just candidate lint --root .` без находок; `just check --only memory` PASS; `just run test` по project_config,
command_runner, agent_hooks, change_delivery, project_setup: 236 passed.

## Blockers

Нет.

## Next action

Перенести `Context`, `Protection` и `Mode` в модель (типы и данные; построение остаётся в загрузчике), записи
режима и области путей вынести в свои папки.
