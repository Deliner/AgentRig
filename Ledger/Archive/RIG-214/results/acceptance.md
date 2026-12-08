# RIG-214 — приёмка

| Критерий | Результат | Свидетельство |
|---|---|---|
| AC1 | выполнен | `a_record_is_refused_without_its_sections_or_with_an_unknown_area` |
| AC2 | выполнен | навык `norm-or-choice`: поведение записывается инвариантом; раздел «Почему» требует проверка реестра |
| AC3 | выполнен | `revision_memory_rejects_a_number_that_skips_the_next_one`, `a_cancelled_invariant_number_is_not_issued_again` |
| AC4 | выполнен | `a_cancelled_number_stays_only_in_cards_and_test_data`, `a_line_naming_a_cancelled_number_may_be_rewritten` |
| AC5 | выполнен | `a_record_is_shown_with_what_it_stands_on_and_what_stands_on_it` |
| AC7 | выполнен | `agent_hooks/tests/marks.rs`, `decision_source_markers` |
| AC8 | выполнен | `agent_hooks/tests/marks.rs`, `a_committed_rule_is_not_rewritten_while_its_test_may_change` |
| AC9 | выполнен | формат индекса проверяет `just check --only ledger`; индекс рига проходит |
| AC10 | выполнен | в реестре рига 110 решений нового формата, у 22 инвариантов есть «Почему»; I001 и I003 заменены на I024 и I025 |
| AC11 | выполнен | `project_setup/tests/delivery.rs`, `init_matches_the_rig_setup_except_listed_differences` |

Отбор решений в AC10 (что норма, что устарело) — суждение по содержанию записей, проверка его не доказывает.

Границы: запись из оболочки останавливается только для файлов, названных в самой команде; скрипт, который пишет файлы,
не ловится.
