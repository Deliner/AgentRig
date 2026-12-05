# State

## Focus

RIG-230, приведение к лимиту 6: первый VAC разбора `project_config` — разрешение путей проекта принадлежит
`shared/fs_with_context`.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 8f0e89acca1f5b0c11e0abd6f166ad449f0a5bfa
Черновики Ledger/Backlog/RIG-218..227 не относятся к карточке и не индексируются.

## Progress

`relative` и `rooted` переехали в `fs_with_context/contained.rs`; у `Context` нет `path`, `rooted`, `manifest`.
Замысел `project_config`: плоский лист `shared/project_model` (схема настроек, настройки git, `Context`,
`Protection`, `Mode`, вызывающий агент вместо `shared/calling_agent`); загрузчик остаётся в `project_config`
с пользователями agent_hooks, cli_dispatch, gate, git, initialization, bundle; записи режима — отдельная папка.

## Verification

`just candidate lint --root .` без находок; `just run test` по project_config, command_runner, change_delivery,
project_memory, project_setup, agent_hooks, cli_dispatch, fs_with_context: 297 passed.

## Blockers

Нет.

## Next action

Перенести матчеры шаблонов к потребителям и отвязать `vcs` от `Settings`, затем собрать `shared/project_model`.
