# Приёмка RIG-233

Проверено на коммите 1998fa1: гейт ветки прошёл (`candidate-lint`, `lint`, `rustfmt`, 644 выбранных теста из 740;
до коммита отдельно прошли 739 тестов). Тест программы добавлен после и прошёл по имени; полный набор для него прогонит
`just feature-merge`. Тесты лежат в `Project/structural_lint/tests/clippy.rs` и
`Project/structural_lint/clippy/tests/mod.rs`.

| Критерий | Итог | Свидетельство |
|---|---|---|
| AC1, строки 1 и 4 | выполнено | `a_pub_crate_item_inside_a_hidden_module_is_reported_with_the_skill_that_replaces_it`: отказ с файлом и строкой, код 1; после замены на `pub` код 0 |
| AC1, строки 5–7 | выполнено | `pub_crate_stays_where_a_module_is_visible_and_is_reported_in_a_program_by_the_same_rule`: в библиотеке при видимом `pub mod` замечания нет, в программе отказ на приватном `mod`, на `pub mod` нет |
| AC1, строки 2 и 3 | выполнено без отдельного теста | `use` и `mod references` в `structural_lint`: исследование до карточки нашло их Clippy, после замены `candidate-lint` на коде рига чист |
| AC2, строка 1 | выполнено | тот же тест: навык отказа оканчивается на `guides/use-plain-pub/SKILL.md` |
| AC2, строка 2 | выполнено | `each_profile_lint_leads_to_a_skill_that_names_it`: навык существует и называет правило; указание заменить на `pub` — текст навыка, поведение агента тестом не проверяется |
| AC3 | выполнено | `candidate-lint` и `lint` на коде рига чисты; в семи местах стоит `pub`; архитектурные проверки в составе `lint` проходят и до, и после |
| AC4, строка 1 | выполнено | `lint_reports_each_clippy_message_as_an_error_with_the_skill_that_repairs_it` на `clippy::unwrap_used` |
| AC4, строка 2 | выполнено без отдельного теста на это правило | `clippy_checks_the_binaries_and_examples_but_not_the_tests`: Clippy не запускается на тестовых целях, проверено на `as_conversions` |

Ограничения: для программ тест фиксирует поведение Clippy 1.100; пины рантайма ещё не обновлены.
