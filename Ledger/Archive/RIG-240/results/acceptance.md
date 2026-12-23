# Приёмка RIG-240

Проверено на коммите 8638634: гейт прошёл целиком, 854 теста и 2 теста `grammar_names`, `candidate-lint`, `lint`, `ledger`,
`rustfmt` и проверки Python. Проверка `tools` пройдена отдельно до коммита, гейт откладывает её до слияния. Все 14
критериев выполнены. Из 95 мест закрыты 94, место p06.20 закрыто для агента и открыто для самого пользователя (AC2).

Живые пробы шли на кандидате во временных проектах, которые потом удалены.

## AC1

| Строка | Свидетельство |
| --- | --- |
| 1, 6 | `nested_worktrees_and_repositories_survive_by_name_and_the_output_beside_them_goes` |
| 2 | `an_ignored_agent_directory_stays_whole_and_the_worktree_in_it_is_named` |
| 3 | `merge_removes_ignored_files_and_finished_runs_but_keeps_state_tracked_and_outside_files` |
| 4 | `a_kept_path_survives_until_it_leaves_the_list` |
| 5 | `only_the_runtimes_pinned_at_the_base_and_at_unmerged_branches_remain`: рантайм неслитой ветки остаётся на диске; сам переход тестом не выполнен |

Места: p06.8, p07.1, p07.2, p07.3, p07.5, p07.7 — тесты таблицы; p07.6 — `a_directory_whose_lock_is_held_stays_by_name`;
p08.2 — `a_run_is_tied_to_the_boot_session_that_clock_corrections_do_not_change`; p12.4 —
`init_refuses_ignore_rules_that_keep_the_runtime_out_of_git`.

Предел: переход на уже слитую ветку или старый коммит с другим рантаймом заранее не отклоняется.

## AC2

| Строка | Свидетельство |
| --- | --- |
| 1 | `a_switch_refused_for_a_local_edit_keeps_the_edit_and_the_base` |
| 2 | `a_kept_file_that_only_the_branch_tracked_survives_a_merge_without_a_rebase`, `a_kept_file_that_the_branch_stopped_tracking_is_not_overwritten` |
| 3 | `notes_added_after_staging_stay_in_the_file_while_the_index_is_reset` |
| 4 | `write_commands_refuse_to_copy_or_rename_a_branch_and_keep_both` |
| 5 | `a_series_of_picks_carries_every_commit_and_resets_state_after_the_last` |

Места: p05.6, p05.7, p06.5, p06.9, p06.23, p01.9 — тесты таблицы; p06.21 —
`a_commit_of_named_files_does_not_pass_with_the_previous_state`; p06.20 —
`an_agent_amends_a_commit_only_with_its_state`.

Пределы: если файл из `keep` хранит в Git ещё и база, слияние отказывает и просит убрать его в сторону, файл при этом
цел. Собственный `git commit --amend` пользователя по-прежнему может записать пустой `State.md` (p06.20): хук не отличает
его от разрешённого коммита одного `State.md`.

## AC3

| Строка | Свидетельство |
| --- | --- |
| 1 | `approve_keeps_a_change_made_after_the_agent_wrote_its_proposal`, `a_file_changed_created_or_deleted_after_its_proposal_refuses_the_whole_overlay` |
| 2 | `a_file_that_cannot_be_written_leaves_every_file_as_it_was`, `a_link_or_a_directory_in_place_of_one_target_changes_nothing` |
| 3 | `init_refuses_to_disable_the_hooks_git_already_runs` |
| 4 | `sync_leaves_a_mod_the_user_switched_off_and_renews_its_source` |

Места: p13.13, p13.14, p13.15, p12.19, p12.27 — тесты таблицы; p12.21 —
`interactive_preserves_clippy_settings_edited_after_preview`; p12.29 —
`sync_changes_only_the_version_and_keeps_the_comment_and_the_line_endings`.

## AC4

| Строка | Свидетельство |
| --- | --- |
| 1 (p06.7) | `a_foreign_commit_already_fetched_here_is_not_overwritten` |
| 2 (p10.1) | `drafts_created_at_once_all_stay_under_their_own_numbers`, `cards_moved_at_once_keep_every_link_to_them` |
| 3 (p08.5) | `a_copied_project_leaves_the_runs_of_the_original` |

## AC5

Единственная строка, места p09.1, p17.1, p05.13: `a_commit_in_a_linked_worktree_keeps_the_repository_from_its_checks`,
`a_commit_of_all_changes_keeps_its_index_from_its_checks`.

## AC6

| Строка | Свидетельство |
| --- | --- |
| 1 | `tags_named_like_the_branches_do_not_replace_them` |
| 2 | `a_commit_added_after_the_gate_stays_on_the_branch` |
| 3 | `an_untracked_file_is_refused_by_name_even_when_git_hides_it` |
| 4 | `a_check_that_exits_cleanly_on_a_signal_does_not_pass` |

Места: p05.1, p05.44, p05.29, p05.12, p08.9 — тесты таблицы; p05.14 —
`tools_check_refuses_a_command_on_a_file_that_git_ignores`; p05.16 —
`a_change_staged_after_the_clock_was_set_back_is_built`; p05.32 —
`a_merge_is_refused_while_a_sparse_checkout_leaves_out_files_of_the_branch`; p10.14 —
`evidence_tracks_the_files_and_the_revision_of_a_submodule`; p10.15 —
`a_file_that_a_check_adds_to_its_export_is_refused_unless_the_export_ignores_it`; p17.7 —
`a_moved_submodule_is_a_change_even_when_the_project_tells_git_to_ignore_it`; p17.3, p27.20 —
`candidate_build_rebuilds_changed_content_even_with_an_old_mtime`; p27.1 —
`a_candidate_built_while_its_source_was_edited_and_restored_is_built_again`.

## AC7

| Строка | Свидетельство |
| --- | --- |
| 1 | `a_commit_and_a_merge_refuse_an_include_entry_that_selects_nothing`, `a_commit_and_a_merge_refuse_a_lint_rule_entry_that_selects_nothing`; живая проба `config-check`: `./Project/**`, `Project/` и опечатка в `checks.yaml` и `lint.yaml` отклонены |
| 2 | `a_project_without_checks_does_not_pass_the_gate` (пустой список), `invalid_config_is_actionable` |
| 3 | `a_commit_and_a_merge_refuse_a_test_that_no_group_selects` |
| 4, 5 | `config_check_refuses_a_check_entry_that_selects_nothing_unless_marked`, `config_check_refuses_an_include_entry_that_selects_nothing_unless_marked`; коммит и слияние вызывают ту же сверку |
| 6 | `a_new_entry_that_may_select_nothing_waits_for_the_user_once_the_project_has_sources` |
| 7 | `init_marks_the_include_entries_that_select_nothing_yet` |
| 8 | сверка читает только `include`; отдельного теста нет |

Места: p05.8, p13.4, p13.5, p09.12, p25.5 — тесты таблицы и
`config_check_recognizes_each_form_of_a_test_and_no_text_that_only_names_one`; p14.1, p26.4 —
`affected_groups_reject_invalid_configuration`; p27.4 — `an_empty_mark_outside_the_include_beside_it_is_rejected`;
p01.4 — `bootstrap_installs_a_revision_without_pinning_it`; p09.3 —
`a_module_that_would_be_skipped_is_an_error_and_a_named_file_is_not`.

## AC8

| Строка | Свидетельство |
| --- | --- |
| 1 | `a_member_beside_the_root_package_is_checked`; живая проба: коммит, ломающий тест соседнего крейта, отклонён с именем теста |
| 2 | `rust_init_checks_changes_of_crates_outside_the_source_directory`, `python_init_tests_code_outside_the_source_directory`; та же живая проба |
| 3 | `code_behind_a_feature_that_is_off_by_default_is_checked` |

Места: p12.2, p20.1, p20.14 — тесты таблицы; p12.3 — `rust_init_derives_workspace_member_roots`; p25.10 —
`a_rule_named_syntax_does_not_hide_a_file_that_cannot_be_parsed`; p11.8 —
`cargo_oracle_rejects_a_marked_function_named_like_a_test_of_another_crate`.

Предел: Clippy идёт с `--all-features`, поэтому проект с несовместимыми функциями Cargo `lint` не пройдёт.

## AC9

| Строка | Свидетельство |
| --- | --- |
| 1 | `a_protected_change_committed_around_the_hook_is_not_merged_until_the_user_approves_it`: коммит создан мимо хука, слияние сверяет содержимое ветки, а не способ, которым правка пришла |
| 2 | `an_approved_commit_merges_after_a_rebase_over_another_change_of_the_same_file` |
| 3 | `in_both_modes_lint_settings_replaced_by_a_link_to_weaker_ones_need_the_users_approval` |

Места: p05.2, p09.4 — тесты таблицы; p06.1 —
`a_lint_exception_committed_around_the_hook_is_not_merged_until_approved`; p05.20 —
`a_protected_file_stored_under_a_decomposed_name_waits_for_the_users_approval`.

## AC10

| Строка | Свидетельство |
| --- | --- |
| 1 | `a_weaker_lint_check_commits_only_with_the_users_approval` |
| 2 | `clippy_settings_tighten_freely_and_weaken_only_with_the_users_approval`, `the_cargo_configuration_does_not_silence_clippy` |
| 3 | `rust_flags_conditions_that_hide_code_from_clippy` |
| 4 | `in_both_modes_lint_settings_tighten_freely_and_weaken_only_with_the_users_approval` |

Места: p05.21, p13.3, p20.2, p24.2 — тесты таблицы; p24.9 —
`turning_clippy_away_from_its_manifest_commits_only_with_the_users_approval`; p14.12 —
`settings_of_one_package_of_the_workspace_are_an_error`; p24.1, p25.1 —
`the_order_of_two_architecture_rules_does_not_change_which_crates_are_foreign`; p05.3 —
`in_master_an_unstaged_move_of_the_lint_settings_frees_no_weakening_of_the_committed_ones`; p20.16 —
`rust_module_takes_only_a_list_of_compiler_flags`, `yaml_flags_an_allow_bundled_behind_short_switches`.

## AC11

| Строка | Свидетельство |
| --- | --- |
| 1 | `a_committed_lint_exception_repeated_elsewhere_in_its_file_needs_an_approval_of_its_own` |
| 2 | `propose_pin_names_the_settings_a_waiting_proposal_weakens` |
| 3 | `approve_refuses_a_whole_proposal_that_reaches_git_or_the_records` |

Места: p05.5, p05.19, p13.1 — тесты таблицы; p05.22 —
`an_excepted_unsafe_block_needs_a_new_approval_when_its_body_changes`; p05.17 —
`a_proposal_reaches_no_records_of_the_committed_runtime_directory_after_an_unstaged_move`.

## AC12

| Строка | Свидетельство |
| --- | --- |
| 1 | `no_mode_is_switched_inside_a_catalog_command` |
| 2 | `in_master_moving_guarded_paths_or_disabling_lint_commits_only_with_the_users_approval`, `an_uncommitted_move_of_the_memory_or_the_records_leaves_the_former_files_closed` |
| 3 | `edits_and_writes_of_enforcement_are_refused_alike_with_the_proposal_skill`, `missing_personal_agent_settings_stay_missing_and_stop_no_other_run` |

Места: p04.6, p06.6, p14.2, p14.3 — тесты таблицы; p05.4 —
`a_mode_prepared_in_another_runtime_directory_does_not_replace_the_users_mode`; p14.15 —
`a_pattern_among_the_protected_paths_is_an_error`; p03.6 —
`an_invalid_configuration_keeps_the_edit_rights_of_the_mode`; p09.14 —
`files_a_shell_command_of_a_hook_names_wait_for_the_user`.

## AC13

| Строка | Свидетельство |
| --- | --- |
| 1 | `write_commands_refuse_to_copy_or_rename_a_branch_and_keep_both`, `write_commands_cannot_change_the_base`, `a_catalog_command_in_a_subdirectory_cannot_change_the_base` |
| 2 | `sync_registers_the_git_hooks_of_a_clone_and_refuses_foreign_ones_before_writing`; живая проба: прямой коммит в базу отклонён |

Места p06.3, p06.4, p09.6, p12.5 — тесты таблицы.

## AC14

| Строка | Свидетельство |
| --- | --- |
| 1 | `committed_choices_are_kept_however_the_memory_directory_is_spelled` |
| 2 | `a_record_names_its_own_number_and_holds_no_text_outside_its_sections` |
| 3 | `a_branch_may_not_keep_a_number_that_its_base_issued_and_cancelled` |

Места: p11.1, p11.2, p11.4 — тесты таблицы; p11.23 — `a_registry_file_reached_through_a_symbolic_link_is_refused`.
