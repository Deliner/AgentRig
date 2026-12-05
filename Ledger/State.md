# State

## Focus

RIG-230, приведение к лимиту 6: второй VAC разбора `project_config` — настройки git принадлежат схеме проекта.

## Workspace

Branch: feature/RIG-230-folder-description
Revision: 8b530fcd1a6772231745b6319f128bcdb3a885a3
Черновики Ledger/Backlog/RIG-218..227 не относятся к карточке и не индексируются.

## Progress

`vcs::Settings` стал `project_config::Git` с проверкой в валидации проекта; `Repository::fork` берёт пару ревизий,
`vcs` отдаёт проверку имени ветки. Методы `source_matcher` и `keep_matcher` убраны, шаблоны строят потребители.
Замысел `project_config`: плоский лист `shared/project_model` (схема настроек, `Context`, `Protection`, `Mode`,
вызывающий агент вместо `shared/calling_agent`); загрузчик остаётся в `project_config` с пользователями
agent_hooks, cli_dispatch, gate, git, initialization, bundle; записи режима — отдельная папка.

## Verification

`just candidate lint --root .` без находок; `just run test` по project_config, change_delivery, project_memory,
project_setup, shared::vcs: 194 passed; `just check --only memory` PASS.

## Blockers

Нет.

## Next action

Собрать `shared/project_model`: перенести чистую часть схемы, `Context`, `Protection`, `Mode` и вызывающего агента.
