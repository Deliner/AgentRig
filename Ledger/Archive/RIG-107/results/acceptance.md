# RIG-107 — приёмка

| Критерий | Результат | Свидетельство |
|---|---|---|
| AC1 | выполнен | пропущена буква в `closure_expression` (`ownership/paired_calls.rs`): отказ — файл, строка 50, имя, rust |
| AC2 | выполнен | пропущена буква в поле `function` (`panic_surface.rs`): отказ со строкой 14, именем поля и грамматикой |
| AC3 | выполнен | опечатка в ветви `match` и имя в списке видов названы; знак проверяет тест макроса (`=>>`) |
| AC4 | выполнен | `function_definition` в `control_flow/hidden_exit.rs`: unknown node name in the rust grammar |
| AC5 | выполнен | из грамматики временно убран `closure_expression`: названы все 17 мест его записи |
| AC6 | выполнен | gate проходит; найдены `template_substitution` и `string_fragment`, их нет ни в одной грамматике |
| AC7 | выполнен | тест `grammar_names_accept_a_name_only_for_the_grammars_that_have_it` |

Найденные в AC6 имена были мёртвыми ветвями при разборе пути модуля Python, поведение не изменилось: его закрепляет
тест `python_static_string_forms_preserve_module_values`, а возврат таких имён отклоняет компиляция.

Проверки AC1–AC5 шли через `just lint` — проверку, которую запускает gate перед коммитом; правки затем откачены.
