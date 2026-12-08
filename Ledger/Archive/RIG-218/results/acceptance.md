# Приёмка RIG-218

Проверено на коммите 063e47d: ветковой гейт прошёл целиком, 739 тестов и 2 теста крейтов имён. Тесты команд — в
`Project/project_memory/tests/queue.rs`, остановка по скиллам — в `Project/agent_hooks/tests/queue_commands.rs`.

| Критерий | Итог | Свидетельство |
|---|---|---|
| AC1, AC2 | выполнено | `cards_are_listed_by_section_and_read_by_number` |
| AC3 | выполнено | `a_new_draft_takes_a_number_no_card_ever_had` |
| AC4 | выполнено | `a_card_moves_with_its_directory_and_the_links_to_it`, `an_unready_or_misplaced_card_does_not_move` |
| AC5 | выполнено | `the_next_decision_number_is_shown_without_a_change`; номер берётся из `Next:`, который только растёт |
| AC6 | выполнено | `just list`: одна команда `ledger` |
| AC7 | выполнено | `a_ledger_command_waits_for_the_skill_of_each_section_it_changes` |
| AC8 | выполнено | проверка `ledger`, тест `init`, `just ledger cards`: 13 прежних карточек в Drafts |
| AC9, AC13 | текст скиллов | поведение агента тестом не проверяется |
| AC10 | выполнено | скиллы, CLAUDE.md и AGENTS.md; правку инструкций пользователь одобрил `! just approve` |
| AC11 | выполнено | `a_change_stays_when_the_ledger_check_then_fails`; строка называется для ошибок карточек |
| AC12 | выполнено | `only_a_card_nothing_names_is_deleted`; последняя строка (не удалять без просьбы) — текст скилла |

Ограничения: ссылки не переписываются в записях реестра и в защищённых инструкциях.
