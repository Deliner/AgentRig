# RIG-222 — приёмка

Проверено на ветке `feature/RIG-222-crate-entry`: `just test structural_lint::` прошёл (361 тест), гейт коммита
`4a4f8bc` прошёл (569 тестов затронутых групп, lint, rustfmt, memory).

Каждую строку проверяет тест `a_name_another_crate_root_opens_is_used_through_that_entry` в
`Project/structural_lint/tests/architecture/dependency_rules/entry_bypass.rs` двумя способами: по находкам
entry-bypass из `lint` и по графу, который выдаёт `lint-edges src/game --json`. Из графа берутся файлы, от которых
зависит каталог src/game.

## Критерии

- **AC1 — выполнен.** Восемь строк таблицы — первые восемь случаев `THROUGH_ENTRY`, по порядку. В каждом нет находок,
  а game зависит ровно от `src/course/mod.rs`. Строка с `pub use third::Point;` не даёт зависимости от файлов third:
  `linked` засчитывает файлы только первого крейта на пути. Цепочку дальше он проходит, чтобы ловить неразрешённые
  имена и циклы. Это показывает строка `pub use peer::Value;` в `crates.rs`: она по-прежнему отклоняется как цикл.
- **AC2 — выполнен.** Девятый случай `THROUGH_ENTRY`: course/terrain/mod.rs открывает Point из shape.rs, game
  зависит только от `src/course/mod.rs`.
- **AC3 — выполнен.** Случай `bypass` в том же тесте: при `pub mod terrain;` и `use course::terrain::Point;` находка
  `src/game/mod.rs:1 uses src/course/terrain.rs inside src/course past its entry src/course/mod.rs`, а game зависит
  ровно от `src/course/terrain.rs`.
- **AC4 — выполнен.** Разбор внутри крейта идёт как раньше: спрашивает файл (`Asker::File`), и сравнение
  `source != facade` прежнее. Вторую строку закрепляет `own_code_that_uses_its_directory_entry_or_one_above_is_a_finding`
  (`entry_use.rs`): `super::Job` из `jobs/cleanup.rs` засчитан `jobs/mod.rs`. Первую строку отдельным тестом
  не закрепляли. `module_declaration_does_not_invent_use_cycles` (`wiring.rs`) проверяет тот же путь разбора: файл
  разбирает собственное `pub use child::consume;` и получает зависимость от `src/child/mod.rs`.

## Ответы на слепое чтение

- Корень крейта считается входом, только если файл называется `mod.rs`, `lib.rs` или `main.rs`
  (`ENTRY_FILES` в `Project/structural_lint/languages/rust/exemptions/mod.rs`), как в глоссарии.
- Число находок в многокрейтовом проекте карточка не обещает. Цель описывает причину, а приёмка — тесты выше.
- Корень, который открывает имя внешней зависимости (`pub use serde::Serialize;`), получает зависимость сам, как и
  при открытии имени третьего крейта.
