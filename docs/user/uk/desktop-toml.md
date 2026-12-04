[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · **Українська** · [简体中文](../zh-CN/desktop-toml.md)

# Довідник `desktop.toml`

Усі ключі `desktop.toml`, їхні типові значення та призначення: налаштування інтерфейсу [GitPoulpi Desktop](../desktop.md). Де лежить файл і як обирається значення: [Довідник конфігурації](config-reference.md). Спільні налаштування - у [`config.toml`](config-toml.md); термінальний UI зберігає власну копію налаштувань інтерфейсу в [`tui.toml`](tui-toml.md).

Цей файл записує лише настільне вікно. Без нього вікно запускається з вбудованими типовими значеннями: файл ніколи не копіюється з `tui.toml`. У CLI ключі мають вигляд `desktop.ui.<ключ>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` показує файл як `desktop_file`, а змінна `GITPOULPI_DESKTOP_UI_<КЛЮЧ>` підміняє ключ на один запуск. Зміна, зроблена ззовні (у текстовому редакторі, через CLI), застосовується протягом секунди.

У таблицях **Перезапуск** означає, що значення читається під час запуску; уся
решта застосовується одразу (або під час наступного оновлення, fetch чи закриття
Налаштувань).

## `[ui]` у `desktop.toml`

Ці ключі мають ті самі назви, значення й зміст, що й у `tui.toml`, і ті самі типові значення, крім `ui.avatars`. Кожен інтерфейс має власне значення.

**Журнал і граф**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.theme` | `"system"` | Колірна тема: вбудований slug (`gitpoulpi theme list` показує всі), slug файлу з `<config>/themes/` або `system` (GitPoulpi Dark чи Light залежно від оформлення системи, яке відстежується наживо). Див. [Теми](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Палітра доріжок: `theme` (брати з теми) або назва будь-якої палітри доріжок. |
| `ui.graph_lane_background` | `"off"` | `off` або `row_tint` (ледь помітна смуга кольору доріжки за графом плюс планка на її краю). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (лише з `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` і `right` малюють стовпець. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: де стоять кнопки вздовж панелі інструментів. |
| `ui.toolbar_pr_pinned` | `true` | Кнопку pull request закріплено в кінці панелі інструментів; `false` дає їй стояти в загальному ряду кнопок. |
| `ui.statusbar_position` | `"bottom"` | `top` (над вкладками репозиторіїв) або `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` або `left` (стовпець біля лівого краю). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: діалог, який ви перемістили чи розмір якого змінили, зберігає своє місце до закриття GitPoulpi (типово), на диску до наступного запуску або взагалі не зберігає. |
| `ui.graph_show_stashes` | `true` | Рядок на кожен stash у Log. |
| `ui.ref_connector` | `true` | Тонка лінія від мітки ref до його commit'у. |
| `ui.column_resize` | `"line"` | Як захоплюється межа стовпця в Log, у Radar і в стовпці commit'ів: `line` (лінія позначає межу на всю висоту, і перетягування будь-де вздовж неї змінює ширину) або `header` (перетягування лише за заголовок). |
| `ui.ref_tree` | `true` | Групувати гілки й tag'и за `/` у папки на бічній панелі Refs. |
| `ui.tree_folders_first` | `true` | У деревоподібному вигляді панелей файлів папка показує вкладені папки перед файлами; `false` зберігає звичайний порядок шляхів. |
| `ui.graph_ghost_ref` | `true` | Стовпець Ref у Log показує бліду мітку з гілкою, до якої належить commit під вказівником, якщо цей commit не має власного ref. |
| `ui.reveal_on_ref_click` | `true` | Одинарне клацання по ref на панелі Refs прокручує Log до його commit'у й підсвічує рядок; вибір не зсувається. |
| `ui.log_wip_counts_in_message` | `true` | Лічильники змін WIP у повідомленні WIP, поки стовпець Зміни приховано. |
| `ui.log_columns_layout` | `"fit"` | `fit`: кожен видимий стовпець уміщується в панель, підлаштовується лише `message`. `scroll`: стовпці зберігають ширину, а таблиця прокручується вбік, коли вона ширша за панель. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | порожньо | Показані стовпці Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) і їхній порядок, записуються, коли ви ховаєте чи перетягуєте стовпець. `message` сховати не можна. Їхня ширина - у [`ui.column_widths_px`](#стовпці-log-і-стовпець-commitів). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | порожньо | Частини [стовпця commit'ів](interface-tour.md#стовпець-commitів) поруч із diff, окремо від частин Log: показані частини за назвою (порожньо: доріжки, повідомлення, автор і дата) і їхній порядок. `message` сховати не можна. Їхня ширина - у [`ui.commit_column_widths_px`](#стовпці-log-і-стовпець-commitів). |
| `ui.sidebar_sections_hidden` | порожньо | Розділи лівої панелі, які ви сховали (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). Типове значення для репозиторію без власного вибору. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (кожен репозиторій має власний вибір) або `global` (усі репозиторії показують `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | Мова інтерфейсу: `auto` (мова системи, інакше англійська), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Наживо.** `GITPOULPI_LANG` і `--lang` мають пріоритет. |
| `ui.translate_git_terms` | `false` | `true`: git-терміни обраної мови замість англійських слів. **Наживо.** |
| `ui.git_terms_english` | `false` | Лише ja, ko і zh-CN: англійські git-терміни замість їхньої транскрипції. Не діє, поки `ui.translate_git_terms` має значення `true`. **Наживо.** |

**Аватари** (їх увімкнення надсилає хеш SHA-256 адрес пошти авторів до Gravatar і
запитує підключений обліковий запис GitHub/GitLab)

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (у кружечку commit'у на графі), `author` (у стовпці Автор), `off`. У настільній версії типово `graph`, у термінальному UI `off`. Старий `ui.show_avatars` (`true`) читається як `author`, поки `ui.avatars` немає. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (генерується локально) або `initials`. |

**Показ diff і редактора**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` або `split`. |
| `ui.diff_hunks_only` | `true` | `false` показує весь файл зі змінами на своїх місцях. |
| `ui.diff_show_whitespace` | `true` | Показувати зміни, що стосуються лише пробільних символів. |
| `ui.diff_word_wrap` | `false` | Переносити довгі рядки diff. |
| `ui.diff_intraline` | `true` | Виділяти змінені слова зміненого рядка насиченішим тлом. |
| `ui.minimap` | `false` | Мінімапа поруч зі смугою прокручування diff і редактора. |
| `ui.input_color` | `"theme"` | Тло текстових полів: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Колір для `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | ШІ-укладач commit'ів відкривається з файлами кожної пропозиції `expanded` або `collapsed`. |
| `ui.blame_side` | `"right"` | З якого боку вигляду Blame стоїть стовпець анотацій: `right` або `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request на GitHub, merge request на GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Ховає чип панелі інструментів з останнім запитом поточної гілки, щойно його закрито або злито; натомість показується тьмяний чип «+ PR». |

Перемикачі diff, які ви змінюєте всередині diff, одразу зберігаються тут.

**Дати**: `ui.date_format` (`"YYYY-MM-DD"`, стовпець дати в Blame / Історії файлу),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, стовпець Дата в Log) і
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, подробиці commit'у). Токени ті самі,
що в [`tui.toml`](tui-toml.md#ui-у-tuitoml). `ui.date_locale` (`"system"`, типово, або
`"english"`) залишає назви місяців і днів тижня англійськими за будь-якої мови.

**Агенти й вікна**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Вікно приймає `ui show` / `ui propose` від агентів. Див. [MCP та агенти](mcp-and-agents.md#показ-речей-користувачеві). |
| `ui.reuse_window` | `true` | Повторний запуск із папкою відкриває її вкладкою вже відкритого вікна й виводить це вікно на передній план. Вимкнено: кожен запуск відкриває нове вікно. |

**Зображення**

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.image_view` | `true` | Показувати двійковий файл, що є зображенням, як картинку у вигляді Diff і вигляді файлу. |
| `ui.image_view_max_mib` | `32` | Більші зображення (МіБ, від 1 до 1024) не декодуються; замість них показується інформаційна картка. |
| `ui.image_view_max_unit` | `"auto"` | Одиниця, в якій Налаштування показують межу: `mib`, `gib` або `auto`. Лише показ. |
| `ui.image_view_pixelated_from` | `"2x"` | Масштаб, починаючи з якого збільшення показує квадратні пікселі замість згладжування: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Панелі «до» і «після» мають спільний масштаб і позицію прокручування. |

**Зберігаються, але настільне вікно їх не читає**: `ui.graph_colorization` (приймається
під час завантаження, ніщо його не читає) і `ui.tab_dir_follow` (стеження за папкою
вкладки потребує оболонки навколо GitPoulpi, якої настільне вікно не має).

## Ключі лише для настільної версії

Ці ключі `[ui]` є лише в `desktop.toml`. Розміри й положення задано в логічних пікселях
(вони масштабуються разом із масштабом вікна). Значення поза діапазоном у файлі під час читання
повертається в діапазон; `gitpoulpi config set desktop.ui.<ключ>` його відхиляє.

### Рядок меню і масштаб

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `auto`: рядок меню приховано, доки не натиснуто `Alt` або `F10`. `always`: завжди видно. Налаштування > Вигляд > **Рядок меню**. |
| `ui.zoom_percent` | `100` | Масштаб усього вікна (масштаб інтерфейсу й розмір шрифту), від 50 до 300. Його змінюють `Ctrl+Plus`, `Ctrl+Minus` і `Ctrl+0`. Налаштування > Вигляд > **Масштаб (%)**. |

### Вікно й панелі

Записуються, коли ви переміщуєте, змінюєте розмір чи розгортаєте вікно або перетягуєте роздільник.

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | Розмір вікна, від 900 x 560 до 16000 x 16000. **Перезапуск.** |
| `ui.window_x`, `ui.window_y` | немає | Лівий верхній кут вікна, від -32000 до 32000. Якщо їх немає, вікно розміщує віконний менеджер. **Перезапуск.** |
| `ui.window_maximized` | `false` | Вікно відкривається розгорнутим. **Перезапуск.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Чи показано бічну панель Refs і праву панель. |
| `ui.left_pane_width` | `260` | Ширина бічної панелі Refs, від 180 до 520. |
| `ui.right_pane_width` | `380` | Ширина правої панелі, від 280 до 760. |

### Стовпці Log і стовпець commit'ів

| Ключ | Типово | Значення та дія |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Стовпець Ref у Log, від 64 до 420. |
| `ui.column_widths_px.graph_w` | `180` | Стовпець Граф, від 48 до 700. |
| `ui.column_widths_px.author_w` | `130` | Стовпець Автор, від 72 до 400. |
| `ui.column_widths_px.date_w` | `132` | Стовпець Дата, від 124 до 240. |
| `ui.column_widths_px.sha_w` | `72` | Стовпець SHA, від 72 до 160. |
| `ui.commit_column` | `"auto"` | Стовпець commit'ів поруч із виглядом diff, файлу чи blame: `auto` (показується, коли вікно достатньо широке), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Який список він показує: `file` (commit'и відкритого файлу) або `all` (усі commit'и, з графом). |
| `ui.commit_column_widths_px` | порожньо | Задана перетягуванням ширина частин стовпця commit'ів за назвою (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), від 24 до 800; пропущена частина добирається автоматично, невідома назва відкидається. |

Стовпець Повідомлення займає те, що лишають інші. `ui.column_widths_px` зберігає ширину
стовпців Log для репозиторію без власної (див. нижче).

## `[repos."<path>"]`

Що вікно запам'ятовує для кожного репозиторію, під його шляхом: `column_widths_px` (ті
самі п'ять ключів, що й [`ui.column_widths_px`](#стовпці-log-і-стовпець-commitів), з
тими самими межами), власна ширина стовпців Log цього репозиторію. Без неї репозиторій
використовує `ui.column_widths_px`. Недоступно через `gitpoulpi config get|set`.

## `[keybindings]`

Власні скорочення настільного вікна; їх редагують у вікні Налаштування > Клавіатура й миша
(вкладка **Скорочення**). Синтаксис і правила ті самі, що в `tui.toml`:
`[keybindings.<context>] <action> = "<chord>"`, список для альтернатив, `[]` знімає
призначення, а видалення рядка повертає типові значення.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Контексти, ідентифікатори дій, типові значення та конфлікти: [Скорочення клавіатури](keybindings.md#перепризначення).
