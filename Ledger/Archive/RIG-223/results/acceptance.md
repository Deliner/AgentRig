# RIG-223 — приёмка

Проверено на ветке `feature/RIG-223-atomic-approve`: гейт коммита `9e211a7` прошёл (288 тестов затронутых групп,
lint, rustfmt, memory). «Новый файл» проверяется сменой inode, как определяет карточка.

`Overlay::apply` и `Applied::restore` пишут каждый файл через `replace_with_permissions`
(`Project/shared/atomic_files/replacement.rs`): временный файл в том же каталоге, права, затем переименование.

## Критерии

- **AC1 — выполнен.** `an_overlay_puts_every_file_as_a_new_file_with_kept_or_proposed_permissions`
  (`Project/shared/atomic_files/tests/mod.rs`): исполняемый `bin/tool` и файл настроек получают новый inode и
  предложенное содержимое, файл `new/run` в новом каталоге создаётся. Через сам `just approve` то же для
  `.agentrig/commands.yaml` проверяет `approve_applies_a_valid_proposal_and_restores_the_files_after_an_invalid_one`
  (`Project/change_delivery/git/tests/approval.rs`). Запуск настоящего рантайма на macOS после approve тестом не
  проверялся: он держится на новом inode.
- **AC2 — выполнен.** Тот же тест overlay: 755 и 644 сохраняются при предложенных 600, новый файл получает 755
  предложенного. Тест approve: права `.agentrig/commands.yaml` не меняются.
- **AC3 — выполнен.** Тест overlay: после отката исполняемый файл и файл настроек снова новые файлы с прежним
  содержимым и правами 755 и 644, новый файл удалён. Тест approve: неверный файл команд отклоняется с «restored», файл
  возвращается с прежним содержимым и правами новым файлом. Все три вида файлов в одном отказе одного approve
  отдельным тестом не собраны: откат идёт одним циклом `restore` по всем файлам.
