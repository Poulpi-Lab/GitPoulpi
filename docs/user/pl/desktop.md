[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · **Polski** · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop to GitPoulpi we własnym natywnym oknie. Nie jest to osobny
produkt: ma te same funkcje, te same nazwy, tę samą paletę poleceń i te same
skróty co interfejs terminalowy, i rozmawia z tym samym procesem w tle danej sesji,
więc zmiana wprowadzona w oknie desktopowym, w interfejsie terminalowym, w CLI albo przez
agenta AI (MCP) od razu pojawia się w pozostałych.

Cała reszta tej dokumentacji dotyczy także okna desktopowego. Ta strona opisuje
tylko to, co jest dla niego specyficzne: jak je zdobyć, gdzie są jego
ustawienia, jakie konwencje desktopowe dodaje i których nielicznych funkcji
terminala nie ma. Tam, gdzie gest albo ekran naprawdę się różni, pozostałe
strony mają krótką notkę **Desktop** z odnośnikiem tutaj.

## Co dodaje do interfejsu terminalowego

![Okno desktopowe z repozytorium: panel boczny Refs, graf commitów i zmiany robocze z formularzem commita](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pl/desktop-main.png)

Okno zachowuje układ interfejsu terminalowego (karty, pasek narzędzi, panel boczny Refs,
Log, prawy panel, pasek stanu) i każde polecenie, a dodaje konwencje aplikacji
desktopowej:

- **Pasek menu**: Plik, Edycja, Widok, Repozytorium, Gałąź, Git, Hosting,
  Narzędzia i Pomoc. Każda pozycja jest poleceniem palety, ze skrótem po prawej;
  polecenia jednej grupy są w podmenu, które otwiera się obok. Pozycja, której
  nie da się teraz uruchomić, jest wyszarzona, a gdy zatrzymasz na niej
  wskaźnik, podaje powód. Domyślnie pasek jest ukryty, dopóki nie naciśniesz
  `Alt` lub `F10`; `Alt` + podkreślona litera otwiera menu bezpośrednio.
  **Ustawienia > Wygląd > Pasek menu** pozostawia go zawsze widocznym albo nigdy
  go nie pokazuje. Kolumna skrótów pokazuje tylko kombinacje klawiszy: polecenie
  dostępne tylko w jednym miejscu (klawisz karty zarządzania, dwuklik) nie
  pokazuje tam nic, a gdy zatrzymasz na nim wskaźnik, podaje, gdzie.
- **Powiększenie**: `Ctrl+Plus`, `Ctrl+Minus` i `Ctrl+0` (także na klawiaturze
  numerycznej) skalują tekst całego okna; menu Widok i paleta mają te same
  pozycje. **Ustawienia > Wygląd > Powiększenie (%)** ustawia je od 50 do 300.
- **Mysz wszędzie**, z systemowymi kształtami wskaźnika: dłoń nad kontrolkami,
  kursor tekstowy wszędzie tam, gdzie przeciąganie zaznacza tekst, kształty
  zmiany rozmiaru na separatorach i krawędziach kolumn. Nic nie zależy od
  obsługi przez terminal.
- **Przeciągnij i upuść**: refy na refy, pliki między listami Unstaged i Staged,
  wiersze planu rebase i list w Ustawieniach, karty tablicy między kolumnami.
  To, co przeciągasz, podąża za wskaźnikiem jako własna przygaszona kopia: ta
  sama pigułka refa, wiersz, karta lub nagłówek kolumny.
- **Okna dialogowe, które można przesuwać i zmieniać ich rozmiar**: przeciągnij
  okno dialogowe za pasek tytułu, większe zmieniaj za dowolną z czterech
  krawędzi i czterech rogów, a dwuklik na pasku tytułu przywraca oknu jego
  własny rozmiar i miejsce. Odpowiednik z klawiatury jest taki sam jak w
  interfejsie terminalowym (`Ctrl+N`, potem `m`). Zobacz
  [Przesuwanie i zmiana rozmiaru okien dialogowych](mouse-and-gestures.md#przesuwanie-i-zmiana-rozmiaru-okien-dialogowych).
- **Zaznaczanie tekstu** myszą w diffie, w opisie commita w szczegółach commita
  i w edytorze, z kopiowaniem do schowka systemowego przez `Ctrl+C` (albo `y`
  w diffie).
- **Przyciski okna na pasku tytułu**: minimalizuj, maksymalizuj i zamknij, a
  także przycisk **Paleta** tuż na lewo od Szukaj wszędzie, który otwiera paletę
  poleceń (`Ctrl+P`); rząd kart zachowuje listę kart `…`, ale nie ma przycisku
  `⌘`.
- **Własne czcionki**: czcionka interfejsu i czcionka o stałej szerokości są
  wbudowane w program, więc do ikon nie jest potrzebna ani Nerd Font, ani
  czcionka emoji. Pięć części okna (interfejs, Log, panel boczny, szczegóły,
  kod) może mieć każda własną rodzinę, rozmiar i grubość.
- **Obrazy rysowane przez okno**: graf commitów, awatary autorów i podgląd
  obrazów nie potrzebują żadnego protokołu grafiki terminala.

![Pasek menu pokazany klawiszem F10 z otwartym menu Git: każda pozycja ze skrótem, pozycje, których nie można teraz uruchomić, wyszarzone](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pl/desktop-menu-bar.png)

Zostaje to samo podejście „najpierw klawiatura”: `?` pokazuje każdy klawisz,
`Ctrl+P` znajduje każde polecenie, `Ctrl+,` otwiera Ustawienia.

![Paleta poleceń przefiltrowana na „stage”](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pl/desktop-palette.png)

## Jak je zdobyć

Każde wydanie zawiera GitPoulpi Desktop obok produktu terminalowego, z tym
samym numerem wersji: archiwum wydania dla każdego systemu (Windows x86_64,
Linux x86_64, macOS na Apple silicon i Intel), instalator Windows i MSI,
`install.sh --product desktop` dla Linuksa i macOS oraz pakiet
`gitpoulpi-desktop` dla Chocolatey, Scoop, apt i Homebrew (cask),
`GitPoulpi.GitPoulpiDesktop` dla winget i `gitpoulpi-desktop-bin` w AUR.
Tabela i kroki są w [Instalacji](installation.md#gitpoulpi-desktop). Każdy z
nich instaluje okno z własną kopią programu `gitpoulpi`, obok (nigdy w miejsce)
instalacji terminalowej, i aktualizuje się własnym kanałem, tak jak produkt
terminalowy (zobacz [Aktualizacje](updates.md)).

Potrzebujesz tego samego co interfejs terminalowy (systemowego `git` w wersji 2.34 lub
nowszej, zobacz [Czego potrzeba](installation.md#czego-potrzeba)), z wyjątkiem
terminala i czcionki Nerd Font.

### Z crates.io

Z aktualnym stabilnym toolchainem Rusta:

```
cargo install --locked gitpoulpi-desktop
```

To polecenie kompiluje program `gitpoulpi-desktop` do folderu `bin` Cargo. Nie
potrzebuje niczego obok siebie: okno samo uruchamia swój proces w tle. Programy
uruchamiające interfejs terminalowy w jego Ustawieniach szukają `gitpoulpi` w
tym samym folderze; `cargo install --locked gitpoulpi-cli` go tam umieszcza. W
Linuksie kompilacja wymaga plików deweloperskich xcb i xkbcommon (Debian i
Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
libvulkan-dev libfontconfig-dev`). Aby zaktualizować, uruchom to samo polecenie
ponownie; panel aktualizacji pokazuje je, gdy wyjdzie nowe wydanie.

### Budowanie ze źródeł

Potrzebujesz też aktualnego stabilnego toolchainu Rusta. Następnie, w klonie
repozytorium:

```
cd desktop
cargo build --release
```

Program to `desktop/target/release/gitpoulpi-desktop` (`.exe` w Windows). Z
katalogu głównego klonu `./build-desktop.sh` (Windows: `build-desktop`) robi to
samo i wypisuje jego rozmiar; `build-desktop-opti` i `build-desktop-custom`
tworzą kompilację zoptymalizowaną i własną (zobacz
[Własne kompilacje](custom-builds.md#okno-desktopowe)).
Pierwsza kompilacja buduje zestaw narzędzi interfejsu graficznego i trwa kilka
minut. Kod desktopowy ma własny obszar roboczy Cargo w `desktop/`, więc nie jest
częścią kompilacji folderu głównego. Program zbudowany ze źródeł nie aktualizuje
się sam (zobacz [Aktualizacje](updates.md)).

## Pierwsze uruchomienie

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (albo `--repo PATH`, zapis z interfejsu terminalowego) to
  repozytorium albo folder w jego wnętrzu; bez niego bieżący folder. To, która
  karta się otworzy, podlega tym samym regułom co w interfejsie terminalowym
  (ustawienia **Karta startowa** w
  [Ustawienia > Ogólne](settings.md#ogólne)).
- Jedno okno: ponowne uruchomienie wersji desktopowej, gdy jedno z jej okien
  jest otwarte (z terminala, aliasu polecenia albo skrótu), otwiera folder jako
  kartę tego okna, pokazuje kartę, jeśli folder jest już otwarty, wysuwa okno
  na wierzch i kończy działanie. Uruchomienie ze skrótu albo z folderu poza
  jakimkolwiek repozytorium tylko wysuwa okno na wierzch. **Używaj otwartego
  okna** (Ustawienia > Uruchamianie z systemu,
  [`ui.reuse_window`](desktop-toml.md#ui-w-desktoptoml), domyślnie włączone)
  wyłącza to zachowanie: każde uruchomienie otwiera wtedy własne okno.
- `-a`, `--add [PATH]` otwiera PATH (domyślnie bieżący folder) jako kartę
  otwartego okna, nawet gdy **Używaj otwartego okna** jest wyłączone; gdy żadne
  okno nie jest otwarte, uruchamia nowe z tym folderem. `--no-raise` zostawia
  okno tam, gdzie jest, `--new-window` jednorazowo otwiera osobne okno.
- `-s`, `--session NAME` dołącza do innej nazwanej sesji, tak jak `--session` w
  CLI (zobacz [Opis CLI](cli-reference.md)); z jedną z powyższych opcji używane
  jest tylko okno tej sesji.
- `--theme`, `--lane-theme` i `--lang` zastępują motyw, paletę kolorów grafu
  i język tylko na to jedno uruchomienie. `-h` wypisuje opcje, `-V` wersję;
  nieznana opcja jest odrzucana razem z listą opcji.
- `--shortcut install|remove [launcher|desktop|startmenu]` tworzy lub usuwa
  skrót okna, dokładnie tak jak **Ustawienia > Uruchamianie z systemu**, i
  kończy działanie bez otwierania okna. Korzystają z tego instalatory;
  `launcher` (domyślnie) to menu aplikacji, menu Start albo Aplikacje.
- W macOS otwarcie pakietu `GitPoulpi Desktop.app` z Findera lub z Docka
  liczy się jako uruchomienie ze skrótu (`--launcher`).

W Windows okno wysuwa się na wierzch. W Linuksie prosi środowisko graficzne o
wysunięcie go na wierzch; zależnie od środowiska okno wysuwa się na wierzch
albo jest tylko oznaczane jako wymagające uwagi. Używane są wyłącznie okna
wersji desktopowej: otwarty interfejs terminalowy nigdy nie dostaje karty.

Okno desktopowe nie potrzebuje żadnego innego programu GitPoulpi: samo
uruchamia proces w tle sesji, gdy żaden nie działa. Wersja desktopowa i
interfejs terminalowy to dwa osobne programy, każdy z własnymi procesami w tle,
więc żaden nie znajduje, nie wysuwa na wierzch ani nie zatrzymuje drugiego,
nawet gdy oba pochodzą z jednej instalacji albo z jednej kopii kodu źródłowego.
CLI `gitpoulpi` albo agent AI uruchomiony z okna desktopowego (terminal albo
agent, który ono otwiera) dołącza do sesji wersji desktopowej, więc to, co robi
agent, widać w oknie; uruchomione gdzie indziej pracują z sesjami interfejsu
terminalowego.

## Wpis w menu aplikacji

**Ustawienia > Uruchamianie z systemu** działa jak w interfejsie terminalowym (zobacz
[Ustawienia](settings.md#uruchamianie-z-systemu)), z jedną różnicą: skróty
utworzone z okna desktopowego uruchamiają okno desktopowe. **Uruchamianie:
Utwórz skrót** i **Uruchamianie: Utwórz skrót na pulpicie** zapisują własny
wpis programu desktopowego o nazwie `GitPoulpi Desktop` (`GitPoulpi Desktop (dev)`
dla programu zbudowanego z klonu źródeł, z numerem na końcu, gdy inna instalacja
ma już tę nazwę; wiersz **Nazwa programu uruchamiającego** w **Ustawienia >
Uruchamianie z systemu** zmienia ją), w menu aplikacji lub menu Start oraz na
Pulpicie. Wpis uruchamia `gitpoulpi-desktop --launcher` bezpośrednio, bez
terminala, więc dotyczy go **Karta startowa przy uruchomieniu z systemu**. Jego
pliki mają własne nazwy, więc skróty interfejsu terminalowego nigdy nie są ruszane. W
Linuksie wpis niesie klasę okna (`gitpoulpi-desktop`), więc dock grupuje okno
pod nim. Tak jak wpis interfejsu terminalowego, przy każdym uruchomieniu sam nadąża za
przeniesionym programem albo nowym kolorem ośmiornicy. Program desktopowy ma
własny kolor ośmiornicy: ustawiają go wiersz **Kolor ośmiornicy** w jego
Ustawieniach i jego okno „O programie GitPoulpi” (`desktop_logo_color`), a ani
kolor interfejsu terminalowego, ani kolor wersji desktopowej nigdy nie zmienia
drugiego.

Aliasy poleceń, wpis w PATH i pozycja **Otwórz w GitPoulpi** w menu menedżera
plików należą do samej instalacji i uruchamiają interfejs terminalowy, tak samo jak
z Ustawień interfejsu terminalowego.

## Ustawienia: jeden plik wspólny, jeden plik na interfejs

Okno desktopowe otwiera ten sam ekran Ustawień co interfejs terminalowy (te same
strony, nazwy, wyszukiwanie i pozycje palety) i zapisuje trzy pliki w tym samym
folderze konfiguracji:

| Plik | Zawiera | Zapisywany przez |
|---|---|---|
| `config.toml` | Wszystko, co wspólne: repozytoria, konta i integracje, zachowanie gita, AI, MCP, aktualizacje, instalacje, narzędzia zewnętrzne. | Oba interfejsy, CLI. |
| `tui.toml` | Ustawienia interfejsu terminalowego i jego `[keybindings]`. | Tylko interfejs terminalowy. |
| [`desktop.toml`](desktop-toml.md) | Ustawienia interfejsu okna desktopowego i jego `[keybindings]`. | Tylko okno desktopowe. |

Ustawienie interfejsu (język, motyw, kolory grafu, układ, kolumny, wyświetlanie
diffów i obrazów, daty, skróty klawiszowe...) ma więc **jedną wartość na
interfejs**: zmiana motywu w oknie desktopowym nie zmienia motywu terminalowego
UI i odwrotnie. Przypisanie każdego klucza do pliku to `KEY_HOME`
w `crates/gitpoulpi-config/src/split.rs`.

- **Pierwsze uruchomienie korzysta z wbudowanych wartości domyślnych.**
  `desktop.toml` nie jest kopiowany z `tui.toml`: bez tego pliku okno startuje
  z językiem **Auto** i motywem **System** (`DesktopUiConfig::default()`
  w `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, który bierze każdą
  wspólną wartość domyślną z `UiConfig::default()`
  w `crates/gitpoulpi-config/src/schema/ui.rs`). Jedna wartość domyślna różni
  się od interfejsu terminalowego: **Awatary autorów**
  ([`ui.avatars`](desktop-toml.md#ui-w-desktoptoml)) mają wartość **graph**
  (w interfejsie terminalowym są wyłączone). Jawna wartość w pliku wygrywa.
- **Terminal (16 colors) zostaje w interfejsie terminalowym.** Ten motyw
  (`terminal`) używa tylko 16 własnych kolorów terminala i w oknie jest
  nieczytelny: okno desktopowe go nie wyświetla, a
  `gitpoulpi config set desktop.ui.theme terminal` go odrzuca. Plik
  `desktop.toml` lub `--theme`, które nadal go wskazują, dostają domyślny motyw
  **System**; plik pozostaje bez zmian.
- **Zmiany wprowadzone gdzie indziej działają w ciągu sekundy**: w edytorze
  tekstu, przez CLI albo w innym oknie.
- **W CLI** klucze desktopowe mają postać `desktop.ui.<klucz>`:
  `gitpoulpi config set desktop.ui.theme nord` zapisuje `desktop.toml`,
  a `gitpoulpi config path` pokazuje jego ścieżkę jako `desktop_file`. Zmienna
  `GITPOULPI_DESKTOP_UI_<KLUCZ>` nadpisuje klucz na jedno uruchomienie, tak jak
  `GITPOULPI_UI_<KLUCZ>` w interfejsie terminalowym.
- **Skróty klawiszowe**: **Ustawienia > Klawiatura i mysz** edytuje tabelę
  [`[keybindings]`](desktop-toml.md#keybindings) w `desktop.toml`, z tą samą
  składnią i regułami co w interfejsie terminalowym (zobacz
  [Skróty klawiszowe](keybindings.md#zmiana-przypisań)).
- `GITPOULPI_CONFIG_DIR` kieruje okno do innego folderu konfiguracji, jak
  w każdym programie GitPoulpi.

### Ustawienia, które ma tylko okno desktopowe

- **Pasek menu** (Ustawienia > Wygląd): Zawsze widoczny, Po naciśnięciu Alt
  (domyślnie: ukryty do naciśnięcia `Alt` lub `F10`) albo Nigdy (paleta poleceń
  nadal sięga do każdego polecenia). Klucz:
  [`ui.menu_bar`](desktop-toml.md#pasek-menu-i-powiększenie).
- **Powiększenie (%)** (Ustawienia > Wygląd): powiększenie całego okna, od 50
  do 300. Klucz: [`ui.zoom_percent`](desktop-toml.md#pasek-menu-i-powiększenie).
- **Czcionki** (Ustawienia > Wygląd): rodzina, rozmiar i grubość dla każdej z
  części: interfejs, Log, panel boczny, szczegóły i kod. Klucze:
  [`ui.font_<area>_*`](desktop-toml.md#czcionki).
- **Tekst chiński, japoński i koreański**: w tych trzech językach okno rysuje
  znaki i ich interpunkcję jedną czcionką właściwego regionu, pierwszą
  zainstalowaną spośród typowych dla systemu (na przykład Microsoft YaHei,
  PingFang SC lub Noto Sans CJK SC dla chińskiego). Czcionka wybrana w sekcji
  **Czcionki** zawsze ma pierwszeństwo. Dla każdego z tych języków GitPoulpi
  proponuje też czcionkę, która na pewno dobrze go wyświetla: Noto Sans SC (8
  MB), Noto Sans JP (5 MB) lub Noto Sans KR (5 MB) z
  `raw.githubusercontent.com` (projekt Noto CJK, SIL Open Font License). Jest
  opcjonalna. Pasek nad Logiem proponuje ją jeden raz, a gdy żadna odpowiednia
  czcionka nie jest zainstalowana, zaleca; bez kliknięcia nic nie jest
  pobierane, a odpowiedź **Nie, dziękuję** jest zapamiętywana. **Szczegóły...**
  otwiera pełne objaśnienie w Ustawieniach. Po pobraniu ma pierwszeństwo przed
  czcionkami systemu. Używa jej tylko GitPoulpi: nie jest instalowana w
  systemie. W systemach Windows i macOS rysuje też łacińskie litery interfejsu,
  a kod zachowuje czcionki systemu. **Ustawienia > Wygląd > Czcionki** i
  wiersze `Czcionki:` palety poleceń pozwalają pobrać czcionkę później lub ją
  usunąć. Plik jest sprawdzany przed użyciem i przechowywany razem z licencją w
  `~/.local/share/gitpoulpi/fonts` (Linux), `%APPDATA%\GitPoulpi\data\fonts`
  (Windows) lub `~/Library/Application Support/GitPoulpi/fonts` (macOS). Na
  komputerze bez sieci umieść tam ten sam plik z [wydania Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF)
  pod jego własną nazwą (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` lub
  `NotoSansKR-Regular.otf`) i uruchom okno ponownie.
- **Odstęp między wierszami** i **Rozmiar kółek grafu** (Ustawienia > Log i
  graf): odstęp między dwoma wierszami Logu i rozmiar kółek grafu. Klucze:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#wygląd-logu).
- **Wygląd commitów merge** (Ustawienia > Log i graf): jak graf rysuje commit
  merge: Kropka z obwódką (mała kropka otoczona pierścieniem), Pełna kropka
  (domyślnie, kropka wypełniona kolorem jej linii, nieco większa od małych
  kółek) lub Awatar (obraz autora, jak na pozostałych commitach, tylko gdy
  **Awatary autorów** są ustawione na graph lub graf i autor; w przeciwnym razie pełna kropka).
  Pozostałe commity nie stosują się do tego ustawienia: o tym, czy pokazują
  obraz autora, decydują wyłącznie **Awatary autorów**. Klucz:
  [`ui.log_node_style`](desktop-toml.md#wygląd-logu).
- **Wygląd commitów** (Ustawienia > Log i graf): jak graf rysuje commit bez
  awatara, czyli wszystkie commity poza commitami merge, dopóki **Awatary
  autorów** nie są ustawione na graph ani na graf i autor: Pierścień (domyślnie,
  mały pusty pierścień), Pełna kropka (mała kropka wypełniona kolorem jej linii,
  tak szeroka jak pierścień) lub Kropka z obwódką (mała kropka otoczona
  pierścieniem). Gdy **Awatary autorów** są ustawione na graph lub graf i autor,
  commity pokazują zamiast tego obraz autora; commity merge stosują się do
  ustawienia **Wygląd commitów merge**. Klucz:
  [`ui.log_commit_style`](desktop-toml.md#wygląd-logu).

![Ustawienia > Wygląd w oknie desktopowym, z wierszami Pasek menu i Powiększenie (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pl/desktop-settings.png)

Okno zapamiętuje też, w `[ui]` pliku `desktop.toml`, to, co ustawiasz
przeciąganiem: [rozmiar i położenie okna, czy jest zmaksymalizowane oraz czy
panel boczny Refs i prawy panel są widoczne i jak są szerokie](desktop-toml.md#okno-i-panele),
[szerokości kolumn Logu i kolumnę commitów obok diffu](desktop-toml.md#kolumny-logu-i-kolumna-commitów).
Szerokości kolumn Logu można też trzymać
[osobno dla każdego repozytorium](desktop-toml.md#repospath). Wartość spoza
zakresu w pliku jest sprowadzana z powrotem do zakresu. Każdy klucz, jego
wartość domyślna i zakres: [Opis `desktop.toml`](desktop-toml.md).

### Ustawienia, których okno desktopowe nie pokazuje

Te ustawienia istnieją tylko z powodu tego, czym jest terminal, więc Ustawienia
desktopowe je pomijają (`offered_to()`
w `crates/gitpoulpi-app/src/settings/rows.rs`, na podstawie
`TERMINAL_ONLY_SETTINGS` w `crates/gitpoulpi-app/src/surface.rs` i kluczy
`KEY_HOME` należących tylko do `tui.toml`). Strona [Ustawienia](settings.md)
oznacza każde z nich *(tylko interfejs terminalowy)*.

| Strona | Ustawienia |
|---|---|
| Uruchamianie z systemu | Terminal dla skrótów, Otwórz ponownie w tym terminalu po dwukrotnym kliknięciu |
| Agenci i MCP | Otwórz okno dla agentów, Polecenie uruchomienia (custom) |
| Wygląd | Kursor tekstowy, Głębia kolorów |
| Log i graf | Renderer grafu, Protokół obrazów, Zmiana szerokości kolumn |
| Diff i edytor | Szerokość adnotacji Blame, Edytor merge: obok siebie od (kolumn) |
| Otwórz w | Podążaj za folderem aktywnej karty |
| Obrazy | Bez protokołu obrazów |
| Klawiatura i mysz | Protokół klawiatury Kitty, Mysz włączona, Linie kółka myszy |

**Zmiana szerokości kolumn** wybiera tylko sposób chwytania granicy kolumny.
Okno desktopowe też zmienia przeciąganiem szerokość kolumn Logu, Radaru i
kolumny commitów, zawsze z uchwytem **line**.

Ponieważ każdy wiersz karty **Ogólne** na stronie **Klawiatura i mysz** jest
ustawieniem terminala, okno desktopowe nie pokazuje tej karty: strona otwiera
się od razu na **Skrótach klawiszowych**. Tak samo jest z każdą kartą Ustawień
bez wierszy.

## Co zostaje w interfejsie terminalowym

Kilka poleceń ma sens tylko w terminalu i nie ma ich w oknie desktopowym, jego
menu ani palecie:

- **Przewijanie panelu w bok** (`Alt+Left` / `Alt+Right` w panelu bocznym Refs,
  szczegółach commita, zmienionych plikach i zmianach roboczych oraz **Widok:
  Przewiń panel w lewo/w prawo**): panele desktopowe skracają długie nazwy
  wielokropkiem, a ich rozmiar zmienia się przeciąganiem separatora.
- **Karta: Zakończ i cd tutaj** oraz **Podążaj za folderem aktywnej karty**:
  zostawiają twoją powłokę w folderze repozytorium, gdy GitPoulpi kończy pracę,
  a okno desktopowe nie ma wokół siebie powłoki. Zobacz
  [Podążanie za folderem aktywnej karty](following-the-tab-folder.md).
- Ustawienia terminala wymienione powyżej (głębia kolorów, protokół klawiatury,
  raportowanie myszy, protokoły obrazów i tekstowy zastępnik obrazów, kształt
  kursora tekstowego, terminal uruchamiany przez skróty).

Cała reszta, od stage'owania pojedynczych linii po warsztat przepisywania
historii, edytor merge, recenzje, Radar i pomoc AI, jest w obu.

Odmowa, która zamiast tego proponuje akcje (zob. [Proponowane akcje zamiast
odmowy](log-and-history.md#proponowane-akcje-zamiast-odmowy)), otwiera swoje
menu przy przycisku **Push**, tak jak w interfejsie terminalowym. *Utwórz tu
gałąź...* i *Wybierz inną nazwę...* pytają o nazwę w małym oknie dialogowym.

![Diff pliku spoza indeksu z przyciskami Stage hunk i Odrzuć hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pl/desktop-diff.png)

## Gesty, które się różnią

Reguły myszy z [Myszy i gestów](mouse-and-gestures.md) obowiązują, z tymi
różnicami:

- **Listy rozwijane w Ustawieniach wybierają jednym kliknięciem**: kliknięcie
  pozycji wybiera ją i zamyka listę, także w listach z polem wyszukiwania.
- **Wskaźnik zawsze zmienia kształt**: nie jest potrzebna obsługa terminala
  (kształty wskaźnika w interfejsie terminalowym zależą od terminala, zobacz
  [Kształt wskaźnika myszy](mouse-and-gestures.md#kształt-wskaźnika-myszy)).
- **Kopiowanie trafia bezpośrednio do schowka systemowego**; sekwencja schowka
  terminala (OSC 52) i jej ograniczenia przez SSH nie mają zastosowania.
- **Długie nazwy są skracane, a nie przewijane**: tam, gdzie interfejs terminalowy
  przewija panel w bok, przeciągnij separator panelu, żeby zobaczyć więcej.
- **Wpisywanie przechodzi przez systemowe wprowadzanie tekstu**, więc klawisze
  martwe i kompozycja metod wprowadzania działają w edytorze.
- **`Alt` i `F10`** pokazują pasek menu, gdy jest ukryty. Krótkie naciśnięcie
  `Alt` przekazuje klawiaturę paskowi: strzałki się po nim poruszają, `Down` lub
  `Enter` otwiera menu, a `Esc` lub kliknięcie gdzie indziej znów go ukrywa. Gdy
  pasek menu jest ustawiony na Nigdy, nic nie robią.

## Dla programistów

Jak okno desktopowe jest budowane, uruchamiane i testowane, opisuje
[`desktop/README.md`](../../../desktop/README.md); decyzja projektowa to
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
