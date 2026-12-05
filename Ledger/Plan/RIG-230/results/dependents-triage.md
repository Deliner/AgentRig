# RIG-230: 11 папок, не проходящих лимит 6

Замер `just candidate lint-edges` на c94a310. Папка проходит, если не зависит ни от одной папки проекта или имеет
не больше 6 пользователей. Выходы невыполненных пунктов — замысел, пока линт кандидата их не подтвердил.

`std::fs` запрещён политикой `disallowed` вне `shared/fs_with_context`; политика не меняется.

## Выполнено

- `shared/paths`, 13. `resolve` переехал в `fs_with_context`, `paths` оставил шаблоны путей и стал листом.
- `shared/strict_yaml`, 9. Читатель файла передаётся вызывающей стороной, `strict_yaml` стал листом.
- `shared/vcs`, 12. Выгрузка ревизии переехала в `change_delivery/gate`, удаление игнорируемого в
  `change_delivery/git`, обход папок в `targeting/file_discovery`; `vcs` отвечает только на вопросы к git и стал
  листом.
- `shared/diagnostics`, 12. Вход только объявляет подпапки: `rerun_command` — лист, `named_skills` и `guidance`
  по 6 пользователей. Запись о находке и её печать переехали в `structural_lint/actionable_findings`.
- `structural_lint/rule_identities`, 16. Уровень правила принадлежит `rule_identities`, проверка шаблонов
  `disallowed` ушла к потребителям, папка стала листом.
- `structural_lint/languages/rust/exemptions`, 7. Классификации Rust переехали вместе с чтением разобранного
  исходника (`Code`, текст и обход узлов, `Project`) в лист `structural_lint/source_reading`.
- `structural_lint/languages/neutral_metrics`, 9 → 4. Чтение исходника ушло в `source_reading`, запись измерения в
  `rule_identities`.
- `structural_lint/languages`, 7 → 4. Потребители чтения исходника берут его у `source_reading`.

## Осталось

- `project_config`, 13. Зависит от `settings_schema`, `atomic_files`, `calling_agent`. Замысел: модель
  конфигурации без зависимостей от проекта. Для этого модель не держит `Caller` и `vcs::Settings` (зависимость и
  от листа делает папку не листом, а перенос `Settings` в модель сделал бы не листом `vcs`), разрешение путей уходит
  в `fs_with_context`, шаблоны путей — к потребителям, загрузка и запись режима — в отдельные папки.
- `command_runner`, 7. Зависит от `jobs`, `tool_registry`, `project_config`, `console`, `fs_with_context`. Замысел:
  вход из объявлений над запуском каталога, песочницей, заданиями и реестром инструментов; запуск процессов остаётся
  внутри `command_runner`.
- `structural_lint`, 10. Фасад зависит от своих подпапок. Замысел: вход только объявляет подпапки; предел —
  `targeting/file_discovery`, у которой уже 6 пользователей.

Ни один замысел не требует изменения `.agentrig/lint.yaml`.
