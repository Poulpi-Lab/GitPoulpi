[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · **Русский** · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Справочник по конфигурации

Какой файл конфигурации что содержит, где лежат файлы и как выбирается значение. Каждый ключ, его значение по умолчанию и назначение описаны на странице его файла: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) и [`desktop.toml`](desktop-toml.md). Файл
редко приходится править вручную: [экран настроек](settings.md) (`Ctrl+,`)
записывает их по мере ваших изменений, как и `gitpoulpi config set`.

## Два файла: `config.toml` и `tui.toml`

Настройки лежат в двух файлах одной папки.

| Файл | Что хранит |
|---|---|
| `config.toml` | Всё, что общее для любого способа использования GitPoulpi: репозитории, аккаунты и интеграции, поведение git, ИИ, MCP, обновления, установки, внешние инструменты и несколько ключей `[ui]`, перечисленных в разделе [`[ui]` в `config.toml`](config-toml.md#ui-в-configtoml). |
| `tui.toml` | Настройки интерфейса терминального UI: большая часть `[ui]` (тема, раскладка, колонки, отображение diff и изображений, язык, параметры мыши и терминала, ...), вся таблица `[keybindings]` и `merge.side_by_side_min_width`. Они перечислены в разделах [`[ui]` в `tui.toml`](tui-toml.md#ui-в-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) и [`[merge]`](tui-toml.md#merge). |

У [GitPoulpi Desktop](desktop.md) есть третий файл, [`desktop.toml`](desktop-toml.md), в той же папке:
его собственная копия ключей `[ui]`, своих для каждого интерфейса, и `[keybindings]`, плюс несколько
собственных ключей (размер окна, масштаб, строка меню). Он никогда не читает и не пишет `tui.toml`. См.
[Настройки: один общий файл и по файлу на интерфейс](desktop.md#настройки-один-общий-файл-и-по-файлу-на-интерфейс).

- **Как появляется `tui.toml`.** GitPoulpi создаёт его сам, как копию настроек
  интерфейса из `config.toml`: при запуске терминального UI, если `config.toml`
  существует, или при первом изменении настройки интерфейса. `config.toml` при
  этом никогда не изменяется.
- **Как только он существует, он единственный источник** для своих ключей. Ключ,
  которого в нём нет, принимает значение по умолчанию, а не то, что может ещё
  хранить для него старый `config.toml`. Чтобы сбросить такой ключ, удалите его из
  `tui.toml`.
- **Более старый GitPoulpi**, установленный рядом с этим, продолжает читать свой
  полный `config.toml`. Настройка, изменённая позже в старой версии, не
  подхватывается новой, и наоборот.
- **В каком файле ключ.** `gitpoulpi config get <key>` выводит файл в поле JSON
  `file` (с `--json`), `gitpoulpi config set <key> <value>` пишет в него, а
  `gitpoulpi config path` выводит `path` (`config.toml`) и `tui_file`
  (`tui.toml`). `gitpoulpi config get`, `set` и переменные `GITPOULPI_UI_*`
  сохраняют одни и те же имена ключей (`ui.theme`), в каком бы файле ключ ни
  лежал; переменная по-прежнему имеет приоритет над обоими файлами.
- **Установки.** Внешний вид установки, отличной от основной, остаётся в её записи
  `[installation.settings.<id>]` в `config.toml` (см.
  [`[installation]`](config-toml.md#installation-по-записи-на-каждый-gitpoulpi-на-этом-компьютере)).

## Где он находится и как выбирается значение

| | |
|---|---|
| Файл | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), а также `tui.toml` и `desktop.toml` рядом с ним. `gitpoulpi config path` выводит их. |
| Другая папка | `GITPOULPI_CONFIG_DIR=<dir>` переносит всю папку конфигурации (файлы, `sessions/`, файлы портов демона): переносимая установка, тест или агент, которого нужно держать подальше от ваших настроек. |
| Приоритет | встроенное значение по умолчанию, затем `config.toml` (`tui.toml` для принадлежащих ему ключей), затем переменная `GITPOULPI_*`, затем флаг командной строки. Побеждает самое позднее. Неверное значение (опечатка в варианте выбора в файле, неверная переменная) - это ошибка, а не молчаливый пропуск. |
| Переменные | Напишите ключ заглавными буквами и замените точки подчёркиваниями: `general.auto_prune` превращается в `GITPOULPI_GENERAL_AUTO_PRUNE`. Только для ключей, которые GitPoulpi действительно читает (не для помеченных как *не используются* на страницах [`config.toml`](config-toml.md) и [`tui.toml`](tui-toml.md) и не для списков вроде `ui.log_columns_hidden`). |
| Флаги | `--backend git2\|system` задаёт основной бэкенд git (`git_backend.main`) демона, который запускает эта команда, что бы ни было в файлах. |
| Токены и ключи | Никогда не хранятся в этом файле. Токены хостингов и API-ключи ИИ попадают в системный помощник учётных данных (Git Credential Manager, libsecret / `pass`, Keychain); в файле лежит только ссылка (`token_ref`). Без помощника сохранение токена завершается ошибкой с сообщением, и токен живёт только до конца сеанса. |

```
gitpoulpi config path                          # файл и существует ли он уже
gitpoulpi config get general.auto_stash        # значение, слой, откуда оно взято (default/file/env/flag), и читает ли его что-нибудь
gitpoulpi --json config get ui                 # целый раздел
gitpoulpi config set general.auto_stash always # проверяется по схеме, затем записывается
```

`config set` держит файл разреженным (только ключи, которые кто-то задавал) и сохраняет
ключи, о которых речи не шло, но удаляет комментарии. Он отказывается принимать списки и
целые таблицы, кроме `keybindings.*` (несколько последовательностей клавиш через пробел;
пустое значение снимает привязку). `[[profiles]]`, `[[integrations]]` и `[[ai.profiles]]`
правьте в настройках или вручную.

## Настройки репозитория: `.gitpoulpi/repo-state.toml`

Хранится внутри репозитория; папка игнорирует саму себя (`.gitignore` со строкой `*`),
поэтому никогда не показывается как изменение. Записывается TUI и CLI; править её
вручную приходится редко.

| Ключ | Что это | Чем задаётся |
|---|---|---|
| `[preferences] encoding` | Переопределяет `git.default_encoding` здесь | Настройки > Git и кодировка |
| `[preferences] lfs_enabled` | Переопределяет `git.lfs_enabled` здесь | Настройки > Git и кодировка |
| `[preferences.git_backend]` | `main` и `[preferences.git_backend.operations]`: собственный выбор бэкенда git для этого репозитория, в форме [`[git_backend]`](config-toml.md#git_backend-какая-реализация-выполняет-работу-git); важнее глобального | Настройки > Git и кодировка (**Бэкенд git**, основной) |
| `[preferences] profile` | Идентификатор `[[profiles]]`, от имени которого здесь создаются commit'ы; отсутствие означает `general.active_profile` | выпадающий список профилей на панели инструментов, **Репозиторий: сменить профиль...** |
| `[preferences] autocrlf`, `eol` | *Пока не используются* | Настройки > Git и кодировка |
| `[preferences] push_after_commit` | Делать push ветки в её upstream после каждого commit'а (выкл., если нет) | Настройки > Настройки репозитория > Commit |
| `[preferences] skip_hooks_by_default` | «Пропустить хуки» в форме commit'а начинается отмеченным (выкл., если нет) | Настройки > Настройки репозитория > Commit |
| `[preferences] squash_merge` | Слияние локальной ветки делает squash: добавляет в индекс, без merge-commit'а (выкл., если нет) | Настройки > Настройки репозитория > Настройки merge |
| `[preferences] template_apply`, `template_strip_comments` | Заполнять пустую форму commit'а шаблоном; убирать строки комментариев `#` при создании commit'а (оба выкл., если нет) | Настройки > Настройки репозитория > Шаблон сообщения |
| `[preferences] conflict_detection` | Проактивное обнаружение конфликтов для этого репозитория; если нет, действует `general.conflict_detection` | Настройки > Настройки репозитория > Предотвращение конфликтов |
| `[preferences] conflict_base_branches` | Собственные шаблоны базовых веток репозитория, по одному в строке (используются как **Собственный список**) | Настройки > Настройки репозитория > Предотвращение конфликтов |
| `[preferences] conflict_base_source` | Откуда берутся базовые ветки: `default` (глобальный список по умолчанию), `list` (`conflict_base_list`) или `own` (`conflict_base_branches`). Если нет: собственные шаблоны, когда они есть, иначе список по умолчанию | Настройки > Настройки репозитория > Предотвращение конфликтов |
| `[preferences] conflict_base_list` | `[conflict_prevention.lists.<name>]`, которому репозиторий следует при источнике `list`; удалённый список заменяется списком по умолчанию | Настройки > Настройки репозитория > Предотвращение конфликтов |
| `commit-template.txt` (файл рядом с `repo-state.toml`) | Шаблон commit'а; на него указывает `commit.template` git | Настройки > Настройки репозитория > Шаблон сообщения |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: инструкции ИИ для этого репозитория | Настройки > Настройки репозитория > ИИ |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` для одного действия здесь | Настройки > Настройки репозитория > ИИ |
| `default_remote` | Remote, который используют Push/Pull/Fetch в один щелчок | меню remote, `gitpoulpi remote default <name>` |
| `hosting_integration` | Закреплённый здесь профиль `[[integrations]]` | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Проект провайдера, который читают списки PR / задач, в виде `{ integration, project, filter }`. `filter` необязателен: дополнительное условие провайдера (фрагмент Jira JQL, условие Azure WIQL, названия списков Trello), присоединяемое через AND к запросу списка; GitHub и GitLab его игнорируют. | разделы боковой панели, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Переопределяет здесь `git.merge_fast_forward`: `never`, `allowed` или `only` | Настройки > Настройки репозитория > Настройки merge |
| `[preferences] default_push_targets` | Remote, в которые новая ветка тоже отправляется; копируются в ветку, когда у неё впервые появляется upstream | Настройки > Настройки репозитория > Git и кодировка; см. [Несколько remote](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Собственные значения этого репозитория для ключей `[ai.review]` и `[ai.hosting_reply]`; отсутствующие ключи наследуют глобальные | Настройки > Настройки репозитория > ИИ |
| `hosting_post_as`, `hosting_identity` | Имя, под которым ваши сообщения хостингу публикуются в этом репозитории (переопределяет `general.hosting_post_as`), и логин, который GitPoulpi узнаёт из первого сообщения, опубликованного токеном бота, если он не задан | Настройки > Настройки репозитория > SSH и учётные данные; см. [Беседы](conversations.md#публикация-от-имени) |
| `assignment_blocked` | В issue и pull request этого репозитория из GitPoulpi ничего нельзя назначить | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Метки, которые служат колонками доски issue на хостинге без рабочего процесса, в порядке доски | кнопка доски **Колонки** |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Что вы прочли в каждой беседе в последний раз (остальное непрочитано), показываются ли системные события, и комментарии, опубликованные этой установкой (их бот может изменять или удалять) | записываются видом беседы |
| `reviews` | Локальное состояние встроенного ревью по каждому запросу: черновые комментарии, просмотренные файлы | записывается видом ревью |
| `ref_visibility` | Скрытые / выделенные (solo) ссылки | боковая панель Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remote, скрытые из графа целиком (каждая ветка, в том числе полученные позже) | ⊙ и меню remote, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Свёрнутые разделы боковой панели и папки веток и tag'ов. `[folds]` также хранит `status_folders` (свёрнутые папки деревьев файлов Unstaged / Staged) и `commit_folders` (свёрнутые папки дерева изменённых файлов commit'а, одинаковые для каждого commit'а), каждое ограничено 500 путями, самые старые отбрасываются первыми | боковая панель, деревья файлов |
| `pending_auto_stash` | Stash, который создал GitPoulpi и ещё не вернул | записывается демоном; см. [Auto-stash](log-and-history.md#auto-stash) |

## Прочие переменные окружения

| Переменная | Действие |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Папка конфигурации (см. выше). |
| `GITPOULPI_TOKEN_<ID>` | Токен хостинга для профиля `<ID>`, имеет приоритет над сохранённым (CI, разовое использование). |
| `GITPOULPI_GIT` | Исполняемый файл `git` (по умолчанию: `git` из `PATH`; в Windows - настоящий `mingw64\bin\git.exe` за заглушкой `cmd\git.exe` из Git for Windows, что экономит процесс на каждый вызов). |
| `GITPOULPI_LANG=fr` | Язык интерфейса, имеет приоритет над `ui.language` (любое значение `ui.language`; `qps` - псевдолокаль для переводчиков). Неизвестное или пустое значение игнорируется. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Никаких картинок вообще, что бы ни говорила конфигурация. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Подсказки разрешения картинок (размер ячейки в пикселях; передискретизация, по умолчанию 2, `1` экономит CPU). |
| `GITPOULPI_NO_BROWSER=1` | Никогда не запускать веб-браузер (URL всё равно показывается). |
| `GITPOULPI_TIMING=1` | Писать время запросов в `gitpoulpi-timing.log` во временной папке (отчёты о производительности). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Не ждать Enter после выхода из TUI с ошибкой. |
