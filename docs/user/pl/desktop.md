[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · **Polski** · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop to GitPoulpi we własnym natywnym oknie, dla tych, którzy wolą
środowisko graficzne od terminala. Nie jest to osobny produkt: ma te same
funkcje, te same nazwy, tę samą paletę poleceń i te same skróty co terminalowe
UI, i rozmawia z tym samym procesem w tle danej sesji, więc zmiana wprowadzona
w oknie desktopowym, w terminalowym UI, w CLI albo przez agenta AI (MCP) od razu
pojawia się w pozostałych.

Cała reszta tej dokumentacji dotyczy także okna desktopowego. Ta strona opisuje
tylko to, co jest dla niego specyficzne: jak je zdobyć, gdzie są jego
ustawienia, jakie konwencje desktopowe dodaje i których nielicznych funkcji
terminala nie ma. Tam, gdzie gest albo ekran naprawdę się różni, pozostałe
strony mają krótką notkę **Desktop** z odnośnikiem tutaj.

## Co dodaje do terminalowego UI

![Okno desktopowe z repozytorium: panel boczny Refs, graf commitów i zmiany robocze z formularzem commita](../images/desktop-main.png)

Okno zachowuje układ terminalowego UI (karty, pasek narzędzi, panel boczny Refs,
Log, prawy panel, pasek stanu) i każde polecenie, a dodaje konwencje aplikacji
desktopowej:

- **Pasek menu**: Plik, Edycja, Widok, Repozytorium, Gałąź, Git, Hosting,
  Narzędzia i Pomoc. Każda pozycja jest poleceniem palety, z widocznym skrótem,
  a pozycja, której nie da się teraz uruchomić, jest wyszarzona i podaje powód.
  Domyślnie pasek jest ukryty, dopóki nie naciśniesz `Alt` lub `F10`; `Alt` +
  podkreślona litera otwiera menu bezpośrednio. **Ustawienia > Wygląd > Pasek
  menu** pozostawia go zawsze widocznym.
- **Powiększenie**: `Ctrl+Plus`, `Ctrl+Minus` i `Ctrl+0` (także na klawiaturze
  numerycznej) skalują tekst całego okna; menu Widok i paleta mają te same
  pozycje. **Ustawienia > Wygląd > Powiększenie (%)** ustawia je od 50 do 300.
- **Mysz wszędzie**, z systemowymi kształtami wskaźnika: dłoń nad kontrolkami,
  kursor tekstowy wszędzie tam, gdzie przeciąganie zaznacza tekst, kształty
  zmiany rozmiaru na separatorach i krawędziach kolumn. Nic nie zależy od
  obsługi przez terminal.
- **Przeciągnij i upuść**: refy na refy, pliki między listami Unstaged i Staged,
  wiersze planu rebase i list w Ustawieniach, karty tablicy między kolumnami.
- **Okna dialogowe, które można przesuwać i zmieniać ich rozmiar**: przeciągnij
  okno dialogowe za pasek tytułu, większe zmieniaj za krawędzie i dolne rogi.
  Odpowiednik z klawiatury jest taki sam jak w terminalowym UI (`Ctrl+N`, potem
  `m`). Zobacz
  [Przesuwanie i zmiana rozmiaru okien dialogowych](mouse-and-gestures.md#przesuwanie-i-zmiana-rozmiaru-okien-dialogowych).
- **Zaznaczanie tekstu** myszą w diffie, w opisie commita w szczegółach commita
  i w edytorze, z kopiowaniem do schowka systemowego przez `Ctrl+C` (albo `y`
  w diffie).
- **Własne czcionki**: czcionka interfejsu i czcionka o stałej szerokości są
  wbudowane w program, więc do ikon nie jest potrzebna ani Nerd Font, ani
  czcionka emoji.
- **Obrazy rysowane przez okno**: graf commitów, awatary autorów i podgląd
  obrazów nie potrzebują żadnego protokołu grafiki terminala.

![Pasek menu pokazany klawiszem F10 z otwartym menu Git: każda pozycja ze skrótem, pozycje, których nie można teraz uruchomić, wyszarzone](../images/desktop-menu-bar.png)

Zostaje to samo podejście „najpierw klawiatura”: `?` pokazuje każdy klawisz,
`Ctrl+P` znajduje każde polecenie, `Ctrl+,` otwiera Ustawienia.

![Paleta poleceń przefiltrowana na „stage”](../images/desktop-palette.png)

## Jak je zdobyć

Nie ma jeszcze pakietu desktopowego, instalatora ani archiwum wydania: archiwa
wydań, instalatory i menedżery pakietów wymienione w
[Instalacji](installation.md) instalują tylko terminalowe UI, CLI i serwer MCP.
Okno desktopowe buduje się ze źródeł.

Potrzebujesz tego samego co terminalowe UI (systemowego `git` w wersji 2.34 lub
nowszej, zobacz [Czego potrzeba](installation.md#czego-potrzeba)), z wyjątkiem
terminala i czcionki Nerd Font, oraz aktualnego stabilnego toolchainu Rusta.
Następnie, w klonie repozytorium:

```
cd desktop
cargo build --release
```

Program to `desktop/target/release/gitpoulpi-desktop` (`.exe` w Windows).
Pierwsza kompilacja buduje zestaw narzędzi interfejsu użytkownika i trwa kilka
minut. Kod desktopowy ma własny workspace Cargo w `desktop/`, więc nie wchodzi
w skład kompilacji folderu głównego. Program zbudowany ze źródeł nie aktualizuje
się sam (zobacz [Aktualizacje](updates.md)).

## Pierwsze uruchomienie

```
gitpoulpi-desktop [REPO] [--session NAME] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` to repozytorium albo folder w jego wnętrzu; bez niego bieżący folder.
  To, która karta się otworzy, podlega tym samym regułom co w terminalowym UI
  (ustawienia **Karta startowa** w
  [Ustawienia > Ogólne](settings.md#ogólne)).
- Drugie uruchomienie z folderem otwiera ten folder jako kartę już otwartego
  okna GitPoulpi i wysuwa je na wierzch, chyba że **Pokaż otwarte okno po
  kliknięciu** ([`ui.reuse_window`](desktop-toml.md#ui-w-desktoptoml)) jest
  wyłączone.
- `--session NAME` dołącza do innej nazwanej sesji, tak jak `--session` w CLI
  (zobacz [Opis CLI](cli-reference.md)).
- `--theme`, `--lane-theme` i `--lang` zastępują motyw, paletę kolorów grafu
  i język tylko na to jedno uruchomienie.

Okno desktopowe nie potrzebuje żadnego innego programu GitPoulpi: samo
uruchamia proces w tle sesji, gdy żaden nie działa. CLI `gitpoulpi` albo serwer
MCP zainstalowany na tej samej maszynie dołącza do tej samej sesji, więc to, co
robi agent, widać w oknie.

## Wpis w menu aplikacji

**Ustawienia > Uruchamianie z systemu** działa jak w terminalowym UI (zobacz
[Ustawienia](settings.md#uruchamianie-z-systemu)), z jedną różnicą: skróty
utworzone z okna desktopowego uruchamiają okno desktopowe. **Uruchamianie:
Utwórz skrót** i **Uruchamianie: Utwórz skrót na pulpicie** zapisują własny
wpis programu desktopowego, nazwany jak instalacja z dopiskiem ` Desktop` (na
przykład `GitPoulpi Desktop`), w menu aplikacji lub menu Start oraz na Pulpicie.
Wpis uruchamia `gitpoulpi-desktop --launcher` bezpośrednio, bez terminala, więc
dotyczy go **Karta startowa przy uruchomieniu z systemu**. Jego pliki mają
własne nazwy, więc skróty terminalowego UI nigdy nie są ruszane. W Linuksie wpis
niesie klasę okna (`gitpoulpi-desktop`), więc dock grupuje okno pod nim. Tak jak
wpis terminalowego UI, przy każdym uruchomieniu sam nadąża za przeniesionym
programem albo nowym kolorem ośmiornicy.

Aliasy poleceń, wpis w PATH i pozycja **Otwórz w GitPoulpi** w menu menedżera
plików należą do samej instalacji i uruchamiają terminalowe UI, tak samo jak
z Ustawień terminalowego UI.

## Ustawienia: jeden plik wspólny, jeden plik na interfejs

Okno desktopowe otwiera ten sam ekran Ustawień co terminalowe UI (te same
strony, nazwy, wyszukiwanie i pozycje palety) i zapisuje trzy pliki w tym samym
folderze konfiguracji:

| Plik | Zawiera | Zapisywany przez |
|---|---|---|
| `config.toml` | Wszystko, co wspólne: repozytoria, konta i integracje, zachowanie gita, AI, MCP, aktualizacje, instalacje, narzędzia zewnętrzne. | Oba interfejsy, CLI. |
| `tui.toml` | Ustawienia interfejsu terminalowego UI i jego `[keybindings]`. | Tylko terminalowe UI. |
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
  się od terminalowego UI: **Awatary autorów**
  ([`ui.avatars`](desktop-toml.md#ui-w-desktoptoml)) mają wartość **graph**
  (w terminalowym UI są wyłączone). Jawna wartość w pliku wygrywa.
- **Zmiany wprowadzone gdzie indziej działają w ciągu sekundy**: w edytorze
  tekstu, przez CLI albo w innym oknie.
- **W CLI** klucze desktopowe mają postać `desktop.ui.<klucz>`:
  `gitpoulpi config set desktop.ui.theme nord` zapisuje `desktop.toml`,
  a `gitpoulpi config path` pokazuje jego ścieżkę jako `desktop_file`. Zmienna
  `GITPOULPI_DESKTOP_UI_<KLUCZ>` nadpisuje klucz na jedno uruchomienie, tak jak
  `GITPOULPI_UI_<KLUCZ>` w terminalowym UI.
- **Skróty klawiszowe**: **Ustawienia > Klawiatura i mysz** edytuje tabelę
  [`[keybindings]`](desktop-toml.md#keybindings) w `desktop.toml`, z tą samą
  składnią i regułami co w terminalowym UI (zobacz
  [Skróty klawiszowe](keybindings.md#zmiana-przypisań)).
- `GITPOULPI_CONFIG_DIR` kieruje okno do innego folderu konfiguracji, jak
  w każdym programie GitPoulpi.

### Ustawienia, które ma tylko okno desktopowe

- **Pasek menu** (Ustawienia > Wygląd): domyślnie ukryty do naciśnięcia `Alt`
  lub `F10`, albo zawsze widoczny. Klucz:
  [`ui.menu_bar`](desktop-toml.md#pasek-menu-i-powiększenie).
- **Powiększenie (%)** (Ustawienia > Wygląd): powiększenie całego okna, od 50
  do 300. Klucz: [`ui.zoom_percent`](desktop-toml.md#pasek-menu-i-powiększenie).

![Ustawienia > Wygląd w oknie desktopowym, z wierszami Pasek menu i Powiększenie (%)](../images/desktop-settings.png)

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
oznacza każde z nich *(tylko terminalowe UI)*.

| Strona | Ustawienia |
|---|---|
| Uruchamianie z systemu | Terminal dla skrótów, Otwórz ponownie w tym terminalu po dwukrotnym kliknięciu |
| Agenci i MCP | Otwórz okno dla agentów, Polecenie uruchomienia (custom) |
| Wygląd | Kursor tekstowy, Głębia kolorów |
| Log i graf | Renderer grafu, Protokół obrazów |
| Diff i edytor | Szerokość adnotacji Blame, Edytor merge: obok siebie od (kolumn) |
| Otwórz w | Podążaj za folderem aktywnej karty |
| Obrazy | Bez protokołu obrazów |
| Klawiatura i mysz | Protokół klawiatury Kitty, Mysz włączona, Linie kółka myszy |

Ponieważ każdy wiersz karty **Ogólne** na stronie **Klawiatura i mysz** jest
ustawieniem terminala, w oknie desktopowym ta strona otwiera się na karcie
**Skróty klawiszowe**.

## Co zostaje w terminalowym UI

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

![Diff pliku spoza indeksu z przyciskami Stage hunk i Odrzuć hunk](../images/desktop-diff.png)

## Gesty, które się różnią

Reguły myszy z [Myszy i gestów](mouse-and-gestures.md) obowiązują, z tymi
różnicami:

- **Listy rozwijane w Ustawieniach wybierają jednym kliknięciem**: kliknięcie
  pozycji wybiera ją i zamyka listę, także w listach z polem wyszukiwania.
- **Wskaźnik zawsze zmienia kształt**: nie jest potrzebna obsługa terminala
  (kształty wskaźnika w terminalowym UI zależą od terminala, zobacz
  [Kształt wskaźnika myszy](mouse-and-gestures.md#kształt-wskaźnika-myszy)).
- **Kopiowanie trafia bezpośrednio do schowka systemowego**; sekwencja schowka
  terminala (OSC 52) i jej ograniczenia przez SSH nie mają zastosowania.
- **Długie nazwy są skracane, a nie przewijane**: tam, gdzie terminalowe UI
  przewija panel w bok, przeciągnij separator panelu, żeby zobaczyć więcej.
- **Wpisywanie przechodzi przez systemowe wprowadzanie tekstu**, więc klawisze
  martwe i kompozycja metod wprowadzania działają w edytorze.
- **`Alt` i `F10`** pokazują pasek menu, gdy jest ukryty; `Esc` zamyka otwarte
  menu.

## Dla programistów

Jak okno desktopowe jest budowane, uruchamiane i testowane, opisuje
[`desktop/README.md`](../../../desktop/README.md); decyzja projektowa to
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
