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

- `project_config`, 13 → 0. Вход только объявляет три части. Типы и данные (настройки, `Context`, режим, список
  защищённых путей, имена файлов конфигурации) переехали в лист `shared/project_model`, у него 18 пользователей;
  `Protection` не читает диск, разрешение путей ей передаёт загрузчик. Загрузка и проверка настроек —
  `settings_load`, 6 пользователей, ровно предел; запись режима — `runtime_records`, 3; области маршрутов —
  `shell_areas`, 2. Пользователи не исчезли: большинству нужны только типы, и они берут их из листа.
- `shared/calling_agent` влит в `project_model`: `Context` держит `Caller`, чьи навыки задаются настройками
  проекта, а зависимость модели даже от листа лишала бы её исключения. Заодно `shared` стала содержать 15 элементов
  вместо 16, а `inspection/doctor.rs` — 10 используемых папок вместо 11, то есть обе вернулись в пределы.

- `command_runner`, 7 → 0. Вход только объявляет части: запуск команд каталога — `catalog_commands`, 5
  пользователей; `jobs`, 5; `sandbox`, 4; `tool_registry`, 2. Запуск процессов остался внутри `command_runner`.
  Именованный конструктор `Sandboxing` заменил три копии одного литерала; из-за этого `inspection/doctor` и
  `project_setup/rust` перестали называть `Capture`, и у `jobs` стало 5 пользователей вместо 7. Исключения
  `allow-justification` (D107) и `variant-equality` песочницы (D156) переехали вместе с кодом.

## Осталось

- `structural_lint`, 10. Фасад зависит от своих подпапок. Замысел: вход только объявляет подпапки; предел —
  `targeting/file_discovery`, у которой уже 6 пользователей.

Ни один замысел не требует изменения `.agentrig/lint.yaml`.
