[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · **Українська** · [简体中文](../zh-CN/config-reference.md)

# Довідник конфігурації

Який файл конфігурації що містить, де лежать файли і як обирається значення. Кожен ключ, його типове значення та призначення описано на сторінці його файлу: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) і [`desktop.toml`](desktop-toml.md). Вам рідко
доводиться редагувати файл вручну: [екран Налаштувань](settings.md) (`Ctrl+,`)
записує їх щойно ви щось змінюєте, і `gitpoulpi config set` теж.

## Два файли: `config.toml` і `tui.toml`

Налаштування лежать у двох файлах однієї папки.

| Файл | Що містить |
|---|---|
| `config.toml` | Усе, що спільне для кожного способу користування GitPoulpi: репозиторії, облікові записи та інтеграції, поведінка git, ШІ, MCP, оновлення, інсталяції, зовнішні інструменти та кілька ключів `[ui]`, перелічених у розділі [`[ui]` у `config.toml`](config-toml.md#ui-у-configtoml). |
| `tui.toml` | Налаштування інтерфейсу термінального UI: більша частина `[ui]` (тема, розкладка, стовпці, показ diff і зображень, мова, параметри миші й терміналу, ...), уся таблиця `[keybindings]` і `merge.side_by_side_min_width`. Їх перелічено в розділах [`[ui]` у `tui.toml`](tui-toml.md#ui-у-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) і [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) має третій файл, [`desktop.toml`](desktop-toml.md), у тій самій папці:
власну копію ключів `[ui]`, своїх для кожного інтерфейсу, і `[keybindings]`, а також кілька
власних ключів (розмір вікна, масштаб, рядок меню). Він ніколи не читає й не пише `tui.toml`. Див.
[Налаштування: один спільний файл, по файлу на інтерфейс](desktop.md#налаштування-один-спільний-файл-по-файлу-на-інтерфейс).

- **Як з'являється `tui.toml`.** GitPoulpi створює його сам, як копію налаштувань
  інтерфейсу, знайдених у `config.toml`: коли запускається термінальний UI й
  `config.toml` існує, або під час першої зміни налаштування інтерфейсу.
  `config.toml` від цього ніколи не змінюється.
- **Коли він існує, він - єдине джерело** для ключів, які йому належать. Ключ, якого
  в ньому немає, отримує типове значення, а не те, що старий `config.toml` ще може
  для нього містити. Щоб скинути такий ключ, видаліть його з `tui.toml`.
- **Старіший GitPoulpi**, встановлений поруч із цим, і далі читає власний повний
  `config.toml`. Налаштування, змінене потім у старішій версії, новіша не
  підхоплює, і навпаки.
- **У якому файлі ключ.** `gitpoulpi config get <key>` виводить файл у полі JSON
  `file` (з `--json`), `gitpoulpi config set <key> <value>` записує в нього, а
  `gitpoulpi config path` виводить `path` (`config.toml`) і `tui_file`
  (`tui.toml`). `gitpoulpi config get`, `set` і змінні `GITPOULPI_UI_*` зберігають
  ті самі назви ключів (`ui.theme`), хоч би в якому файлі ключ лежав; змінна й
  далі перемагає обидва файли.
- **Інсталяції.** Вигляд інсталяції, що не є основною, залишається в її записі
  `[installation.settings.<id>]` у `config.toml` (див.
  [`[installation]`](config-toml.md#installation-один-запис-на-кожен-gitpoulpi-на-цьому-компютері)).

## Де він лежить і як вибирається значення

| | |
|---|---|
| Файл | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), а також `tui.toml` і `desktop.toml` поруч із ним. `gitpoulpi config path` виводить їх. |
| Інша папка | `GITPOULPI_CONFIG_DIR=<dir>` переносить усю папку конфігурації (файли, `sessions/`, файли портів демона): портативне встановлення, тест або агент, якого тримають осторонь ваших власних налаштувань. |
| Пріоритет | вбудоване типове значення, потім `config.toml` (`tui.toml` для ключів, які йому належать), потім змінна `GITPOULPI_*`, потім прапорець командного рядка. Перемагає найвищий. Хибне значення (помилка в написанні варіанта у файлі, некоректна змінна) - це помилка, яку ніколи не ігнорують мовчки. |
| Змінні | Напишіть ключ великими літерами й замініть крапки на підкреслення: `general.auto_prune` стає `GITPOULPI_GENERAL_AUTO_PRUNE`. Лише для ключів, які GitPoulpi справді читає (не для позначених як *не використовується* на сторінках [`config.toml`](config-toml.md) і [`tui.toml`](tui-toml.md), і не для списків на кшталт `ui.log_columns_hidden`). |
| Прапорці | `--backend git2\|system` задає основний бекенд git (`git_backend.main`) демона, якого запускає ця команда, хай що кажуть файли. |
| Токени й ключі | Ніколи не в цьому файлі. Токени хостингів і API-ключі ШІ потрапляють до системного помічника облікових даних (Git Credential Manager, libsecret / `pass`, Keychain); у файлі зберігається лише посилання (`token_ref`). Без помічника збереження токена завершується повідомленням про помилку, а токен живе лише до кінця сеансу. |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` тримає файл розрідженим (лише ключі, які хтось задав) і зберігає ключі,
про які його не питали, але видаляє коментарі. Він відмовляється від списків і цілих
таблиць, окрім `keybindings.*` (кілька комбінацій через пробіл; порожнє значення
скасовує прив'язку). `[[profiles]]`, `[[integrations]]` і `[[ai.profiles]]`
редагуйте в Налаштуваннях або вручну.

## Налаштування репозиторію: `.gitpoulpi/repo-state.toml`

Зберігається всередині репозиторію; папка ігнорує сама себе (`.gitignore` з `*`), тож
ніколи не відображається як зміна. Записується TUI і CLI; вам рідко доводиться її редагувати.

| Ключ | Що це | Задається через |
|---|---|---|
| `[preferences] encoding` | Перевизначає тут `git.default_encoding` | Налаштування > Git і кодування |
| `[preferences] lfs_enabled` | Перевизначає тут `git.lfs_enabled` | Налаштування > Git і кодування |
| `[preferences.git_backend]` | `main` і `[preferences.git_backend.operations]`: власний вибір бекенду git для цього репозиторію, у формі [`[git_backend]`](config-toml.md#git_backend-яка-реалізація-виконує-роботу-git); переважає глобальний | Налаштування > Git і кодування (**Бекенд git**, основний) |
| `[preferences] profile` | Ідентифікатор `[[profiles]]`, що підписує тут commit'и; відсутній означає `general.active_profile` | випадаючий список профілів на панелі інструментів, **Репозиторій: змінити профіль...** |
| `[preferences] autocrlf`, `eol` | *Поки не використовуються* | Налаштування > Git і кодування |
| `[preferences] push_after_commit` | Надсилати гілку до її upstream після кожного commit'у (за відсутності вимкнено) | Налаштування > Налаштування репозиторію > Commit |
| `[preferences] skip_hooks_by_default` | «Пропустити хуки» у формі commit'у спершу позначене (за відсутності вимкнено) | Налаштування > Налаштування репозиторію > Commit |
| `[preferences] squash_merge` | Merge локальної гілки робить squash: кладе в індекс, без merge-commit'у (за відсутності вимкнено) | Налаштування > Налаштування репозиторію > Опції merge |
| `[preferences] template_apply`, `template_strip_comments` | Заповнювати порожню форму commit'у шаблоном; прибирати рядки-коментарі з `#` під час commit'у (обидва вимкнені за відсутності) | Налаштування > Налаштування репозиторію > Шаблон повідомлення |
| `[preferences] conflict_detection` | Завчасне виявлення конфліктів для цього репозиторію; за відсутності діє `general.conflict_detection` | Налаштування > Налаштування репозиторію > Запобігання конфліктам |
| `[preferences] conflict_base_branches` | Власні шаблони базових гілок репозиторію, по одному в рядку (й далі діють як **Власний список**) | Налаштування > Налаштування репозиторію > Запобігання конфліктам |
| `[preferences] conflict_base_source` | Звідки беруться базові гілки: `default` (глобальний типовий список), `list` (`conflict_base_list`) або `own` (`conflict_base_branches`). За відсутності: власні шаблони, якщо вони є, інакше типовий | Налаштування > Налаштування репозиторію > Запобігання конфліктам |
| `[preferences] conflict_base_list` | `[conflict_prevention.lists.<name>]`, за яким іде цей репозиторій, коли джерело - `list`; видалений список повертає до типового | Налаштування > Налаштування репозиторію > Запобігання конфліктам |
| `commit-template.txt` (файл поруч із `repo-state.toml`) | Шаблон commit'у; на нього вказує `commit.template` у git | Налаштування > Налаштування репозиторію > Шаблон повідомлення |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: інструкції ШІ для цього репозиторію | Налаштування > Налаштування репозиторію > ШІ |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` для однієї дії тут | Налаштування > Налаштування репозиторію > ШІ |
| `default_remote` | Remote, який використовують Push/Pull/Fetch в одне клацання | меню remote'ів, `gitpoulpi remote default <name>` |
| `hosting_integration` | Профіль `[[integrations]]`, закріплений тут | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Проєкт провайдера, який читають списки PR / issue, як `{ integration, project, filter }`. `filter` необов'язковий: додатковий вираз, рідний для провайдера (фрагмент Jira JQL, умова Azure WIQL, назви списків Trello), що додається через AND до запиту списку; GitHub і GitLab його ігнорують. | розділи бічної панелі, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Перевизначає тут `git.merge_fast_forward`: `never`, `allowed` або `only` | Налаштування > Налаштування репозиторію > Опції merge |
| `[preferences] default_push_targets` | Remote'и, до яких нова гілка надсилається також; копіюються в гілку, коли вона вперше отримує upstream | Налаштування > Налаштування репозиторію > Git і кодування; див. [Кілька remote'ів](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Власні значення цього репозиторію для ключів `[ai.review]` і `[ai.hosting_reply]`; відсутні ключі успадковують глобальні | Налаштування > Налаштування репозиторію > ШІ |
| `hosting_post_as`, `hosting_identity` | Ім'я, від якого ваші повідомлення потрапляють на хостинг у цьому репозиторії (перевизначає `general.hosting_post_as`), і логін, який GitPoulpi дізнається з першого повідомлення, опублікованого токеном бота, якщо його не задано | Налаштування > Налаштування репозиторію > SSH і облікові дані; див. [Розмови](conversations.md#публікація-від-імені) |
| `assignment_blocked` | У issue і pull request'ах цього репозиторію з GitPoulpi нікого не можна призначати | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Мітки, що є колонками дошки issue на хостингу без робочого процесу, у порядку дошки | кнопка **Колонки** дошки |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Що ви востаннє прочитали в кожній розмові (решта непрочитана), чи показуються системні події, і коментарі, опубліковані цією інсталяцією (їх бот може редагувати чи видаляти) | записує вигляд розмови |
| `reviews` | Локальний стан рецензії в застосунку для кожного запиту: чернетки коментарів, переглянуті файли | записує вигляд рецензії |
| `ref_visibility` | Приховані / виділені (solo) ref'и | бічна панель Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remote'и, приховані з графа цілком (кожна гілка, і ті, що завантажені пізніше) | ⊙ і меню remote'а, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Згорнуті розділи бічної панелі та папки гілок і tag'ів. `[folds]` містить також `status_folders` (згорнуті папки дерев файлів Unstaged / Staged) і `commit_folders` (згорнуті папки дерева змінених файлів commit'у, однакові для кожного commit'у), кожен обмежений 500 шляхами, найстарші відкидаються першими | бічна панель, дерева файлів |
| `pending_auto_stash` | Stash, який зробив GitPoulpi і ще не повернув | записується демоном; див. [Auto-stash](log-and-history.md#auto-stash) |

## Інші змінні середовища

| Змінна | Дія |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Папка конфігурації (див. вище). |
| `GITPOULPI_TOKEN_<ID>` | Токен хостингу для профілю `<ID>`, понад збережений (CI, одноразове використання). |
| `GITPOULPI_GIT` | Виконуваний файл `git` (типово: `git` у `PATH`; у Windows - справжній `mingw64\bin\git.exe` за шимом `cmd\git.exe` Git for Windows, що заощаджує процес на кожному виклику). |
| `GITPOULPI_LANG=fr` | Мова інтерфейсу, понад `ui.language` (будь-яке значення `ui.language`; `qps` - псевдолокаль для перекладачів). Невідоме або порожнє значення ігнорується. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Жодних зображень узагалі, що б не казала конфігурація. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Підказки щодо роздільної здатності зображень (розмір клітинки в пікселях; надвибірка, типово 2, `1` заощаджує CPU). |
| `GITPOULPI_NO_BROWSER=1` | Ніколи не запускати вебпереглядач (URL усе одно показується). |
| `GITPOULPI_TIMING=1` | Записувати тривалість запитів у `gitpoulpi-timing.log` у тимчасовій папці (звіти про продуктивність). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Не чекати на Enter після виходу TUI з помилкою. |
