[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · **Polski** · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Opis `tui.toml`

Każdy klucz pliku `tui.toml`, jego wartość domyślna i działanie: ustawienia interfejsu terminalowego. Gdzie jest plik, jak powstaje i jak wybierana jest wartość: [Opis konfiguracji](config-reference.md). Ustawienia wspólne są w [`config.toml`](config-toml.md).

W tabelach **Restart** oznacza, że wartość jest czytana przy starcie; wszystko
inne działa od razu (lub przy następnym odświeżeniu, fetch albo zamknięciu
Ustawień).

## `[ui]` w `tui.toml`

**Log i graf**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (obraz tam, gdzie terminal potrafi go narysować, znaki gdzie indziej), `image`, `text`. **Restart.** |
| `ui.image_protocol` | `"auto"` | Jak obrazy (graf, awatary) trafiają do terminala: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = protokół Kitty w kitty, Ghostty, iTerm2 3.7.7 i nowszym oraz herdr z `kitty_graphics = true`; protokół iTerm2 w WezTerm i Rio (przezroczystość mieszana) oraz starszym iTerm2 i mintty (nieprzezroczyste tło); sixel (kolumna grafu i awatary) w Windows Terminal, foot, Tabby, Konsole, mlterm, w tmux, gdy terminal za nim obsługuje sixel, oraz w każdym terminalu, którego odpowiedzi przy starcie wymieniają sixel (xterm uruchomiony z `-ti vt340`, terminal VS Code z włączonymi obrazami); znaki w zellij, screen i nieznanych terminalach. W tmux obrazy kitty wymagają tu `kitty` oraz `allow-passthrough on` ([Multipleksery](multiplexers.md)). Tam, gdzie pseudokonsola terminala gubi lub przesuwa obrazy (WezTerm 20240203, Rio i mintty w Windows), użyj `ui.graph_renderer = "text"` ([Wybór terminala](terminals.md#windows)). **Restart.** |
| `ui.theme` | `"system"` | Motyw kolorystyczny: wbudowany slug (`gitpoulpi theme list` wylicza wszystkie), slug pliku w `<config>/themes/` albo `system` (idzie za jasnym lub ciemnym tłem terminala, wykrytym przy starcie; dawna wartość `default` znaczy to samo). `config set` odrzuca nieznane nazwy. Zob. [Motywy](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta ścieżek: `theme` (idzie za motywem) lub dowolna nazwa palety ścieżek: `gitpoulpi`, `light`, `material`, `serie` oraz palety innych motywów. |
| `ui.graph_lane_background` | `"off"` | `off` lub `row_tint` (delikatny pas koloru ścieżki za grafem oraz pasek na jego brzegu). **Aplikacja: Przełącz zabarwienie wierszy grafu** (`Ctrl+N Shift+Y`) go przełącza; **Aplikacja: Zmień motyw kolorów grafu...** (`Ctrl+N Shift+T`) wybiera `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (tylko z `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` i `right` rysują kolumnę; okno węższe niż 80 kolumn wraca do `bottom`. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: gdzie leżą przyciski wzdłuż paska (lewo, środek, prawo wiersza; góra, środek, dół kolumny). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: czy okno dialogowe, które przesunąłeś lub którego rozmiar zmieniłeś (przeciągnij pasek tytułu lub krawędzie albo `Ctrl+N m`), zachowuje swoje miejsce. Jedno ustawienie dla wszystkich okien (każde pamięta własne miejsce i rozmiar): do zamknięcia GitPoulpi (domyślnie), na dysku do następnego uruchomienia (wszystkie okna w jednym `dialog_geometry.txt` w folderze danych) albo wcale (każde okno otwiera się w domyślnym miejscu i o domyślnym rozmiarze). |
| `ui.toolbar_pr_pinned` | `true` | Przycisk pull requesta jest przypięty na końcu paska narzędzi; `false` pozwala mu płynąć razem z innymi przyciskami. |
| `ui.statusbar_position` | `"bottom"` | `top` (nad kartami repozytoriów) albo `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (ostatni wiersz okna, pod paskiem stanu) lub `left` (kolumna przy lewej krawędzi; poniżej 80 kolumn zostaje u góry). |
| `ui.graph_show_stashes` | `true` | Wiersz na każdy stash w Logu. |
| `ui.ref_connector` | `true` | Cienka linia od etykiety ref do jej commita. |
| `ui.column_resize` | `"line"` | Jak chwyta się granicę kolumny w Logu, Radarze i kolumnie commitów w widokach diffa, pliku i blame. `line`: każda granica to odstęp jednej komórki z małym znacznikiem w nagłówku; gdy wskaźnik jest na granicy, w nagłówku lub gdziekolwiek w dół tabeli, rysowana jest cienka linia akcentu na całej wysokości, a przeciągnięcie z dowolnego jej miejsca zmienia szerokość. `header`: bez odstępu i bez znacznika; pierwszy znak komórki nagłówka za granicą zapala się, a przeciągnięcie stamtąd zmienia szerokość (tylko z nagłówka). Klawisze do zmiany szerokości i wiersze palety są takie same w obu trybach. |
| `ui.ref_tree` | `true` | Grupuje gałęzie i tagi po `/` w foldery w panelu bocznym Refs (`y` przełącza). |
| `ui.tree_folders_first` | `true` | W widoku drzewa paneli plików (Zmiany, szczegóły, porównanie) folder wypisuje swoje podfoldery przed plikami; `false` zostawia zwykłą kolejność ścieżek. Lista płaska jest bez zmian (Ustawienia > Log i graf). |
| `ui.graph_ghost_ref` | `true` | Kolumna Ref w Log pokazuje wyblakłą pigułkę z nazwą gałęzi (w razie braku gałęzi zdalnej), do której należy najechany commit, gdy commit nie ma własnego refa, a kolumna ma miejsce; nigdy tagu. Usunięta gałąź jest wnioskowana z tematu merge commita, który ją scalił, i rysowana przekreślona. Najechanie na pigułkę pokazuje jej rodzaj. |
| `ui.reveal_on_ref_click` | `true` | Pojedyncze kliknięcie refu (gałęzi, tagu, gałęzi zdalnej, stasha) w panelu Refs przewija Log do jego commita i na chwilę podświetla wiersz; zaznaczenie commita się nie zmienia. |
| `ui.log_wip_counts_in_message` | `true` | Liczniki zmian WIP w opisie WIP, gdy kolumna Zmiany jest ukryta. |
| `ui.log_columns_layout` | `"fit"` | Jak Log układa swoje kolumny. `fit`: każda widoczna kolumna mieści się dokładnie w panelu i tylko `message` się rozciąga; gdy panel jest wąski, ustępują całe kolumny. `scroll`: kolumny zachowują swoje szerokości (`message` też), nic nie ustępuje, a tabela przewija się w poziomie, gdy jest szersza niż panel. |
| `ui.log_column_widths_scroll` | puste | Przestarzałe: szerokości kolumn Logu są teraz osobne dla każdego repozytorium, w jego `repo-state.toml` (`[log_columns]`, mapy `fit` i `scroll`, nazwa -> komórki; `scroll` może zawierać `message`, `fit` nigdy). Repozytorium bez zapisanych szerokości używa przestarzałych `ui.log_column_widths` / `ui.log_column_widths_scroll`, jeśli je masz, a w przeciwnym razie przy pierwszym otwarciu jest dopasowywane do swojej zawartości. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | puste | Pokazywane kolumny Logu (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) i ich kolejność, zapisywane po ukryciu lub przeciągnięciu kolumny; wspólne dla wszystkich repozytoriów. Kolumny `message` nie można ukryć. `ui.log_column_widths` jest przestarzałe (patrz wyżej). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | puste | Części [kolumny commitów](interface-tour.md#kolumna-commitów) obok diffa, osobno od części Logu: widoczne części według nazwy (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; puste oznacza tory, opis, autora i datę), ich kolejność od lewej do prawej według tych samych nazw (puste oznacza kolejność wypisaną przed chwilą; pominięta nazwa idzie za nimi w tej kolejności) oraz przeciągnięte szerokości w komórkach na część (pominięta część jest automatyczna), zapisywane po wybraniu, przesunięciu lub zmianie rozmiaru części. Części `message` nie można ukryć. Plik sesji zapisany przed tymi kluczami jest raz wczytywany do nich. |
| `ui.sidebar_sections_hidden` | puste | Sekcje panelu bocznego, które ukryłeś (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), zapisywane z menu prawego przycisku panelu lub z palety. Co najmniej jedna istniejąca sekcja zawsze pozostaje widoczna. To wartość domyślna: każde repozytorium może ukryć własne sekcje (zapisane w jego pliku stanu), a ten klucz dotyczy repozytorium bez własnego wyboru; zapisuje go *Użyj we wszystkich repozytoriach*. |
| `ui.sidebar_sections_scope` | `"repository"` | Od czego zależy wybór sekcji panelu bocznego: `repository` (każde repozytorium ma własny wybór, a `ui.sidebar_sections_hidden` jest wartością domyślną) albo `global` (każde repozytorium pokazuje `ui.sidebar_sections_hidden`, a zmiana jest zapisywana tam). Przełączanie nie traci żadnego z zestawów: wybory poszczególnych repozytoriów zostają w ich plikach stanu, gdy `global` jest włączone. Ustawienia: *Sekcje panelu bocznego*. |
| `ui.language` | `"auto"` | Język interfejsu: `auto` (ustawienia regionalne systemu, w przeciwnym razie angielski), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Na żywo.** `GITPOULPI_LANG` go nadpisuje. Język, którego nie ma w tej kompilacji, pokazuje angielski. **Aplikacja: Zmień język...** (`Ctrl+N l`) też go ustawia, z podglądem na żywo. Wyjście CLI i MCP pozostaje po angielsku. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... zostają po angielsku w każdym języku. `true`: słownictwo gita wybranego języka (polskie „schowek”, „znacznik”, „zatwierdzenie”...). **Na żywo.** |
| `ui.git_terms_english` | `false` | Tylko ja, ko i zh-CN: pokazuje angielskie słowa git (stage, unstage, staged, unstaged...) zamiast transkrypcji. Bez efektu, gdy `ui.translate_git_terms` ma wartość `true`. **Na żywo.** |
| `ui.mouse_enabled` | `true` | `false` zostawia mysz (i zaznaczanie tekstu) terminalowi. **Restart.** |
| `ui.mouse_scroll_lines` | `3` | Wierszy Logu na krok kółka, od 1 do 20. **Restart.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` prosi terminal o protokół klawiatury kitty (dzięki czemu docierają `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N`; tylko Unix, tmux nigdy nie odpowiada: zob. [Multipleksery](multiplexers.md#tmux)); `off` nigdy nie prosi. **Restart.** |

**Awatary** (domyślnie wyłączone; ich włączenie wysyła do Gravatar hasz SHA-256
e-maili autorów i odpytuje podłączone konto GitHub/GitLab)

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (w kółku commita grafu obrazkowego), `author` (w kolumnie Autor), `both` (oba: kółko commita i kolumna Autor), `off`. Dawne `ui.show_avatars` (`true`) jest nadal czytane jako `author`, dopóki brak `ui.avatars`. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generowany lokalnie) lub `initials`. W terminalu bez protokołu obrazów zawsze jest używana plakietka z inicjałami. |
| `ui.author_tooltip_avatar` | `false` | `true` pokazuje awatar autora w podpowiedzi komórki Autor w Logu (i obrazu w grafie), obok nazwy i e-maila; tam, gdzie terminal nie potrafi rysować obrazów, zamiast tego awatar zapasowy. Bez skutku, dopóki `ui.avatars` ma wartość `off`. |

**Wyświetlanie diff i edytora**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` lub `split` (`m` w diff). |
| `ui.diff_hunks_only` | `true` | `false` pokazuje cały plik ze zmianami na miejscu (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): rysuje spację jako `·`, tabulator jako `→` i koniec wiersza jako `¬`, w stonowanym kolorze, na wierszach diffu i widoku Plik. Kopia zawsze daje prawdziwy tekst. |
| `ui.diff_ignore_whitespace` | `false` | Ignoruj białe znaki (menu `⋯` paska diffu, `Shift+S`): usunięty wiersz i dodany wiersz, którym się stał, równe po usunięciu białych znaków, są pokazywane jako jeden niezmieniony wiersz, a hunk bez innej zmiany znika. Wyłączone: zmiany samych białych znaków są widoczne. |
| `ui.diff_word_wrap` | `false` | Zawija długie linie diff (`w`; Ustawienia > Diff i edytor). |
| `ui.diff_intraline` | `true` | Maluje zmienione słowa zmienionej linii mocniejszym tłem (paleta `Diff: Przełącz podświetlanie zmienionych słów`; Ustawienia > Diff i edytor). |
| `ui.minimap` | `false` | Minimapa obok paska przewijania diff i edytora (`M`). |
| `ui.text_cursor` | `"terminal"` | Gdzie pokazywana jest karetka aktywnego pola tekstowego: `terminal` ustawia tam własny kursor terminala (migająca pionowa kreska, więc ustawienia kursora terminala i okno kandydatów metody wprowadzania za nią podążają; ukryty, gdy żadne pole nie ma klawiatury, a przy wyjściu przywracany do twojego stylu kursora), `drawn` rysuje własny glif karetki GitPoulpi i zostawia kursor terminala ukryty. Na żywo. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` lub `16`: ilu kolorów używać przy rysowaniu. `auto` to truecolor, z wyjątkiem Apple Terminal (256), konsoli Linuksa (16) i terminali `*-256color` bez `COLORTERM` (256). Na żywo. Zob. [Motywy](themes.md). |
| `ui.input_color` | `"theme"` | Tło pól tekstowych: `theme` (własne motywu), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Kolor `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Kompozytor commitów AI otwiera się z plikami każdej propozycji `expanded` (rozwiniętymi) lub `collapsed` (zwiniętymi). |
| `ui.blame_side` | `"right"` | Po której stronie widoku Blame jest kolumna adnotacji (awatar, autor, wiek, podsumowanie): `right` (domyślnie) lub `left`. |
| `ui.blame_width` | `46` | Szerokość kolumny adnotacji Blame w komórkach (24 do 90). Przeciągnij jej krawędź lub naciśnij w widoku `<` / `>`; nowa szerokość zapisuje się tutaj. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request w GitHub, merge request w GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Ukrywa chip paska narzędzi z najnowszym pull requestem lub merge requestem bieżącej gałęzi, gdy tylko zostanie zamknięty lub scalony; zamiast niego pojawia się przyciemniony chip „+ PR” (rozpocznij nowy), tak jakby gałąź go nie miała. `false`: chip zawsze pokazuje najnowsze żądanie, niezależnie od jego stanu. |

Przełączniki diff zmieniane wewnątrz diff są od razu tu zapisywane i używane
przez każdy diff otwarty potem.

**Daty**: `ui.date_format` (`"YYYY-MM-DD"`, kolumna daty w Blame / Historii pliku),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, kolumna Data w Logu)
i `ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, szczegóły commita,
podpowiedź Data i *Kopiuj > Data*). Znaczniki: `YYYY` `YY` `MMMM` `MMM` `MM` `M`
`DD` `D` `dddd` `ddd` (dzień tygodnia, pełny / skrócony) `HH` `mm` `ss`; wszystko
inne jest kopiowane bez zmian. Nazwy miesięcy i dni tygodnia idą za `ui.language`,
a miesiąc zapisany po numerze dnia ma formę dopełniacza w językach, które ją mają
(rosyjski, ukraiński, polski, czeski). Ciąg `D MMMM YYYY` jest zapisywany w
japońskim, chińskim i koreańskim od roku (`2024年3月5日`). `ui.date_locale`
(`"system"`, domyślnie, lub `"english"`) zostawia nazwy po angielsku niezależnie
od języka.

**Agenci, terminale i folder karty**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Czy okno w ogóle przyjmuje od agentów `ui show` / `ui propose` (Ustawienia > Agenci i MCP > *Pozwól agentom AI sterować widokiem*). Wyłączone: żaden agent do niego nie sięga. Zob. [MCP i agenci](mcp-and-agents.md#pokazywanie-rzeczy-użytkownikowi). |
| `ui.launch` | `"off"` | Czy agent może otworzyć okno GitPoulpi, gdy żadne nie jest otwarte: `off`, ustawienie wstępne (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) lub `custom`. |
| `ui.launch_command` | `""` | Szablon `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. Dzielony na argumenty, bez powłoki. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (pasek kart oferuje *Zakończ i cd tutaj*) lub `auto` (każde zakończenie zmienia folder powłoki, a nowa karta uruchamia domyślny wpis *Otwórz w*). Zob. [Podążanie za folderem karty](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | Terminal, w którym skróty na pulpicie (Ustawienia > Uruchamianie z systemu) i ponowne uruchomienie w Windows otwierają GitPoulpi. `auto` wybiera spośród zainstalowanych (Windows: Windows Terminal, w przeciwnym razie WezTerm, Alacritty, zwykła konsola; Linux: `xdg-terminal-exec`, w przeciwnym razie pierwszy znaleziony terminal; macOS: iTerm2, Ghostty, WezTerm lub kitty, jeśli są zainstalowane, w przeciwnym razie Terminal), `default` to terminal systemu, albo id terminala, np. `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Tylko Windows: gdy plik exe zostanie uruchomiony dwukrotnym kliknięciem we własnej konsoli, GitPoulpi otwiera się ponownie w `ui.launch_terminal` i kończy działanie. Terminal uruchamiający exe bezpośrednio (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) to też własna konsola, ale nie klasyczne okno konsoli: nigdy nie jest otwierany ponownie. Wyłączone: zostaje w tej konsoli. |
| `ui.reuse_window` | `true` | Kliknięcie skrótu GitPoulpi (`gitpoulpi launch`) pokazuje okno już otwartego GitPoulpi zamiast uruchamiać kolejne. Wyłączone: każde kliknięcie uruchamia nowe okno. |

### Obrazy

| Klucz | Domyślnie | Znaczenie |
|---|---|---|
| `ui.image_view` | `true` | Pokazuje plik binarny będący obrazem (PNG, JPEG, GIF, WebP, BMP, ...) jako obraz w widoku Diff i widoku pliku. Wyłączone: zwykła informacja o pliku binarnym. |
| `ui.image_view_max_mib` | `32` | Obrazy większe niż to (MiB) nie są dekodowane; zamiast tego pokazuje się karta informacyjna. |
| `ui.image_view_max_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują limit: `mib`, `gib` (1024 MiB) albo `auto`. Tylko wyświetlanie: limit to zawsze `image_view_max_mib` MiB, od 1 do 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | W terminalu bez protokołu obrazów: `halfblock` (kolorowe znaki półbloków) lub `card` (tylko karta informacyjna). |
| `ui.image_view_pixelated_from` | `"2x"` | Powiększenie, od którego powiększanie pokazuje kwadratowe piksele zamiast wygładzania: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Panele przed i po dzielą jedno powiększenie i jedną pozycję przewijania. |

**Jeszcze nieużywane** (przyjmowane, zapisywane, ale nic ich nie czyta):
`ui.graph_colorization` (usunięte z Ustawień;
nadal przyjmowane przy wczytaniu), `ui.date_word_format` (usunięty z Ustawień;
nadal przyjmowany przy wczytaniu). Dawne `ui.diff_view_mode` jest czytane jednorazowo jako
`diff_layout` / `diff_hunks_only`.
Stary `ui.diff_show_whitespace` (oznaczający „pokazuj zmiany samych białych
znaków”) jest czytany jako `diff_ignore_whitespace = true`, gdy ma wartość
`false`, a plik sam nie ustawia `diff_ignore_whitespace`; nigdy nie włącza
symboli i nigdy nie jest przepisywany. Jego zmienna środowiskowa
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE` jest czytana tak samo.

## `[merge]`

Plik: `tui.toml`.

Edytor konfliktów merge ([Rozwiązywanie konfliktów merge](merge-conflicts.md)). Pokazuje go Ustawienia > Diff i edytor.

| Klucz | Domyślnie | Znaczenie |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | Szerokość w kolumnach obszaru edytora, od której A i B są pokazywane obok siebie (długie linie przewijają się w bok: Shift+kółko, Shift+strzałki). Węższy pokazuje jedną stronę naraz za kartami. `40` to najniższa wartość, `0` oznacza zawsze obok siebie (informacja poniżej 40 kolumn pozostaje). Edytor ukrywa panele Refs i Status, gdy jest otwarty, więc jego obszar to zwykle całe okno. |

## `[keybindings]`

Plik: `tui.toml`.

Zmienia przypisania skrótów TUI; edytuje je Ustawienia > Klawiatura i mysz.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # domyślnie Ctrl+G
nav_prefix = "Alt+n"             # domyślnie Ctrl+N
settings   = ["Ctrl+,", "F2"]    # lista = alternatywy
tab_menu   = []                  # nieprzypisane

[keybindings.git_prefix]         # klawisz naciskany po prefiksie git
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; wartość zastępuje domyślne
klawisze tej akcji, usunięcie wiersza je przywraca. Skróty: `Ctrl+Shift+N`,
`Alt+n`, `F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Błędny wpis niczego
nie blokuje: TUI go ignoruje, zachowuje domyślny i mówi o tym na pasku stanu.
`[keybindings.sequence]` przypisuje klawisze twoim [`[[sequences]]`](config-toml.md#sequences) według id.
Konteksty, identyfikatory akcji, wartości domyślne i zasady konfliktów:
[Skróty klawiszowe](keybindings.md).
