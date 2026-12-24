# Приёмка RIG-235

Проверено на коммите 0b79571 и на следующем за ним коммите навыков и глоссария. На 0b79571 гейт прошёл целиком: 861 тест
и 2 теста `grammar_names`, `lint`, `ledger`, `rustfmt`, `typos` и проверки Python. Проверку `tools` гейт откладывает до
слияния. Все критерии выполнены.

| Критерий | Итог | Свидетельство |
| --- | --- | --- |
| AC1, строка 1 | выполнен | Маршрут `hooks.routes[0]` не менялся; в этой сессии он остановил правку, пока навык не был прочитан |
| AC1, строка 2 | выполнен | Раздел «The structure lint holds» в `refactor-large-directory`; навык называет `just lint-explain PATH` |
| AC2 | выполнен | `dump_name_reports_only_generic_dumping_ground_directories`: `shared`, `utils` и `helpers` |
| AC3, строки 1, 5, 6 | выполнен | `a_table_of_contents_and_files_that_are_not_entries_are_accepted`; `tests` исключены в настройке правила |
| AC3, строки 2, 3 | выполнен | `every_item_of_code_in_a_rust_entry_is_reported_at_its_line` |
| AC3, строка 4 | выполнен | `compiler_macro_functions_are_accepted_only_in_lib_rs` |
| AC4, строка 1 | выполнен | `a_crate_that_builds_a_program_without_lib_rs_is_reported_at_its_manifest` |
| AC4, строка 2 | выполнен | `every_module_a_program_root_declares_is_reported_at_its_line` |
| AC4, строка 3 | выполнен | Так устроен сам риг: `lib.rs` объявляет `cli_dispatch`, `lint` находок не даёт |
| AC7 | выполнен | `rust_flags_tests_directories_that_a_build_other_than_the_test_build_compiles` |
| AC10, строки 1, 2 | выполнен | Навыки правил: `move-out-of-entry`, `move-into-lib-rs`, `gate-the-tests`, `refactor-large-directory` |
| AC10, строка 3 | выполнен | Навыки просмотрены поиском по `main.rs`, `crate root`, `shared` и `helpers`; три исправлены |
| AC11 | выполнен | Пределы в `lint.yaml` прежние; тесты прежних правил остались и проходят |
| AC12, строка 1 | выполнен | `just candidate lint` без находок; переехали пять прежних исключений, их одобрил пользователь |
| AC12, строка 2 | выполнен | `Project/shared` нет; в `Project` 15 элементов, файл контракта `lint` не считает |
| AC12, строка 3 | выполнен | Имена тестов до ветки и после сверены: ни одно не пропало, добавилось семь |
| AC12, строка 4 | выполнен | Карта в `checks.yaml`: `Project/change_delivery/**` запускает `change_delivery::gate::` |
| AC13, строка 1 | выполнен | D289 вместо D042; D290–D293 вместо прежних D106, D112, D231 и D248 |
| AC13, строка 2 | выполнен | Поиск `Project/shared` в этих файлах ничего не нашёл |
| AC13, строка 3 | выполнен | «корень программы» добавлен, «вход» исправлен; пользователь одобрил оба текста в чате |

## Пределы

- Прежние правила `file-cycle`, `entry-use` и `entry-bypass` по-прежнему ставят `main.rs` рядом со входами, и отказ
  `entry-bypass` называет его среди них: карточка оставляет действующие правила прежними (AC11).
- `Project/command_runner/sandbox/linux.rs` после переноса на Linux не собирался: на этой машине такой сборки нет.
- `cargo check --workspace --all-targets` не проходил и до ветки: `grammar_names/macros/tests/mod.rs` Cargo принимает за
  интеграционный тест. Гейт эту команду не запускает.
