# RIG-230: 11 папок, не проходящих лимит 6

Замер `just candidate lint-edges` на c94a310. Папка проходит, если не зависит ни от одной папки проекта или имеет
не больше 6 пользователей. Выходы ниже — замысел, пока линт кандидата их не подтвердил.

`std::fs` запрещён политикой `disallowed` вне `shared/fs_with_context`; политика не меняется.

- `shared/paths`, 13. Зависит от `fs_with_context` (разрешение ссылок). Выход: `resolve` переезжает в
  `fs_with_context`, `paths` оставляет шаблоны путей и становится листом.
- `shared/strict_yaml`, 9. Зависит от `fs_with_context` (чтение файла). Выход: читатель файла передаётся
  вызывающей стороной, `strict_yaml` становится листом.
- `shared/vcs`, 12. Зависит от `fs_with_context` (обход папок, экспорт, удаление). Выход: команды git без
  зависимостей и файловые операции расходятся по подпапкам, вход только объявляет их.
- `shared/diagnostics`, 12. Зависит от `calling_agent`, `console`, `fs_with_context`, `strict_yaml`. Выход:
  вход только объявляет подпапки по ответственностям, каждая — лист или не больше 6 пользователей.
- `structural_lint/rule_identities`, 16. Зависит от `diagnostics` (`Level`) и `paths` (`globs`). Выход: уровень
  правила принадлежит `rule_identities`, проверка шаблонов уходит к потребителю, папка становится листом.
- `structural_lint/languages/neutral_metrics`, 9. Зависит от `source_parsers`, `rule_identities`. Выход не выбран.
- `structural_lint/languages/rust/exemptions`, 7. Зависит от `neutral_metrics`. Выход не выбран.
- `structural_lint/languages`, 7. Зависит от `source_parsers`, `neutral_metrics`, `rust`, `rule_identities`.
  Выход не выбран.
- `structural_lint`, 10. Фасад зависит от восьми своих подпапок. Выход не выбран.
- `command_runner`, 7. Зависит от `jobs`, `tool_registry`, `project_config`, `console`, `fs_with_context`.
  Выход не выбран.
- `project_config`, 13. Зависит от `settings_schema`, `atomic_files`, `calling_agent`. Выход не выбран.
