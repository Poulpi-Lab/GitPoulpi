[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · **Українська** · [简体中文](../zh-CN/config-toml.md)

# Довідник `config.toml`

Усі ключі `config.toml`, їхні типові значення та призначення: налаштування, спільні для кожного способу користування GitPoulpi. Де лежить файл і як обирається значення: [Довідник конфігурації](config-reference.md). Налаштування інтерфейсу термінального UI - у [`tui.toml`](tui-toml.md).

У таблицях **Перезапуск** означає, що значення читається під час запуску; уся
решта застосовується одразу (або під час наступного оновлення, fetch чи закриття
Налаштувань).

## `[general]`

| Ключ | Типово | Значення та дія |
|---|---|---|
| `general.default_backend` | `"git2"` | Старіше написання основного бекенду git: `git2` або `system`. Його й далі читають, коли `git_backend.main` не задано (а його змінна чи `--backend` і далі переважають `git_backend.main` у файлі). Налаштування записують `git_backend.main` і видаляють цей ключ. Див. [`[git_backend]`](#git_backend-яка-реалізація-виконує-роботу-git). |
| `general.auto_stash` | `"ask"` | Коли локальні зміни блокують checkout (зокрема нової гілки), pull, merge, rebase, cherry-pick, revert або pop/apply stash: `ask` (діалог у TUI; CLI і MCP завершуються помилкою й називають `--autostash`), `always` (stash, виконати, pop) або `never` (відмовити). Див. [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | Auto-stash забирає також невідстежувані файли. |
| `general.initial_commits_in_graph` | `5000` | Скільки commit'ів Log завантажує спочатку (щонайменше 500). Більше значення коштує пам'яті й часу малювання на величезних репозиторіях. |
| `general.lazy_load_commits_in_graph` | `true` | Підвантажувати старіші commit'и, коли ви прокручуєте близько до кінця. Вимкнено: Log зупиняється на початковій кількості. |
| `general.commits_per_lazy_page` | `1000` | Commit'ів на одну фонову сторінку (щонайменше 50). |
| `general.max_commits_in_graph` | `100000` | Де зупиняється ліниве завантаження (приблизно 300 байтів на commit); `0` = без обмеження. |
| `general.auto_fetch_interval_minutes` | `5` | Фоновий Fetch All кожні N хвилин, від 0 до 60; `0` = вимкнено. **Перезапуск.** |
| `general.auto_fetch_interval_unit` | `"auto"` | Одиниця, в якій Налаштування показують інтервал: `minutes`, `hours` або `auto`. Лише для показу: інтервал завжди дорівнює `auto_fetch_interval_minutes` хвилин. `auto` (і конфіг без цього ключа) вибирає найбільшу одиницю, що ділить хвилини націло (60 читається як «1 година», 45 - «45 хвилин»); непридатна одиниця ігнорується. Налаштування пишуть обидва ключі; старіший GitPoulpi ігнорує одиницю й усе одно читає хвилини. |
| `general.fetch_on_tab_open` | `true` | Fetch All під час відкриття вкладки (пропускається, якщо GitPoulpi робив fetch цього репозиторію менш ніж 60 с тому). |
| `general.post_quantum_tls` | `true` | Пропонує гібридний постквантовий обмін ключами X25519MLKEM768 у власних захищених з'єднаннях GitPoulpi: хостинг і трекери задач, постачальники ШІ, аватари, шрифти та завантаження оновлень. Типово ввімкнено. Вимкніть, якщо проксі або старий сервер відхиляє з'єднання. Трафік самого git (разом з SSH) це не зачіпає. Зміна діє з наступного з'єднання. Крок оновлення, що виконується з правами адміністратора, не читає цей файл і завжди пропонує гібридну групу. |
| `general.auto_prune` | `true` | Fetch'і також чистять віддалені гілки відстеження, яких уже немає. Не скасовується: вичищений ref повертається з наступним fetch'ем, якщо гілка з'явиться знову. Задайте `false`, щоб зберігати їх. |
| `general.auto_prune_tags` | `false` | Fetch також видаляє локальні tag'и, які видалив remote (лише ті, що були на ньому; tag, якого ви ніколи не надсилали, лишається). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Оновлення списків pull request'ів / issue та чипа на панелі інструментів, від 0 до 120; `0` = лише на вимогу й за подіями. |
| `general.hosting_refresh_unit` | `"auto"` | Одиниця, в якій Налаштування показують оновлення: `minutes`, `hours` або `auto`, читається так само, як `general.auto_fetch_interval_unit`. Лише для показу. |
| `general.hosting_post_as` | `""` | Ім'я, від якого повідомлення потрапляють на хостинг, коли токен репозиторію належить боту (токен GitHub App), наприклад `my-app[bot]`: показується в кожному полі введення й використовується, щоб розпізнавати ваші власні коментарі. Порожньо: береться з хостингу, інакше дізнається з першої публікації. Репозиторій може його перевизначити (Налаштування, SSH і облікові дані репозиторію). |
| `general.keep_submodules_up_to_date` | `false` | Після checkout або pull виконувати `git submodule update --init --recursive`, коли підмодуль відстав. Див. [Підмодулі](submodules.md). |
| `general.default_branch_name` | `"main"` | Перша гілка репозиторію, створеного через Init; порожнє значення віддає вибір git. Нічого не перейменовує. |
| `general.delete_orig_files_after_merge` | `false` | Після merge, який відбувся, видаляти резервні файли `*.orig`. |
| `general.optimistic_display` | `false` | «Одразу показувати зміни ref»: видалення, перейменування, створення чи fast-forward гілки та створення, переміщення чи видалення tag'у одразу показують очікуваний результат (мітка зникає, переміщується чи додається, курсивом як очікувана), доки не надійдуть справжні ref; невдала дія скасовується, і рядок стану про це каже. До того дію з очікуваним ref відхиляють із причиною. Застосовується одразу. |
| `general.remember_tabs` | `true` | Відкривати вкладки минулої сесії. Якщо вимкнено, запуск усередині репозиторію відкриває лише цей репозиторій, а запуск поза ним відкриває лише «Головну». **Перезапуск.** |
| `general.radar_enabled` | `true` | [Radar](radar.md): його вкладка, команди палітри, `Alt+R` і фонове завантаження даних. Вимкнено: усе це приховано, і для нього нічого не завантажується. Застосовується одразу; у збірці без функції `radar` не показується. |
| `general.startup_tab_in_repo` | `"current-repo"` | Вкладка, на якій відкривається запуск, коли папка, з якої його виконано, лежить усередині репозиторію: `"current-repo"` (вкладка цього репозиторію, за потреби відкрита), `"last"` (вкладка, активна під час останнього виходу), `"home"` або `"radar"`. Репозиторій, указаний через `--repo`, завжди відкриває власну вкладку. `"last"` відкриває «Головна» при вимкненому `remember_tabs` або якщо нічого не запам'ятовано; `"radar"` відкриває «Головна», якщо Radar вимкнено або його немає в збірці. Читається один раз при запуску; потрібен перезапуск. |
| `general.startup_tab_outside_repo` | `"home"` | Вкладка, на якій відкривається запуск, коли папка, з якої його виконано, не є репозиторієм (наприклад, папка користувача): `"home"`, `"last"` або `"radar"`. `"last"` відкриває «Головна» при вимкненому `remember_tabs` або якщо нічого не запам'ятовано; `"radar"` відкриває «Головна», якщо Radar вимкнено або його немає в збірці. Читається один раз при запуску; потрібен перезапуск. |
| `general.startup_tab_launcher` | `"last"` | Вкладка, на якій відкривається запуск, коли GitPoulpi запущено створеним ним ярликом на робочому столі або в меню «Пуск» (він передає `--launcher`), незалежно від папки: `"home"`, `"last"` або `"radar"`. Має пріоритет над двома налаштуваннями вище. `"last"` відкриває «Головна» при вимкненому `remember_tabs` або якщо нічого не запам'ятовано; `"radar"` відкриває «Головна», якщо Radar вимкнено або його немає в збірці. Читається один раз при запуску; потрібен перезапуск. |
| `general.group_worktree_tabs` | `true` | Тримати вкладки пов'язаних worktree репозиторію одразу після вкладки цього репозиторію: коли відкривається worktree, коли вкладку worktree відтягують геть (вона повертається на місце поруч зі своєю групою; вкладка репозиторію - голова групи, а її worktree йдуть за нею) і коли налаштування вмикають. Вимкнено: вкладки лишаються там, де ви їх поставили. |
| `general.undo_depth` | `100` | На скільки операцій назад може відкотити Скасувати; `0` = без обмежень. |
| `general.conflict_detection` | `true` | Завчасне виявлення конфліктів: позначка в Log, коли злиття поточної гілки в гілку, від якої її створено, спричинило б конфлікт. Обчислюється у фоні (злиття в пам'яті: ваші файли, індекс і refs не змінюються). Репозиторій може вимкнути її для себе (`[preferences] conflict_detection`). Базові гілки, з якими вона порівнює, мають власні списки: [`[conflict_prevention]`](#conflict_prevention-списки-базових-гілок). Див. [Вирішення конфліктів merge](merge-conflicts.md#запобігання-конфліктам). |
| `general.dev_mode` | відсутній (автоматично) | Для тих, хто збирає GitPoulpi з клонованого репозиторію; ніколи не показується в Налаштуваннях. Відсутній: увімкнено, коли запущений exe лежить у `<checkout>/target/<profile>/` (`Cargo.toml` і `crates/gitpoulpi-tui` поруч із `target`). `true` / `false` задає його примусово. Режим розробника відкриває лише `ui.launcher_build`. Збірка в настільному робочому просторі клону теж зараховується: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Записувати те, що оболонка чи ШІ-агент роблять з гілками, tag'ами, stash'ами та HEAD, як записи історії скасувань з позначкою «зовнішнє», щоб `Ctrl+Z` міг це відкотити. Зміни файлів ніколи не фіксуються. Потрібне `undo_enabled`. Див. [Скасування й повторення](undo-redo.md#зміни-зроблені-поза-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: жодного обліку для скасування (найшвидше), історію скасувань стирають, кнопки Скасувати/Повторити зникають. Див. [Скасування й повторення](undo-redo.md). |
| `general.active_profile` | `""` | Ідентифікатор профілю з `[[profiles]]`, від імені якого створюються commit'и. Порожньо, або профіль із порожнім іменем чи e-mail: `user.name` / `user.email` git. |
| `general.external_editor` | `""` | Команда для пункту файлу, що відкриває його в редакторі, напр. `code -r {file}`. Порожньо: VS Code, якщо встановлено, інакше програма системи за замовчуванням. |
| `general.external_diff_tool` | `""` | Команда для «Відкрити в зовнішньому diff-інструменті»: `{local}` (версія commit'у / HEAD), `{remote}` (версія робочого дерева / індексу). Порожньо: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Команда для «Відкрити в зовнішньому інструменті merge» на картці конфлікту (двійковий, LFS або надто великий файл): `{base}`, `{local}` (A, поточне), `{remote}` (B, вхідне) і `{merged}` (файл, у який інструмент пише результат; GitPoulpi додає його в індекс, коли інструмент завершується успішно). Порожньо: `git mergetool --no-prompt`. |
| `general.file_explorer` | залежно від ОС | Команда для «Показати в папці»: `{path}` (файл), `{dir}` (його папка). Типово: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Три шаблони команд спершу розбиваються на аргументи (`"..."` групує слово), і лише
потім підставляються заповнювачі, тож шляхи з пробілами залишаються одним аргументом.
Оболонка не задіяна.

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` у `config.toml`

Кілька ключів `[ui]`, однакових для будь-якого інтерфейсу: зовнішні інструменти цього комп'ютера, ідентичність цієї інсталяції, які мережеві сервіси опитуються для аватарів і типові значення `log --format mermaid`. Вони читаються лише з `config.toml`; решта ключів `[ui]` - у [`tui.toml`](tui-toml.md#ui-у-tuitoml).

**Відкриття папки деінде**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.open_in` | *(відсутній)* | Список [Відкрити в](open-in.md): масив таблиць `[[ui.open_in]]` із `label` і `command`. Відсутній означає «ще не налаштовано»: список обчислюється зі застарілих ключів `ui.terminal_launch*` (значення, відмінне від `auto`, стає першим пунктом), файлового провідника ОС, мультиплексорів і терміналів, виявлених у середовищі (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...), та редакторів, знайдених у `PATH`. Перше збереження з Налаштувань записує список. `open_in = []` - порожній список. Не задається через `config set` (редагуйте файл). |
| `ui.open_in_default` | `""` | Мітка пункту, який запускає «Відкрити в типовому»; порожнє або невідоме значення означає перший пункт. |
| `ui.terminal_launch` | `"auto"` | Застаріле, див. нижче та [Відкрити в](open-in.md). Як старий *Термінал тут* відкривав термінал: `auto` (пресет `ui.launch`, інакше `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), пресет або `custom`. |
| `ui.terminal_launch_command` | `""` | Шаблон `custom`; `{repo}` - це папка. |

**Команди `ui.open_in`** спершу розбиваються на аргументи (пробіли, `'...'`, `"..."`), а потім змінні підставляються всередині кожного аргументу, тож папка з пробілами залишається одним аргументом; оболонка не задіяна, якщо тільки команда сама її не запускає (`sh -c '... "$GITPOULPI_CWD"'`). Змінні: `${cwd}` (папка вкладки), `${repo}` (корінь репозиторію), `${name}` (назва папки без шляху), `${branch}` (порожня при відокремленому HEAD), `${web_url}` (вебсторінка віддаленого репозиторію `origin`, коли це проєкт GitHub або GitLab, інакше порожня; пункт, що її використовує, відмовляється запускатися, коли вона порожня), `${env:NAME}` (порожня, якщо не задано). Старе `{repo}` і далі означає `${cwd}`. Будь-яке інше `${...}` - це помилка з його назвою. Приклад:

```toml
[ui]
open_in_default = "Herdr: new tab"

[[ui.open_in]]
label = "Herdr: new tab"
command = "herdr tab create --workspace ${env:HERDR_WORKSPACE_ID} --cwd ${cwd} --focus"

[[ui.open_in]]
label = "VS Code"
command = "code ${cwd}"
```

Застаріле: `ui.terminal_launch` і `ui.terminal_launch_command` ще читаються (вони наповнюють список, поки `ui.open_in` відсутній: `custom` стає «Terminal (custom)» із `{repo}`, переписаним на `${cwd}`, ідентифікатор пресета стає цим пресетом), але їх витіснив `ui.open_in`.

**Редактори зображень**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.image_editors` | *(відсутній)* | Редактори зображень для «Редагувати в»: масив таблиць `[[ui.image_editors]]` із `label` і `command`. Відсутній означає «ще не налаштовано»: список - це редактори, виявлені на цій машині (програми в `PATH`, встановлення Flatpak, відомі папки встановлення у Windows, `/Applications` у macOS), потім типовий застосунок ОС. Перше збереження з Налаштувань записує список. `image_editors = []` - порожній список. Не задається через `config set` (редагуйте файл). |
| `ui.image_editor_default` | `""` | Мітка редактора, який запускає «Редагувати в типовому»; порожнє або невідоме значення означає перший пункт. |

**Команди `ui.image_editors`** спершу розбиваються на аргументи (пробіли, `'...'`, `"..."`), а потім змінні підставляються всередині кожного аргументу, тож шлях з пробілами залишається одним аргументом; оболонка не задіяна. Змінні: `${file}` (абсолютний шлях до зображення), `${dir}` (його папка), `${name}` (його назва файлу), `${repo}` (корінь репозиторію, порожня для тимчасової копії), `${env:NAME}` (порожня, якщо не задано). Будь-яке інше `${...}` - це помилка з його назвою. Зображення, що не є файлом робочого дерева (версія commit'у, індекс, видалений файл), відкривається як **тимчасова копія лише для читання**, тож редактор не може зачепити репозиторій. Редактори без командного рядка (Affinity Photo з Microsoft Store, деякі встановлення Photoshop) у пресетах відсутні: напишіть власний пункт. Приклад:

```toml
[ui]
image_editor_default = "GIMP"

[[ui.image_editors]]
label = "GIMP"
command = "gimp ${file}"

[[ui.image_editors]]
label = "Paint.NET"
command = "\"C:\\Program Files\\paint.net\\paintdotnet.exe\" ${file}"
```

**Лаунчер та ідентичність**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.logo_color` | `""` | Колірна гама логотипа у вікні «Про GitPoulpi», slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); порожнє або невідоме значення означає типове для збірки (`lavender`). Записується, коли ви клацаєте логотип або вибираєте колір у вікні «Про GitPoulpi». |
| `ui.command_alias` | `""` | Назва команди, що запускає GitPoulpi з терміналу, наприклад `gp` (Налаштування > Лаунчер, `gitpoulpi alias create`). Порожньо: немає. Лише літери, цифри, `-`, `_` і `.`. Це лише ім'я, яке використовує кнопка **Створити псевдонім команди**; доки ви його не створите, нічого не існує. |
| `ui.command_alias_add` | `""` | Назва другої команди, наприклад `gpa`, що виконує `gitpoulpi --add`: вона відкриває поточну папку новою вкладкою вже запущеного GitPoulpi (Налаштування > Лаунчер, `gitpoulpi alias create gpa --add`). Порожньо: немає. Ті самі правила імені; створюється разом із `ui.command_alias` кнопкою **Створити**. |
| `ui.launcher_build` | `"current"` | Лише в режимі розробника (див. `general.dev_mode`; лише тоді показується в Налаштування > Лаунчер, інакше ігнорується). `"current"`: ярлики й псевдонім команди запускають збірку, яка їх створила. `"newest"`: вони запускають найновішу збірку з `target/dist` і `target/release` клонованого репозиторію, вибрану під час кожного клацання, і запуск будь-якої з них ніколи їх не переписує. Для настільної програми `"newest"` вибирає між `desktop/target/dist` і `desktop/target/release`, ніколи не термінальну збірку. |

**Пошук аватарів**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Порядок пошуку: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Хост GitLab опитується лише через підключений профіль. |

**Типові значення Mermaid** (`log --format mermaid`; «Копіювати як Mermaid gitGraph» у Log запам'ятовує вибір із вікна)

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Деталізація «Копіювати як Mermaid gitGraph» у Log: `structure`, `refs`, `subjects`, `full` (запам'ятовується з вікна; типове значення `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Напрямок цього графа: `lr` (зліва направо) або `tb` (зверху вниз). |
| `ui.mermaid_fence` | `false` | Огорнути скопійований скрипт Mermaid у блок коду `mermaid`. |
| `ui.mermaid_subject_width` | `40` | Заголовки commit'ів обрізаються до цієї кількості символів в id Mermaid (`subjects`, `full`). |

## `[editor]`

| Ключ | Типово | Значення та дія |
|---|---|---|
| `editor.tab_size` | `4` | Стовпців на позицію табуляції, від 1 до 8 (редактор і diff). |
| `editor.eol` | `"auto"` | Кінець рядка, який записує вбудований редактор: `auto` (зберегти кінець рядка файлу), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Кольори мови в редакторі. |
| `editor.line_numbers` | `true` | Номери рядків у редакторі та diff. |
| `editor.follow_selection` | `true` | Поки редактор відкрито, вибір іншого файлу в правій панелі відкриває його й у редакторі, попередньо запропонувавши зберегти незбережені зміни. Файл, який не можна редагувати, відкривається у звичайному вигляді; файл commit'а виводить з редактора до свого diff. |

## `[git]`, `[credentials]`, `[ssh]`

| Ключ | Типово | Значення та дія |
|---|---|---|
| `git.pull_mode` | `"merge"` | Що робить Pull (кнопка, `Ctrl+G p`, `Git: Pull`): `merge` (fast-forward, коли можливо), `ff_only`, `rebase`. Завжди явно передається git. Старе `fetch_all` читається як `merge`. |
| `git.push_behavior` | `"direct"` | `direct` надсилає на типовий remote; `ask` спершу показує меню remote'ів. |
| `git.push_group_preflight` | `true` | Перед push гілки на кілька remote перевіряє кожну ціль заздалегідь (`ls-remote`, плюс fetch цього remote, лише коли він відрізняється), щоб проблему на пізнішому remote знайти до першого push. |
| `git.commit_graph_maintenance` | `true` | Підтримує актуальним файл commit-graph git (`objects/info/commit-graph`, єдиний файл, який читає й libgit2) кожного відкритого репозиторію: демон записує його через `git commit-graph write --reachable --changed-paths`, коли його немає або в ньому немає вершини якоїсь гілки (нові commit'и, fetch), за кілька секунд після запиту до репозиторію, з низьким пріоритетом, по одному запису за раз і ніколи поверх блокування іншого записувача. Враховує `core.commitGraph = false`. `false`: GitPoulpi ніколи його не пише. Типово ввімкнено, бо git сам типово підтримує цей файл (`gc.writeCommitGraph`), а це кеш, а не налаштування: у вашій конфігурації нічого не змінюється. Застосовується одразу. |
| `git.merge_fast_forward` | `"never"` | Що робить merge, який ви запускаєте (меню гілки, перетягування, палітра, `gitpoulpi merge`), коли гілку можна перемотати fast-forward: `never` завжди створює merge-commit (`--no-ff`), `allowed` робить fast-forward, коли можливо (типова поведінка git, діє `merge.ff`), `only` робить fast-forward або відмовляє. Власний вибір репозиторію (Налаштування > Опції merge, `merge_fast_forward` у його `repo-state.toml`) має перевагу; прапорці CLI `--ff`, `--no-ff` і `--ff-only` мають перевагу над обома. Діє одразу. |
| `git.default_encoding` | `"utf-8"` | Кодування для тексту, що **не** є коректним UTF-8 (вміст файлів, blame, diff, повідомлення commit'ів без заголовка `encoding`): будь-яка мітка WHATWG (`windows-1252`, `shift_jis`, ...). Лише для показу; staging ніколи не перекодовує. Репозиторій може його перевизначити. |
| `git.lfs_enabled` | `true` | Показувати Git LFS і керувати ним. Репозиторій може це перевизначити. Див. [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Перед pull або push репозиторію, що використовує LFS, встановлювати його фільтри LFS / хук pre-push (`git lfs install --local`, лише цей репозиторій), якщо їх немає. Див. [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Не використовуються*: `core.autocrlf` / `core.eol` репозиторію - це власні налаштування git, їх редагують у Налаштування > Git і кодування (або `gitpoulpi repo-config`). Те саме стосується `core.fsmonitor` і `core.untrackedCache` (перемикачі цієї сторінки записують `true` або видаляють ключ). |
| `credentials.https_mode` | `"credential_helper"` | Автентифікація HTTPS для fetch, pull, push, clone: `credential_helper` (git), `prompt` (ігнорувати помічників; git питає в терміналі, тож у фоновому демоні це не спрацює), `none` (лише публічні remote'и). Старі значення `encrypted_file` читаються як `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Тип, який створює *Згенерувати пару ключів*: `ed25519`, `rsa` (4096 біт), `ecdsa` (NIST P-256); файл називається `gitpoulpi_<type>`. Сам SSH завжди використовує ваш ssh-agent і конфіг ssh. |
| `ssh.private_key_path`, `ssh.public_key_path` | не задано | Записуються *Згенерувати пару ключів*. Коли задано `ssh.private_key_path`, fetch, pull, push і clone запускають git із `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` робить те саме (ssh вибирає відповідний ключ агента), коли приватний шлях порожній. `GIT_SSH_COMMAND`/`GIT_SSH` у середовищі або `core.sshCommand` у конфігу git (прив'язка до репозиторію, `gitpoulpi ssh-command set --key`) мають перевагу. Читається перед кожною передачею, тож зміни діють уже наступного разу. |

## `[git_backend]` (яка реалізація виконує роботу git)

Налаштування > **Бекенд git**. Застосовується одразу: демон читає ці ключі з
кожним запитом, тож зміна діє з наступної операції без перезапуску (прапорець
`--backend`, з яким запущено демон, і далі переважає для основного бекенду).

```toml
[git_backend]
main = "system-git"           # немає: general.default_backend, інакше libgit2

[git_backend.operations]
status = "libgit2"            # немає або "inherit": основний бекенд
```

| Ключ | Типово | Значення й дія |
|---|---|---|
| `git_backend.main` | не задано (libgit2) | `libgit2` (усередині процесу, для більшості читань без процесу; те, чого він не може зробити точно як git, він і далі передає програмі `git`), `system-git` (встановлений `git`) або `wsl` (git у дистрибутиві WSL, лише Windows, див. [Git у WSL](#git-у-wsl)). Старі слова `git2` і `system` приймаються. |
| `git_backend.wsl_distro` | `""` | Дистрибутив WSL, у якому `wsl` запускає git, так, як його називає `wsl --list`; порожньо: типовий дистрибутив WSL. Власне значення репозиторію переважає. |
| `git_backend.operations.repository` | `"inherit"` | Відкриття й створення репозиторіїв (репозиторію ще немає, тож власний вибір репозиторію не діє). |
| `git_backend.operations.status` | `"inherit"` | Статус і стан rebase. libgit2 і далі використовує `git` у репозиторії LFS і поки триває rebase. |
| `git_backend.operations.log` | `"inherit"` | Log, повідомлення й статистика commit'ів, reflog, імена з mailmap. libgit2 і далі використовує `git` для журналу з фільтром за шляхом. Загальну кількість commit'ів визначає `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Diff. libgit2 і далі використовує `git` для diff робочого дерева й індексу в репозиторії LFS. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Вміст файлів, списки дерев, пошук у дереві, списки вказівників LFS. |
| `git_backend.operations.refs` | `"inherit"` | Списки гілок, tag'ів, remote, stash, worktree і підмодулів; пошук ревізій, бази merge, ahead/behind. |
| `git_backend.operations.conflicts` | `"inherit"` | Списки конфліктів і стадії, передбачення конфліктів. Коли конфлікти вже є, їх перелік і тристоронній merge файлу йдуть через `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, відкидання змін. Фрагменти й рядки, а також усе в репозиторії LFS, ідуть через `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. За наявності хуків commit'у або під час завершення merge, cherry-pick чи revert libgit2 передає commit програмі `git`. |
| `git_backend.operations.branches` | `"inherit"` | Створення, перейменування, видалення, задання upstream, fast-forward. Fast-forward поточної гілки, а також усе в репозиторії LFS, ідуть через `git`. |
| `git_backend.operations.tags` | `"inherit"` | Створення, видалення, анотування й переміщення tag'ів. |
| `git_backend.operations.reset` | `"inherit"` | Reset: libgit2 виконує лише `soft`; `mixed` і `hard` завжди йдуть через `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword і amend. |
| `git_backend.operations.config` | `"inherit"` | git-конфігурація репозиторію, його команда SSH, URL remote (remote без URL іде через `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Знімки історії скасування; сама історія скасування спершу пробує libgit2, хай що вибрано. |

Кожен ключ `git_backend.operations.*` вище приймає `inherit`, `libgit2`, `system-git` або `wsl` (лише Windows).

Родини, які виконує лише програма git, приймають `inherit`, `system-git` або `wsl` (лише Windows); `libgit2` приймається, але за них ніколи не відповідає. `inherit` бере основний бекенд, якщо він є програмою git (`system-git` або `wsl`), інакше `system-git`.

| Ключ | Типово | Що охоплює |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, перевірки віддалених репозиторіїв і віддалені ref. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, витягнута гілка відстеження, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick і revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktree. |
| `git_backend.operations.submodules` | `"inherit"` | Підмодулі. |
| `git_backend.operations.rewrite` | `"inherit"` | Переписування історії, розділення commit'у, правки mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Файли патчів, `git am`, скасування hunk'ів. |
| `git_backend.operations.file_history` | `"inherit"` | Історія файлу. |
| `git_backend.operations.patch_ids` | `"inherit"` | Еквівалентність за patch-id (`git cherry`). Patch-id у libgit2 - не той, який порівнює git. |
| `git_backend.operations.remotes` | `"inherit"` | Додавання, перейменування та видалення віддалених репозиторіїв. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Розв'язання конфліктів. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Правки ignore, атрибутів і кінців рядків, видалення файлів. |
| `git_backend.operations.recovery` | `"inherit"` | Перервані операції, блокування індексу, втрачені commit'и. |

`gitpoulpi config set` відхиляє `wsl` поза Windows; файл, який його називає (синхронізований з комп'ютера на Windows), усе одно завантажується, а там цю роботу виконує системний git. Параметр `--backend` знає лише `git2` і `system`.

Репозиторій перевизначає їх у своєму `repo-state.toml` (`[preferences.git_backend]`,
та сама структура). Від найсильнішого: вибір репозиторію для операції, `main`
репозиторію, глобальний вибір для операції, глобальний `main`.

### Git у WSL

`wsl` запускає git усередині дистрибутива Linux у підсистемі Windows для Linux. Потрібні WSL, дистрибутив і в ньому git 2.34 або новіший; інакше кожна надіслана туди операція завершується помилкою з повідомленням, чого бракує, а Налаштування цього вибору не пропонують. GitPoulpi запускає один `wsl.exe` на дистрибутив для всіх своїх команд git (запуск `wsl.exe` коштує значно більше за більшість команд git), у якому працює невеликий помічник, що копіюється під час першого використання до `~/.cache/gitpoulpi/` дистрибутива. Працюють дистрибутиви і WSL 1, і WSL 2: GitPoulpi спілкується лише з `wsl.exe`. Для репозиторію на диску Windows для git зазвичай швидший WSL 1 (він читає диск напряму, а WSL 2 іде через шар спільного доступу до файлів); для репозиторію у власній файловій системі дистрибутива швидший WSL 2.

| Тема | Що відбувається |
|---|---|
| Шляхи | Шляхи Windows перетворюються на шляхи WSL і назад: `C:\x` це `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (або `\\wsl$\...`) це `/x` у цьому дистрибутиві. Репозиторій в іншому дистрибутиві або на мережевому ресурсі недоступний. |
| Кінці рядків | Git для Windows зазвичай задає `core.autocrlf` у власній конфігурації, яку Git у WSL не читає. Для робочого дерева на диску Windows GitPoulpi передає Git у WSL windows-значення `core.autocrlf` і `core.eol` як його системну конфігурацію, щоб обидва бачили ті самі файли; ваш `~/.gitconfig` у WSL і конфігурація самого репозиторію, як і раніше, переважають. |
| Режими файлів | На диску Windows файли виглядають для Linux виконуваними; репозиторії, створені Git для Windows, мають `core.filemode = false`, якого дотримується Git у WSL. Репозиторій, створений Git у WSL на диску Windows, отримує ту саму відповідь від самого git. |
| Одна сторона на репозиторій | Git для Windows і Git у WSL записують в індекс різні відомості про файли, тому після оновлення одним інший заново читає кожен файл. Тримайте репозиторій на одній стороні: Налаштування та журнал попереджають, коли операції з індексом репозиторію розділені між двома. |
| Віддалені репозиторії та конфігурація | Значення, записані в конфігурацію репозиторію, зберігають своє написання, щоб інструменти Windows могли їх і далі використовувати: віддалений репозиторій, доданий як `C:\x\repo.git`, таким і лишається, а Git у WSL досягає його через переписування URL, яке GitPoulpi передає йому для кожної мережевої команди (форма Git LFS `file:///C:/...` теж). Інші значення конфігурації зі шляхами Windows (помічник облікових даних або команда хука, ключ підпису, `lfs.url`) не перекладаються. |
| Оновлення індексу | Перед командами, які довіряють відомостям про файли в індексі без перевірки (`reset`, `read-tree`, `sparse-checkout`), GitPoulpi оновлює індекс для Git у WSL, щоб відомості, записані Git для Windows, не змусили його відхилити файл як змінений. |
| Worktree | Worktree, створений Git у WSL, записує у свій файл `.git` шляхи Linux, за якими інструменти Windows не можуть іти (і навпаки). |
| Reftable | Репозиторій у форматі reftable потребує в дистрибутиві git 2.45 або новішого. |
| Облікові дані | Git у WSL використовує помічник облікових даних зі своєї власної конфігурації. Щоб спільно використовувати Диспетчер облікових даних Git для Windows, задайте у WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. Власний вхід репозиторію, заданий у GitPoulpi, і далі застосовується, шляхи до програм перекладаються. |
| SSH | Власні `ssh`, ключі та агент дистрибутива. Файл ключа на диску Windows ssh там зазвичай відхиляє (його права виглядають надто відкритими). |
| Хуки, LFS, підпис | Хуки виконуються в Linux (з інструментами Linux); Git LFS потребує `git-lfs`, встановленого в дистрибутиві; підпис використовує `gpg` або ssh дистрибутива. |

## `[[integrations]]` (хостинги й трекери issues)

Записується через Налаштування > Інтеграції або `gitpoulpi hosting integrations add`.
Кожен вид має клієнт (лише персональні токени, без OAuth).

```toml
[[integrations]]
id = "corp"                         # what --id takes; the token is stored under integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # the API root is derived from it
token_ref = "integration:corp"      # a reference, never the token
name = "Corp GitLab"                # optional display name
account = "me@example.com"          # optional, see below
enabled = true                      # false: ignored for host matching
```

Власний сервер може працювати через звичайний http: `url = "http://localhost:3000"`
зберігається так, як введено (схема й порт потрапляють у кожен запит, а remote на
цьому хості відповідає профілю). Токен, надісланий через звичайний http,
передається без шифрування, тож використовуйте http лише в локальній або
довіреній мережі.

`kind` також приймає `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` і `gerrit`
(Gitea і Forgejo мають один клієнт; профіль Forgejo типово має `https://codeberg.org`). Jira,
Trello, Linear, YouTrack і Redmine - лише трекери issues; Gerrit - лише для рев'ю (його зміни - це
pull requests, issues у ньому немає). Bitbucket Cloud трекера issues не має.

`account` - це несекретна ідентичність поряд із токеном, порожня й пропущена для
більшості видів: e-mail облікового запису Atlassian для `jira_cloud` і `bitbucket`
(порожній обліковий запис Bitbucket означає токен доступу робочого простору або
репозиторію, що надсилається як Bearer), ключ API для `trello`, ім'я користувача для `gerrit` (токен - це його пароль HTTP,
що надсилається як базова автентифікація HTTP). Єдиним секретом
залишається сам токен. Для `azure_devops` `url` має вигляд
`https://dev.azure.com/<organization>`; URL `https://<organization>.visualstudio.com`
читається як та сама організація. Для `azure_devops_server` це корінь колекції,
наприклад `https://tfs.example.com/tfs/DefaultCollection`.

`user` (підключений обліковий запис) і `ssh` (вибір ключа профілем) записуються
за вас. Токен береться з `GITPOULPI_TOKEN_<ID>` (id великими літерами, небуквено-цифрові
символи замінено на `_`), інакше зі збереженого токена, інакше від вашого помічника облікових даних
для цього хоста, коли його використовує лише один профіль (лише профілі GitHub і GitLab:
інші види помічника облікових даних не читають). Подробиці: [Інтеграції з хостингами
та трекерами issues](hosting-integration.md). Стара таблиця `[[hosting]]` *не використовується*.

Для `local_markdown` (папка нотаток Markdown як джерело issues) `url` - це
папка, відносна до кожного репозиторію або абсолютна, а токена немає. Її
необов'язкова таблиця `[integrations.local]` задає `statuses` (порядок колонок дошки,
типово `todo`, `doing`, `done`), `done_status` (типово `done`),
`reference_prefix` (`LOC` показує `LOC-12`) і `me` (що означає «призначені мені»).
Див. [Локальні issues і Obsidian](local-issues.md).

### `git_https` (використовувати цей обліковий запис для git через HTTPS)

Необов'язковий ключ профілю code-host, типово `false` (і відсутній):

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull і push remote з https:// на gitlab.example.com входять із цим токеном
```

Коли ввімкнено, кожен репозиторій з remote `https://` на хості профілю використовує
токен профілю для git замість системного помічника облікових даних (без вікна Git
Credential Manager). Пріоритет, від найвищого: власне налаштування HTTPS у `repo-auth`
репозиторію, потім цей типовий вибір, потім системні помічники.
`gitpoulpi repo-auth show` називає чинне джерело (`https_source`:
`repository`, `integration_default` або `system`, і `https_source_text`, наприклад
`integration default: gitlab`). Діють ті самі відмови, що й для явного
`repo-auth set --https integration:<id>`: токен надсилається лише на власний хост
профілю, лише через `https`, а профіль, який вимкнено, якому не довіряють або в якого
немає токена, відмовляє в передачі замість переходу на облікові дані машини.
Репозиторій, чиї remote є ssh, на іншому хості чи на звичайному `http`, це не зачіпає.
Лише один профіль на хост може мати його ввімкненим: увімкнення для другого відхиляється
(вручну відредагований файл із двома читається як перший за порядком у файлі, а
`repo-auth show` попереджає). Задайте його через
`gitpoulpi hosting integrations git-https <id> --enabled on|off` або в
Налаштування > Інтеграції (прапорець підключеного профілю). Репозиторій, який
має ще й remote на іншому хості, має зберігати явне налаштування `repo-auth`:
за типового вибору той інший хост не отримує від цього профілю жодних облікових даних і
жодного запиту.

### `[integrations.radar]` (списки на рівні облікового запису)

Необов'язкова таблиця профілю code-host (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; не Bitbucket Cloud). Відсутня
означає, що кожен ключ вимкнено. Записується командою `gitpoulpi hosting integrations radar`; читається
`gitpoulpi hosting radar` і Radar, а змінюється в Налаштування > Інтеграції (блок Radar підключеного профілю).

```toml
[integrations.radar]
review_requests = true    # requests waiting for my review, every repository
open_requests = false     # every open request of my namespaces
include_drafts = false    # keep draft requests in these lists
assigned_issues = true    # open issues assigned to me, every repository
namespaces = ["acme", "orbit/products"]  # one entry per line in Settings; empty = no limit
namespaces_regex = false  # true: each entry is a regular expression over the full repository path
review_mode = "ask"       # ask | clone | api
```

| Ключ | Типово | Значення |
|---|---|---|
| `review_requests` | `false` | Відкриті запити, що просять вашого рев'ю, незалежно від того, клоновано репозиторій чи ні |
| `open_requests` | `false` | Усі відкриті запити вашого власного простору імен і кожної організації чи групи, до якої ви належите (або з `namespaces`), ніколи не «усе, що бачить токен» |
| `include_drafts` | `false` | Запити-чернетки пропускаються в цих списках, якщо це не ввімкнено |
| `assigned_issues` | `false` | Відкриті issues, призначені вам, у всіх репозиторіях |
| `namespaces` | `[]` | Які репозиторії залишає кожен список (запити на рев'ю, призначені issues, відкриті запити); порожньо означає без обмеження, і тоді `open_requests` шукає ваш власний простір імен плюс усі членства (GitHub: шукається не більше 12, GitLab: 10 груп і 10 власних проєктів, Gitea, Forgejo і Gerrit: 10). Запис збігається з повним шляхом репозиторію (`group/sub/project`, Azure DevOps `Project/repo`, Bitbucket Data Center `KEY/repo`), коли дорівнює йому або є префіксом шляху, що закінчується на `/`: `orbit` залишає `orbit/products/x`, але не `orbitx/y`; регістр ігнорується. Налаштування показують один запис на рядок; старіший файл може містити один рядок через кому (`"orbit, formation"`), який усе ще завантажується й зберігається назад як список |
| `namespaces_regex` | `false` | Читати кожен запис `namespaces` як регулярний вираз, що зіставляється з повним шляхом репозиторію так, як ви його пишете (тож `^orbit/(products\|infra)/` прив'язується до початку; без `^` чи `$` він збігається будь-де в шляху; додайте `(?i)`, щоб ігнорувати регістр). `open_requests` тоді шукає ваші членства, а вирази фільтрують рядки. Некоректний вираз показується під полем у Налаштуваннях і не зберігається; у файлі, відредагованому вручну, він залишає списки порожніми з приміткою |
| `review_mode` | `"ask"` | Що робить рев'ю запиту, чий репозиторій не клоновано: `ask`, `clone` (клонувати, потім рев'ю) або `api` (рев'ю через API хостингу) |

Відповіді кешуються для кожного профілю в `radar-account.json` поруч із
`config.toml` на п'ять хвилин; файл є кешем, його можна безпечно видалити.

### Сховище довіри (не в `config.toml`)

Чому довіряють кожній інтеграції та профілю ШІ з ключем API (її адреса, id
облікового запису, закріплений ключ сертифіката, чи дозволено звичайний http),
лежить у `trust.toml` у приватній папці даних лише для користувача
(`<data>/private/trust.toml`: `%APPDATA%\GitPoulpi\private\` у Windows,
`~/.local/share/gitpoulpi/private/` у Linux). Його навмисно не включено до
`config.toml`: той, хто може редагувати конфігурацію, не повинен мати змоги
розширити довіру, редагуючи її. Змінюйте його через
`gitpoulpi hosting integrations trust` і `gitpoulpi ai trust` (див.
[перевірку безпеки](hosting-integration.md#перевірка-безпеки)); файл переписує
GitPoulpi, а не вручну.

## `[mcp]` (що дозволено ШІ-агентам)

| Ключ | Типово | Значення та дія |
|---|---|---|
| `mcp.allow_mutations` | `false` | Вимкнено: інструменти MCP, що щось змінюють, відхиляються; читання, `ui_*` і пропозиції працюють далі. `true` дозволяє агентам змінювати репозиторій. |
| `mcp.mutation_allowlist` | `[]` | Непорожньо: змінювати щось можуть лише інструменти з цими назвами (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: відхиляти інструменти `ui_*`, що рухають ваше вікно (не `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (вікно показує чип, який ви підтверджуєте), `auto` (застосовується, якщо ви не зайняті), `off`. `--ui-control` у команді сервера перевизначає це для окремого агента. Стосується й `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Дозволити `ui_propose_*` / `gitpoulpi ui propose`: попередньо заповнені діалоги, які ви підтверджуєте самі. |
| `mcp.allow_history_purge` | `false` | Лише в `config.toml` (рядка в Налаштуваннях немає). `true` показує агентам інструмент `rewrite_purge` (йому все одно потрібен `allow_mutations`). Вимкнено - агент не бачить інструмента взагалі: очищення остаточно видаляє стару історію переписування, її скасування та її reflog. CLI і TUI цей прапорець не обмежує. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (і його псевдонім `gitpoulpi-mcp`) відмовляються запускатися з повідомленням, що називає цей ключ. Налаштування > Агенти й MCP > *Сервер MCP*. Зчитується, коли агент запускає сервер. |
| `mcp.bind` | `"127.0.0.1:8808"` | Адреса, на якій слухає `--http`, коли ви її не вказали (`--http ADDR` / `--bind` мають перевагу). Лише loopback, якщо не задано `--allow-remote`. Порожнє значення або старе `"stdio"` означає типове. Налаштування > Агенти й MCP > *Порт сервера MCP* змінює порт і зберігає хост. |
| `mcp.http_auth` | `true` | `--http` відповідає лише на запит із `Authorization: Bearer <token>` (токен із `gitpoulpi mcp token`). `false` прибирає перевірку; тоді сервер попереджає в stderr, а `--allow-remote` відхиляється. Налаштування > Агенти й MCP > *HTTP-автентифікація*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (сертифікат, створений один раз у приватній папці даних, його відбиток SHA-256 виводиться при запуску) або `files` (`tls_cert` і `tls_key`). З увімкненим TLS сервер сам завершує TLS, і звичайного слухача немає. Налаштування > Агенти й MCP > *TLS*. |
| `mcp.tls_cert` | `""` | Ланцюжок сертифікатів PEM, що використовується з `tls = "files"`. |
| `mcp.tls_key` | `""` | Приватний ключ PEM, що використовується з `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Ви стверджуєте, що тунель або зворотний проксі перед точкою доступу несе шифрування. Це не можна перевірити зсередини сервера, тож `--allow-remote` без TLS потребує цього параметра. Ділянка між проксі та сервером передається відкритим текстом у тій мережі. Налаштування > Агенти й MCP > *За тунелем або зворотним проксі*. |
| `mcp.allow_sensitive_staging` | `false` | Лише в `config.toml`. Вимкнено: інструменти stage MCP не пропонують `allow_sensitive`, а додавання, що внесло б позначений файл (див. `[privacy]`), відхиляється з повідомленням, що каже агентові спитати вас. Увімкнено: агент може передати `allow_sensitive`. CLI і TUI цим не обмежені: вони питають вас. |

`allow_mutations`, `mutation_allowlist` і `allow_ui` обмежують лише сервер MCP;
CLI - це ваша власна оболонка, і вони її не обмежують. Див. [MCP та
агенти](mcp-and-agents.md#дозволи).

## `[ai]` (вбудований ШІ, типово вимкнений)

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ai.enabled` | `false` | Перемикач. Вимкнено: ніде не показується нічого, пов'язаного з ШІ, і нічого не надсилається. |
| `ai.default_profile` | `"default"` | Ідентифікатор профілю, який використовують дії, що жодного не називають. |
| `ai.global_instructions` | `""` | Текст, що додається до запиту кожної дії. Може містити `${repo}`, `${uilang}`, ... (див. [ШІ > Змінні запиту](ai.md#змінні-запиту)); те саме для інструкцій окремої дії та репозиторію. |
| `ai.actions.<action>.profile` | `""` | Профіль для однієї дії; порожньо = типовий. Дії: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Робочий простір (`workspaces.toml`, `[workspace.ai_instructions]` і `[workspace.ai_overrides.<action>]`) і репозиторій можуть доповнювати чи замінювати ці інструкції: див. [ШІ](ai.md#інструкції). |
| `ai.actions.<action>.instructions` | `""` | Текст, що додається лише для цієї дії. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` або `no`: чи працює локальний агент чернетки рев'ю коду всередині репозиторію для цього запуску, перекриваючи `workdir` профілю ШІ. Репозиторій може задати власне значення (`gitpoulpi ai review-context --repo`). Див. [ШІ > Контекст рев'ю](ai.md#контекст-ревю). |
| `ai.review.include_claude_md` | `true` | Передати чернетці рев'ю коду `CLAUDE.md` репозиторію (корінь, прочитаний у гілці, на яку націлено запит; обрізається на 200 КБ). |
| `ai.review.include_agents_md` | `true` | Те саме для `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Ще один файл для чернетки рев'ю коду: шлях відносно кореня репозиторію, абсолютний шлях або посилання на файл хостингу коду (читається через відповідний профіль інтеграції, інакше анонімно). Усі файли разом обрізаються на 200 КБ. |
| `ai.privacy.redact_secrets` | `true` | Замінювати кожен секрет, який розпізнає сканер, у запиті (токен, блок приватного ключа, пароль в URL, значення `password = ...`, що схоже на випадкове) на `[REDACTED:<rule>]` перед надсиланням. Налаштування > ШІ показує червоне попередження, поки це вимкнено. |
| `ai.privacy.exclude_sensitive_files` | `true` | Виключати з надісланого diff кожного файлу, що збігається з `privacy.sensitive_patterns`. Локальний агент, що працює в папці репозиторію, усе одно може сам читати файли: див. [ШІ > Приватність](ai.md#приватність). |
| `ai.limits.conflict_bytes` | `40000` | Найбільша кількість байтів одного конфлікту merge (його блоки основи, поточного й вхідного боку разом), коли «Запропонувати вирішення» його надсилає. Понад це GitPoulpi не завершується помилкою, а попереджає й пропонує *Все одно надіслати* (лише цей запит), *Відкрити налаштування* та *Скасувати*; конфлікт ніколи не обрізається. Ліміт - власний запобіжник GitPoulpi, а не моделі: збільште його, якщо ваша модель має запас. Тримається між 1000 і 50000000; задається в Налаштування > ШІ > Ліміти. Інші ліміти нижче працюють так само й усі в тій групі. |
| `ai.limits.diff_bytes` | `200000` | Найбільша кількість байтів diff, яку може нести повідомлення для commit'у, пояснення, назва stash, опис pull request, план commit'ів чи розділення commit'у, а також увесь diff код-рев'ю. Понад це нічого не обрізається мовчки: у TUI *Понад ліміт ШІ* пропонує *Надіслати все* (лише цей запит, нічого не обрізано), *Надіслати обрізане* (кінець випадає, як і раніше), *Відкрити налаштування* та *Скасувати*; CLI та MCP обрізають і повідомляють про це в `truncated` (`--send-all` надсилає все). Тримається між 1000 і 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Найбільша кількість байтів diff одного файлу в код-рев'ю. Понад це те саме запитання й ті самі дві відповіді; *Надіслати обрізане* скорочує цей файл із помітною приміткою. Той самий діапазон. |
| `ai.limits.review_text_bytes` | `200000` | Найбільша кількість байтів опису рецензованого pull request. Понад це *Надіслати обрізане* обрізає опис із приміткою `[text cut]`. Той самий діапазон. |
| `ai.limits.review_threads_bytes` | `200000` | Найбільша кількість байтів списку коментарів рев'ю, що вже існують (він дається, щоб модель їх не повторювала). Понад це *Надіслати обрізане* обрізає список. Той самий діапазон. |
| `ai.limits.review_context_file_bytes` | `200000` | Найбільша кількість байтів одного файлу контексту проєкту (`CLAUDE.md`, `AGENTS.md`, додатковий файл), який отримує код-рев'ю. Понад це *Надіслати обрізане* скорочує файл із приміткою. Той самий діапазон. |
| `ai.limits.review_context_bytes` | `200000` | Найбільша кількість байтів усіх файлів контексту разом. Понад це *Надіслати обрізане* скорочує файл, що перетинає межу, і випускає наступні за ним. Той самий діапазон. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Найбільша кількість байтів усього, що чернетка відповіді (чи опису issue) отримує, окрім вашого власного тексту: елемент і його бесіда. Понад це найстаріші коментарі пропускаються першими, а обрізання повідомляється в `truncated`. Той самий діапазон, що й в інших байтових лімітів. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Найбільша кількість байтів одного файлу репозиторію, який отримує чернетка відповіді. Використовується, коли ШІ читає репозиторій. Той самий діапазон. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Найбільша кількість байтів карти репозиторію, яку отримує чернетка відповіді. Використовується, коли ШІ читає репозиторій. Той самий діапазон. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Найбільша кількість збігів пошуку, що зберігається на один пошуковий термін чернетки відповіді. Використовується, коли ШІ читає репозиторій. Тримається між 1 і 200. |
| `ai.limits.hosting_reply_terms` | `8` | Найбільша кількість пошукових термінів, які чернетка відповіді шукає. Використовується, коли ШІ читає репозиторій. Тримається між 1 і 50. |
| `ai.limits.<limit>_enabled` | `true` | Чи діє ліміт з тією самою назвою, по ключу на кожен ліміт вище (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): позначка просто перед його числом у Налаштування > ШІ > Ліміти. `false` означає: для цього входу ліміту немає, його надсилають повністю, без запитань, і нічого не позначається як обрізане (CLI та MCP теж). Число лишається у файлі, тож `true` повертає той самий ліміт. Без ключа діє `true`. |
| `ai.hosting_reply.base_prompt` | `""` | Базовий промпт двох дій написання (`hosting_reply`, `issue_body`). Порожньо використовує вбудований; текст тут замінює його, а рівні інструкцій усе одно йдуть після нього. Змінюється в Налаштування > ШІ > Відповіді на хостингу. |
| `ai.hosting_reply.read_repository` | `false` | Чи починається «Дати ШІ читати репозиторій» позначеним. Типово вимкнено: репозиторій читається, лише коли ви позначите це для конкретного випадку. Тоді локальний агент або профіль API читає його так, як описано в [розділі про ШІ](ai.md#доступ-до-репозиторію). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Зберігати сесію локального агента між двома відповідями, коли його оболонка це підтримує. Діє, коли ШІ дозволено читати репозиторій. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Як довго використовується повторно контекст репозиторію, зібраний для відповіді. Тримається між 1 і 1440. Діє, коли ШІ дозволено читати репозиторій. |
| `ai.sent_preview.<action>` | `true` | Один ключ на дію (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): показувати «Що надсилається» перед надсиланням запиту. «Більше не показувати для ...» у діалозі записує `false`; Налаштування > ШІ > *Показувати, що надсилається, перед...* вмикає їх назад. `rewrite_script` і `rewrite_rules` приймаються, але нічого не змінюють: діалоги переписування історії завжди показують власну панель. `worktree_name` теж приймається, але нічого не змінює: воно надсилає лише те, що ви ввели в діалозі створення worktree, і назви локальних гілок. |

Власна таблиця репозиторію `[preferences.ai_review]` (у його `repo-state.toml` або запис репозиторію, який не клоновано, у
`remote-reviews.toml`) приймає ті самі ключі, усі необов'язкові, плюс `no_extra_file = true`: жодного додаткового файлу
для цього репозиторію, що б не казав `ai.review.extra_file`. Не задані ключ, не заданий `extra_file` і відсутній
`no_extra_file` успадковують глобальне значення; задання `extra_file` файлом очищає перемикач, і навпаки.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # empty = the kind's default
base_url = ""           # empty = the kind's default (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # where the API key is stored; never the key
command = ""            # local_agent only: the exact program ("claude", an alias, a wrapper, a path)
harness = ""            # local_agent only: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; empty = inferred from `command`
args = []               # local_agent only, e.g. ["-p", "--model", "haiku"]
run_mode = "headless"   # local_agent only: headless (default) | terminal (the agent's interactive screen in a virtual terminal)
terminal_args = []      # local_agent only: the arguments of the terminal mode (args keeps the headless set)
workdir = "default"     # local_agent only: default | dedicated | repository (default = dedicated folder in terminal mode, GitPoulpi's folder in headless mode)
timeout_secs = 0        # local_agent only: seconds before the agent is stopped; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # local_agent only, optional: variables set for that process only
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = one of GitPoulpi's own variables
```

`harness` вибирає підказки, які пропонує Налаштування > ШІ (аргументи без інтерфейсу,
опції, прапорець і список моделей, змінні середовища) незалежно від `command`;
обидва ключі пропускаються у файлі, коли порожні. Значення змінних середовища
ніколи не потрапляють до журналу, а в Налаштуваннях приховуються, якщо схожі на секрети.

Налаштування > ШІ пропонує пресети для `harness`/`command`/`args`/`env` (поширені
CLI агентів з їхніми прапорцями без інтерфейсу, прапорцем моделі та корисними змінними
середовища) і для `kind`/`base_url`/`model` (хмарні та локальні HTTP-провайдери); див.
[ШІ > Налаштування ШІ](ai.md#налаштування-ші).

Профіль із назвою *Default* створюється, коли профілів немає. Старі файли
`[[ai.presets]]` / `[ai.defaults]` мігруються під час завантаження й зберігаються в
`[[ai.legacy_presets]]`. Решта: [Допомога ШІ](ai.md).

## `[repos]`, `[session]`

| Ключ | Типово | Значення та дія |
|---|---|---|
| `repos.clone_root` | `""` | Де починається діалог Clone; порожньо = `%USERPROFILE%\source\repos` або `~/src`. |
| `repos.clone_start_source` | `"last"` | Джерело, з якого відкривається діалог Clone: `last` (типово, або порожньо) = те, яке він показував під час останнього закриття, `url` = завжди «Клонувати за URL», або id профілю інтеграції (`id` у його записі `[[integrations]]`). Профіль, якого вже немає, вимкнений або не підключений, замінюється на «Клонувати за URL». Саме останнє джерело - це стан, його зберігає `clone-source.toml` у папці конфігурації, а не цей файл. |
| `repos.browse_root` | `""` | Де відкривається Browse; порожньо = остання вибрана папка, потім домашня. |
| `repos.show_hidden` | `false` | Вибір папки показує приховані папки (`Alt+H` перемикає й зберігає це). |
| `repos.show_siblings` | `false` | Ліве дерево вибору папки показує також інші папки кожного відкритого рівня, як справжню ієрархію (`Alt+S` перемикає й зберігає це). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Де GitPoulpi зберігає те, що пам'ятає про один репозиторій (фільтри refs, стан згортання, особисте перевизначення робочого процесу, кеш хостингу): `in_git_dir` = `<git dir>/gitpoulpi` (спільне для всіх worktree, ніколи не видно в `git status`), `in_worktree` = `<repo>/.gitpoulpi` (єдине місце, де команда може закомітити `workflow.toml`), `user_data` = `<папка даних ОС>/repos/<name>-<id>` (`%APPDATA%\GitPoulpi\data` у Windows, `$XDG_DATA_HOME/gitpoulpi` у Linux, `~/Library/Application Support/GitPoulpi` у macOS). Старе значення `".gitpoulpi"` і далі означає `in_worktree`. Зміна нічого не переносить назад: дані зі старої `<repo>/.gitpoulpi` переміщуються в обране місце, коли вони вперше знадобляться. |

## `[log]` (журнал застосунку)

Те, що показує вкладка «Застосунок» Журналу активності й що цитує «Копіювати діагностику». Подробиці: [Коли щось не вдається](troubleshooting.md#коли-щось-не-вдається).

| Ключ | Типово | Значення та дія |
|---|---|---|
| `log.level` | `"info"` | Найдокладніший із записуваних рядків: `error`, `warn`, `info`, `debug` або `trace`. Поле рівня в Журналі активності змінює його (і зберігає тут). |
| `log.retention_days` | `7` | Скільки днів зберігаються файли журналу, враховуючи сьогоднішній: від 1 до 3650, тобто десять років (більше чи менше значення обрізається). Це завжди кількість днів, в якій би одиниці її не показували Налаштування. Старіші файли видаляються під час запуску GitPoulpi. Файл за день також обмежує `log.max_file_mb`, тож найгірший випадок - приблизно `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | Одиниця, в якій Налаштування показують `log.retention_days`: `days`, `weeks`, `months`, `years` або `auto`. Лише для показу, на строк зберігання файлів це не впливає. Тиждень - це 7 днів, місяць - 30 днів (не календарний, тож це те саме число днів, коли б його не застосували), рік - 365 днів. `auto` і конфіг, записаний до появи цього ключа, вибирають найбільшу одиницю, що ділить дні націло (14 днів читається як «2 тижні», 45 днів - «45 днів»). Одиниця, що не ділить дні (`retention_days = 10` з `weeks`), ігнорується, і показуються дні. Налаштування пишуть обидва ключі; старіший GitPoulpi ігнорує одиницю й усе одно читає дні. |
| `log.max_file_mb` | `5` | Файл за день за такого розміру ротується в одну резервну копію `.old`, тож день ніколи не займає більше ніж удвічі більше місця. |
| `log.max_file_unit` | `"auto"` | Одиниця, в якій Налаштування показують розмір: `mib`, `gib` (1024 МіБ) або `auto`. Лише для показу: розмір завжди дорівнює `max_file_mb` МіБ, від 1 до 1024. |
| `log.timings` | `true` | Вкладка «Операції git» Журналу активності показує, скільки тривала кожна операція (`Push - 123 ms`: відкриття репозиторію, оновлення, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). Тривалість вимірює вікно, від запиту до відповіді демона, тож вона містить шлях IPC туди й назад. Вимкнено: тривалості та записи про успішні операції сховано. Збої завжди перелічено. |
| `log.extended` | `false` | «Розширене ведення журналу»: вкладка «Операції git» перелічує також фонові операції (періодичне оновлення, що опитує статус, auto-fetch) з їхньою тривалістю. У журнал застосунку вони завжди пишуться на рівні `debug`. |
| `log.git_timings` | `false` | «Показувати час git у журналі активності»: кожен виклик git з вікна показано з бекендом, що його виконав (`git2`: libgit2, за яким стоїть системний git для того, чого libgit2 не робить; `system`: системний git; `wsl`: git у WSL), з кожним процесом git і git, що його виконав (`system git` або `wsl`), його аргументами й тривалістю, часом у процесі, операцією, до якої він належить, і шляхом туди й назад. Кожен виклик - рядок журналу застосунку (вкладка «Застосунок» Журналу активності); вкладка «Операції git» отримує по запису на дію (її виклики) і по запису на оновлення після дії (час від відповіді на дію до перемальовування, розбитий на очікування, читання й малювання, а потім кожне читання). Тривалість процесу рахується до запуску наступного, тож охоплює читання його виводу. Застосовується одразу. |
| `log.commit_count` | `"system-git"` | Як рядок стану дізнається загальну кількість для «завантажено / всього». `"system-git"` запускає `git rev-list --count` (один процес, на звичайному комп'ютері найшвидше: git читає файл commit-graph). `"libgit2"` рахує всередині процесу через libgit2 і нічого не запускає: оберіть його там, де запуск процесу повільний; на 50 000 commit'ів це займає близько 200 мс у фоні замість 12 мс, але жоден процес не запускається. `"off"` ніколи не рахує: рядок показує лише завантажені commit'и. Застосовується одразу. Підрахунок із фільтром за шляхом завжди йде через системний git. |
| `log.use_mailmap` | `true` | Показувати кожного автора так, як його називає `.mailmap` репозиторію (і `mailmap.file`), у Log, blame та історії файлу: демон запитує в git `%aN`/`%aE` (системний бекенд) або сам застосовує ті самі файли (бекенд libgit2), тож відповідь однакова. Збережені commit'и не змінюються, і нічого не переписується. Пошук у Log за автором збігається з іменами в тому вигляді, як їх показано. Діє одразу; Log перечитує протягом свого 2-секундного опитування. |

Файли називаються `gitpoulpi-YYYY-MM-DD.log` і лежать у папці стану ОС (`~/.local/state/gitpoulpi/logs` у Linux; `<cache>\logs` у Windows і macOS; `<config>/cache/logs` за `GITPOULPI_CONFIG_DIR`). Токени, паролі та заголовки `Authorization` маскуються, перш ніж щось записується.

## `[search]` (пошук у робочому просторі)

Те, що переглядає `gitpoulpi search` (і його інструмент MCP). Подробиці: [Робочі простори та пошук у CLI](cli-reference.md#робочі-простори-та-пошук).

| Ключ | Типово | Значення та дія |
|---|---|---|
| `search.commit_limit` | `200000` | Скільки commit'ів (найновіші першими, по всіх гілках, віддалених гілках і tag'ах) індекс пошуку тримає в пам'яті для кожного репозиторію: близько 100 байтів плюс повідомлення на кожен. Довшу історію обрізають на цьому місці, і відповідь каже, що вона `partial`. `0` вимикає пошук commit'ів (гілки, tag'и, stash'і та worktrees усе одно шукаються). Читається наживо: наступний пошук підкоряється зміні. |

## `[rewrite]` (переписування історії)

Що захищають `gitpoulpi rewrite` і майстерня переписування історії. Подробиці: [Переписування історії](history-rewrite.md).

| Ключ | Типово | Значення й дія |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Гілки (назви або шаблони, де `*` збігається з будь-яким текстом), які переписування не чіпає, коли їх уже надіслано, якщо запуск не перелічує їх (`--include-protected BRANCH`; `--include-all-protected` для push; прапорець для кожної гілки в майстерні). Додаються до баз, які `workflow.toml` репозиторію позначає як `protected`. Push переписування пропускає їх так само. Це власний запобіжник GitPoulpi: чи прийме force push, усе одно вирішує захист гілок хоста. Читається наживо: наступний перегляд враховує зміну. |
| `rewrite.external_scripts` | `["shell"]` | Які мови зовнішніх скриптів може використовувати правило «Скрипт»: будь-які з `"shell"` (bash або sh; pwsh чи powershell для скриптів PowerShell), `"python"`, `"lua"` (встановлена Lua; вбудована Lua завжди ввімкнена й запису не потребує). **Зовнішній скрипт не працює в пісочниці: він виконується з вашими правами.** Мова, якої немає в списку, у майстерні сіра, а CLI, MCP і демон відмовляють (`scripts_disabled`). Навіть коли мову вказано, зовнішній скрипт із репозиторію чи спільного рецепта запускається лише після того, як ви йому довірили (`gitpoulpi rewrite script trust FILE` або питання в майстерні); довіра прив'язана до хешу вмісту скрипту, тож змінений скрипт питає знову. Щоб ввімкнути Python, відредагуйте `config.toml` (список не можна задати через `config set`): `[rewrite]`, далі `external_scripts = ["shell", "python"]`. Читається наживо. |
| `rewrite.script_timeout_ms` | `5000` | Скільки часу зовнішній скрипт має на відповідь для одного commit'у. Після тайм-ауту вбивається все дерево процесів, і переписування завершується помилкою (`script_failed` із назвою commit'у); нічого не пересунуто. `0` читається як типове значення. Читається наживо. |
| `rewrite.script_timeout_unit` | `"auto"` | Одиниця, в якій Налаштування показують ліміт часу: `milliseconds`, `seconds` або `auto`. Лише для показу: ліміт завжди дорівнює `script_timeout_ms` мілісекунд. Налаштування приймають від 1 до 600000 (десять хвилин); `0` і далі читається як типове значення. Читається наживо. |
| `rewrite.script_total_timeout_s` | `3600` | Скільки загалом може тривати один прохід зовнішнього скрипту. `0` читається як типове значення. Читається наживо. |
| `rewrite.script_total_timeout_unit` | `"auto"` | Одиниця, в якій Налаштування показують ліміт часу: `seconds`, `minutes`, `hours` або `auto`. Лише для показу: ліміт завжди дорівнює `script_total_timeout_s` секунд. Налаштування приймають від 1 до 86400 (доба); `0` і далі читається як типове значення. Читається наживо. |

## `[updates]` (пошук новішого випуску)

Що робить чип версії в рядку заголовка щодо новіших випусків. Подробиці: [Оновлення](updates.md).

| Ключ | Типово | Значення та дія |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` раз на день у фоні питає GitHub, чи є новіший випуск, і перетворює чип версії на `vX.Y.Z available`. `"auto"` ще й сам завантажує та готує оновлення, якщо цю збірку встановлено з архіву випуску (перед перезапуском усе одно питає); для будь-якої іншої збірки поводиться як `"notify"`. `"off"` не робить жодного запиту. Застосовується одразу. |
| `updates.channel` | `"stable"` | `"stable"` враховує лише повні випуски; `"prerelease"` пропонує й кандидати до випуску (`-rc.1`). Застосовується одразу. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | `owner/name` на github.com, випуски якого перевіряються. Поки цей репозиторій приватний, GitHub відповідає 404, якщо для github.com не збережено токена (Налаштування > Інтеграції); без нього перевірка тихо не вдається й пише один рядок у журнал застосунку. |

Адміністратор може задати `mode`, `channel` (як `release_channel`) і `repo`, а також кілька інших параметрів оновлення, у загальномашинному файлі політики чи в реєстрі Windows. Ключ, який задає політика, перемагає `config.toml` і показується в Налаштуваннях як **Задано вашим адміністратором**. `mode` у політиці - це стеля: можна вибрати нижче значення, ніколи вище. Див. [Корпоративне розповсюдження](enterprise-distribution.md#файл-політики-і-реєстр).

## `[privacy]` (чутливі файли)

| Ключ | Типово | Значення та дія |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Шаблони шляхів у стилі gitignore. Шаблон без `/` збігається з іменем файлу на будь-якій глибині, із `/` - з усім шляхом (початковий `/` прив'язує його до кореня); `*` і `?` лишаються в межах однієї папки, `**` перетинає папки; `!` знову дозволяє те, що збіглося з попереднім шаблоном, і перемагає останній збіг; регістр ігнорується. Використовується охоронцем додавання в індекс і `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Додавання файлу, що збігається з шаблоном або вміст якого містить розпізнаний секрет, спершу питає (TUI), відхиляється без `--allow-sensitive` (CLI) або якщо `mcp.allow_sensitive_staging` не дозволяє агентові передати `allow_sensitive` (MCP). Текстові файли до 1 МіБ кожен і до 32 МіБ разом читаються; двійкові файли зіставляються лише за іменем. Див. [Staging і commit'и](staging-and-committing.md#чутливі-файли). |

## `[conflict_prevention]` (списки базових гілок)

Які гілки завчасне виявлення конфліктів може вважати базою поточної гілки, задає список шаблонів (див. [Вирішення конфліктів merge](merge-conflicts.md#запобігання-конфліктам)). Списки можна називати й ділити між репозиторіями; редагує їх Налаштування > Запобігання конфліктам.

| Ключ | Типово | Значення й дія |
|---|---|---|
| `conflict_prevention.default_list` | `""` | Назва списку, який використовує репозиторій без власного списку. Порожня назва або назва, якої немає серед списків, означає вбудований `**` (кожна гілка). Читається знову під час кожної перевірки, тож зміна діє на відкриті репозиторії без перезапуску. |
| `conflict_prevention.lists` | немає | Іменовані списки, по одній таблиці: `[conflict_prevention.lists.release]` з `patterns = ["origin/release/**", "!origin/release/old"]`. Порожній `patterns` дозволяє кожну гілку. Редагування списку діє на кожен репозиторій, що йде за ним. |

Який список використовує репозиторій, записано в його `repo-state.toml` (нижче). Пріоритет: власні шаблони репозиторію, потім іменований список, за яким він іде, потім `default_list`, потім `**`.

## `[installation]` (один запис на кожен GitPoulpi на цьому комп'ютері)

Кілька інсталяцій можуть ділити один `config.toml` (пакет, dev-копія, збірка cargo, розпакований архів). Кожну визначає її папка (16-значний шістнадцятковий id), а власний вигляд і назви вона зберігає в `[installation.settings.<id>]`, тож колір чи псевдоніми однієї інсталяції ніколи не змінюють іншу. Доки ви не оберете основну інсталяцію, її немає; основна володіє простими назвами лаунчерів `GitPoulpi` і спільними ключами `ui.logo_color`, `ui.command_alias` та `ui.command_alias_add`, які читають старіші збірки. Записується самим GitPoulpi (і `set_installation_in_file`), а не через `config set`.

| Ключ | Типово | Значення та дія |
|---|---|---|
| `installation.primary` | немає | id основної інсталяції. Немає: основної немає. |
| `installation.settings.<id>` | немає | Одна таблиця на інсталяцію: `path` (її папка, оновлюється при переміщенні), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (довідково), `name` (назва лаунчера, `GitPoulpi (<label>)`, фіксується при першому запуску), `desktop_name` (назва лаунчера настільної програми; порожньо: `GitPoulpi Desktop`, з номером `GitPoulpi Desktop 2`, якщо її вже має інша інсталяція, обчислюється й ніколи не зберігається), `name_with_version` (типово вимкнено; увімкнене додає `<major>.<minor>` до назви, `GitPoulpi Desktop 1.5` для настільної програми), `logo_color` (колір восьминога термінального інтерфейсу), `desktop_logo_color` (колір восьминога настільної програми, вибирається в її вікні «Про програму» або в її налаштуваннях; порожньо: збігається з `logo_color`, доки колір термінала не зміниться вперше, потім лишається своїм: вибір в одній програмі ніколи не перефарбовує іншу), `command_alias`, `command_alias_add`, `folder_menu_submenu` (порожньо: пункт меню папок лежить у корені), `env` (порожньо: власний id; інсталяції з однаковою назвою ділять демони, сесії та історію скасувань), `mcp_bind` (порожньо: `mcp.bind`). Порожнє значення повертається до `ui.*` для основної інсталяції, інакше до типового значення її виду (dev-копія носить `sun`). |

## `[[sequences]]`

Іменовані послідовності дій: список команд палітри, що виконуються одна за одною
(наприклад «Backup»: stage усього, повідомлення від ШІ, commit,
push). Одна таблиця на послідовність, її кроки - `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # slug: його ключ у [keybindings.sequence] і назва в CLI
name = "Backup"                  # ваш текст, ніколи не перекладається
description = "Stage, commit with an AI message, push"   # необов'язково
scope = "installation"           # installation (типово) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # id інсталяції; задається зі scope = "installation"

[[sequences.steps]]
run = "stage_all"                # id команди палітри

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # шаблон: ${branch} ${date} (yyyy-mm-dd) ${time} (hh-mm) ${n} (перше вільне число)
open_tab = true
```

| Ключ | Значення |
|---|---|
| `scope` | `installation`: бачить лише інсталяція, чий id - `owner`. `machine`: кожна інсталяція, що ділить цей `config.toml`. `repo`: зберігається в репозиторії в `.gitpoulpi/sequences.toml` (та сама форма `[[sequences]]`), видима лише там і лише після того, як ви довіряєте цьому файлу, бо закомічений файл - це чужі команди. |
| `steps[].run` | id команди палітри, назва в snake_case, що показана в `[keybindings.palette]`. Приймається лише фіксований список дозволених: staging, commit, stash push, нова гілка / tag, fetch, pull, push (і варіанти push-to-all, pull-all, push-tags), команди повідомлення від ШІ та композера commit'ів, створення worktree, відкриття вкладки чи терміналу та force push with lease. Руйнівні команди (discard, reset, видалення, видалення worktree, stash drop, переписування історії, вихід, Налаштування) та інші послідовності не можуть бути кроками. Крок, якого ця версія не знає, зберігається у файлі й повідомляється. |
| `steps[].pause` | `default`: крок зупиняється на своєму звичному діалозі, коли потребує введення. `always`: зупинитися перед ним і спитати, чи продовжувати. `never`: ніколи не зупинятися; тоді крок потребує опцій, про які спитав би його діалог (`name` для нової гілки чи worktree). Force push with lease не може бути `never`. |
| `steps[].options` | Відповіді для кроку: `name` (нова гілка, tag, worktree), `branch` (worktree із вибраної гілки), `open_tab` (відкрити новий worktree у вкладці), `message` (commit), `label` (запис «Відкрити в»), `profile` (профіль агента). |
| щонайбільше 32 кроки | Послідовність має від 1 до 32 кроків. |

Невідомі ключі послідовності чи кроку зберігаються, коли GitPoulpi переписує
файл. Дубльовані id серед видимих вам послідовностей повідомляються. Прив'яжіть її через
`[keybindings.sequence] <id> = "<chord>"`, наприклад
`backup = "Ctrl+G b"`.
