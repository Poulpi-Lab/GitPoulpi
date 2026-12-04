[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · **Polski** · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Opis `desktop.toml`

Każdy klucz pliku `desktop.toml`, jego wartość domyślna i działanie: ustawienia interfejsu [GitPoulpi Desktop](../desktop.md). Gdzie jest plik i jak wybierana jest wartość: [Opis konfiguracji](config-reference.md). Ustawienia wspólne są w [`config.toml`](config-toml.md); terminalowe UI trzyma własną kopię ustawień interfejsu w [`tui.toml`](tui-toml.md).

Ten plik zapisuje wyłącznie okno desktopowe. Bez niego okno startuje z wbudowanymi wartościami domyślnymi: plik nigdy nie jest kopiowany z `tui.toml`. W CLI klucze mają postać `desktop.ui.<klucz>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` pokazuje plik jako `desktop_file`, a zmienna `GITPOULPI_DESKTOP_UI_<KLUCZ>` nadpisuje klucz na jedno uruchomienie. Zmiana wprowadzona z zewnątrz (w edytorze tekstu, przez CLI) działa w ciągu sekundy.

W tabelach **Restart** oznacza, że wartość jest czytana przy starcie; wszystko
inne działa od razu (lub przy następnym odświeżeniu, fetch albo zamknięciu
Ustawień).

## `[ui]` w `desktop.toml`

Te klucze mają te same nazwy, wartości i znaczenie co w `tui.toml` oraz te same wartości domyślne z wyjątkiem `ui.avatars`. Każdy interfejs ma własną wartość.

**Log i graf**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.theme` | `"system"` | Motyw kolorów: wbudowany slug (`gitpoulpi theme list` wypisuje wszystkie), slug pliku w `<config>/themes/` albo `system` (GitPoulpi Dark lub Light zależnie od wyglądu systemu, śledzonego na żywo). Zobacz [Motywy](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta ścieżek: `theme` (idzie za motywem) lub dowolna nazwa palety ścieżek. |
| `ui.graph_lane_background` | `"off"` | `off` lub `row_tint` (delikatny pas koloru ścieżki za grafem oraz pasek na jego brzegu). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (tylko z `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` i `right` rysują kolumnę. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: gdzie stoją przyciski wzdłuż paska narzędzi. |
| `ui.toolbar_pr_pinned` | `true` | Przycisk pull requesta jest przypięty do końca paska narzędzi; `false` pozwala mu płynąć razem z innymi przyciskami. |
| `ui.statusbar_position` | `"bottom"` | `top` (nad kartami repozytoriów) lub `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` lub `left` (kolumna przy lewej krawędzi). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: przesunięte lub zmienione okno dialogowe zachowuje swoje miejsce do zamknięcia GitPoulpi (domyślnie), na dysku do następnego uruchomienia albo wcale. |
| `ui.graph_show_stashes` | `true` | Wiersz dla każdego stasha w Logu. |
| `ui.ref_connector` | `true` | Cienka linia od etykiety refa do jego commita. |
| `ui.column_resize` | `"line"` | Jak chwyta się granicę kolumny w Logu, w Radarze i w kolumnie commitów: `line` (linia zaznacza granicę na całej wysokości, a przeciągnięcie w dowolnym miejscu tej linii zmienia szerokość) lub `header` (przeciąganie tylko z nagłówka). |
| `ui.ref_tree` | `true` | Grupuje gałęzie i tagi według `/` w foldery na pasku bocznym Refs. |
| `ui.tree_folders_first` | `true` | W widoku drzewa paneli plików folder pokazuje podfoldery przed plikami; `false` zachowuje zwykłą kolejność ścieżek. |
| `ui.graph_ghost_ref` | `true` | Kolumna Ref w Logu pokazuje przygaszoną etykietę z gałęzią, do której należy commit pod kursorem, gdy ten commit nie ma własnego refa. |
| `ui.reveal_on_ref_click` | `true` | Pojedyncze kliknięcie refa w panelu Refs przewija Log do jego commita i podświetla wiersz; zaznaczenie się nie przesuwa. |
| `ui.log_wip_counts_in_message` | `true` | Liczniki zmian WIP w wiadomości WIP, gdy kolumna Zmiany jest ukryta. |
| `ui.log_columns_layout` | `"fit"` | `fit`: każda widoczna kolumna mieści się w panelu, a dopasowuje się tylko `message`. `scroll`: kolumny zachowują szerokość, a tabela przewija się w poziomie, gdy jest szersza niż panel. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | puste | Pokazywane kolumny Logu (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) i ich kolejność, zapisywane po ukryciu lub przeciągnięciu kolumny. `message` nie da się ukryć. Ich szerokości są w [`ui.column_widths_px`](#kolumny-logu-i-kolumna-commitów). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | puste | Części [kolumny commitów](interface-tour.md#kolumna-commitów) obok diffa, osobne od części Logu: pokazywane części według nazw (puste: ścieżki, wiadomość, autor i data) i ich kolejność. `message` nie da się ukryć. Ich szerokości są w [`ui.commit_column_widths_px`](#kolumny-logu-i-kolumna-commitów). |
| `ui.sidebar_sections_hidden` | puste | Ukryte sekcje lewego panelu (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). Wartość domyślna dla repozytorium bez własnego wyboru. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (każde repozytorium ma własny wybór) lub `global` (każde repozytorium pokazuje `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | Język interfejsu: `auto` (język systemu, w przeciwnym razie angielski), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Na żywo.** `GITPOULPI_LANG` i `--lang` mają pierwszeństwo. |
| `ui.translate_git_terms` | `false` | `true`: słownictwo gita w wybranym języku zamiast słów angielskich. **Na żywo.** |
| `ui.git_terms_english` | `false` | Tylko ja, ko i zh-CN: angielskie słowa gita zamiast ich transkrypcji. Bez efektu, dopóki `ui.translate_git_terms` ma wartość `true`. **Na żywo.** |

**Awatary** (ich włączenie wysyła skrót SHA-256 adresów e-mail autorów do Gravatara
i odpytuje połączone konto GitHub/GitLab)

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (w kółku commita na grafie), `author` (w kolumnie Autor), `off`. Domyślna wartość w wersji desktopowej to `graph`, w terminalowym UI `off`. Stare `ui.show_avatars` (`true`) jest czytane jako `author`, dopóki brakuje `ui.avatars`. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generowany lokalnie) lub `initials`. |

**Wyświetlanie diffa i edytora**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` lub `split`. |
| `ui.diff_hunks_only` | `true` | `false` pokazuje cały plik ze zmianami na miejscu. |
| `ui.diff_show_whitespace` | `true` | Pokazuje zmiany dotyczące tylko białych znaków. |
| `ui.diff_word_wrap` | `false` | Zawija długie wiersze diffa. |
| `ui.diff_intraline` | `true` | Wyróżnia zmienione słowa zmienionego wiersza mocniejszym tłem. |
| `ui.minimap` | `false` | Minimapa obok paska przewijania diffa i edytora. |
| `ui.input_color` | `"theme"` | Tło pól tekstowych: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Kolor `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Kompozytor commitów AI otwiera się z plikami każdej propozycji `expanded` lub `collapsed`. |
| `ui.blame_side` | `"right"` | Po której stronie widoku Blame jest kolumna adnotacji: `right` lub `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request na GitHubie, merge request na GitLabie), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Ukrywa chip paska narzędzi z najnowszym żądaniem bieżącej gałęzi, gdy tylko zostanie zamknięte lub scalone; zamiast niego pojawia się przyciemniony chip „+ PR”. |

Przełączniki diffa zmienione w diffie są tu od razu zapisywane.

**Daty**: `ui.date_format` (`"YYYY-MM-DD"`, kolumna daty w Blame / Historii pliku),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, kolumna Data w Logu) i
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, szczegóły commita). Tokeny są takie
same jak w [`tui.toml`](tui-toml.md#ui-w-tuitoml). `ui.date_locale` (`"system"`,
domyślnie, lub `"english"`) zostawia angielskie nazwy miesięcy i dni tygodnia
niezależnie od języka.

**Agenci i okna**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Okno przyjmuje `ui show` / `ui propose` od agentów. Zobacz [MCP i agenci](mcp-and-agents.md#pokazywanie-rzeczy-użytkownikowi). |
| `ui.reuse_window` | `true` | Drugie uruchomienie z folderem otwiera go jako kartę już otwartego okna i wysuwa to okno na pierwszy plan. Wyłączone: każde uruchomienie otwiera nowe okno. |

**Obrazy**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.image_view` | `true` | Pokazuje plik binarny będący obrazem jako obraz w widoku Diff i widoku Plik. |
| `ui.image_view_max_mib` | `32` | Większe obrazy (MiB, od 1 do 1024) nie są dekodowane; zamiast nich pojawia się karta informacyjna. |
| `ui.image_view_max_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują limit: `mib`, `gib` lub `auto`. Tylko wyświetlanie. |
| `ui.image_view_pixelated_from` | `"2x"` | Powiększenie, od którego obraz pokazuje kwadratowe piksele zamiast wygładzania: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Panele przed i po dzielą jedno powiększenie i pozycję przewijania. |

**Zachowywane, ale nieczytane przez okno desktopowe**: `ui.graph_colorization`
(akceptowany przy wczytywaniu, nic go nie czyta) i `ui.tab_dir_follow` (podążanie za
folderem karty wymaga powłoki wokół GitPoulpi, a okno desktopowe jej nie ma).

## Klucze tylko dla wersji desktopowej

Te klucze `[ui]` istnieją tylko w `desktop.toml`. Rozmiary i pozycje są w pikselach
logicznych (skalują się z powiększeniem). Wartość spoza zakresu w pliku jest przy
odczycie sprowadzana do zakresu; `gitpoulpi config set desktop.ui.<klucz>` ją odrzuca.

### Pasek menu i powiększenie

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `auto`: pasek menu jest ukryty do naciśnięcia `Alt` lub `F10`. `always`: zawsze widoczny. Ustawienia > Wygląd > **Pasek menu**. |
| `ui.zoom_percent` | `100` | Powiększenie całego okna (skala interfejsu i rozmiar czcionki), od 50 do 300. Zmieniają je `Ctrl+Plus`, `Ctrl+Minus` i `Ctrl+0`. Ustawienia > Wygląd > **Powiększenie (%)**. |

### Okno i panele

Zapisywane przy przesuwaniu, zmianie rozmiaru lub maksymalizacji okna oraz przy przeciąganiu separatora.

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | Rozmiar okna, od 900 x 560 do 16000 x 16000. **Restart.** |
| `ui.window_x`, `ui.window_y` | brak | Lewy górny róg okna, od -32000 do 32000. Bez nich okno umieszcza menedżer okien. **Restart.** |
| `ui.window_maximized` | `false` | Okno otwiera się zmaksymalizowane. **Restart.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Czy pasek boczny Refs i prawy panel są widoczne. |
| `ui.left_pane_width` | `260` | Szerokość paska bocznego Refs, od 180 do 520. |
| `ui.right_pane_width` | `380` | Szerokość prawego panelu, od 280 do 760. |

### Kolumny Logu i kolumna commitów

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Kolumna Ref w Logu, od 64 do 420. |
| `ui.column_widths_px.graph_w` | `180` | Kolumna Graf, od 48 do 700. |
| `ui.column_widths_px.author_w` | `130` | Kolumna Autor, od 72 do 400. |
| `ui.column_widths_px.date_w` | `132` | Kolumna Data, od 124 do 240. |
| `ui.column_widths_px.sha_w` | `72` | Kolumna SHA, od 72 do 160. |
| `ui.commit_column` | `"auto"` | Kolumna commitów obok widoku diffa, pliku lub blame: `auto` (widoczna, gdy okno jest wystarczająco szerokie), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Którą listę pokazuje: `file` (commity otwartego pliku) lub `all` (wszystkie commity, z grafem). |
| `ui.commit_column_widths_px` | puste | Przeciągnięte szerokości części kolumny commitów, według nazw (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), od 24 do 800; pominięta część jest automatyczna, a nieznana nazwa jest odrzucana. |

Kolumna Wiadomość zajmuje to, co zostawią pozostałe. `ui.column_widths_px` przechowuje
szerokości repozytorium, które nie ma własnych (zobacz niżej).

## `[repos."<path>"]`

To, co okno zapamiętuje dla każdego repozytorium, pod jego ścieżką: `column_widths_px`
(te same pięć kluczy co [`ui.column_widths_px`](#kolumny-logu-i-kolumna-commitów), z tymi
samymi granicami), czyli własne szerokości kolumn Logu tego repozytorium. Bez nich
repozytorium używa `ui.column_widths_px`. Niedostępne przez `gitpoulpi config get|set`.

## `[keybindings]`

Własne skróty okna desktopowego; edytuje je Ustawienia > Klawiatura i mysz (karta
**Skróty klawiszowe**). Składnia i zasady są takie same jak w `tui.toml`:
`[keybindings.<context>] <action> = "<chord>"`, lista dla alternatyw, `[]` usuwa
przypisanie, a usunięcie wiersza przywraca wartości domyślne.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Konteksty, identyfikatory akcji, wartości domyślne i konflikty: [Skróty klawiszowe](keybindings.md#zmiana-przypisań).
