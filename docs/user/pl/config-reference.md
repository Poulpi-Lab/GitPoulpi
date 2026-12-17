[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · **Polski** · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Opis konfiguracji

Który plik konfiguracji zawiera co, gdzie są pliki i jak wybierana jest wartość. Każdy klucz, jego wartość domyślna i działanie są na stronie jego pliku: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) i [`desktop.toml`](desktop-toml.md). Rzadko
trzeba edytować plik ręcznie: [ekran Ustawień](settings.md) (`Ctrl+,`) zapisuje
je przy każdej zmianie, a robi to także `gitpoulpi config set`.

## Dwa pliki: `config.toml` i `tui.toml`

Ustawienia mieszkają w dwóch plikach tego samego folderu.

| Plik | Co zawiera |
|---|---|
| `config.toml` | Wszystko, co jest wspólne dla każdego sposobu używania GitPoulpi: repozytoria, konta i integracje, zachowanie gita, AI, MCP, aktualizacje, instalacje, zewnętrzne narzędzia oraz kilka kluczy `[ui]` wymienionych w [`[ui]` w `config.toml`](config-toml.md#ui-w-configtoml). |
| `tui.toml` | Ustawienia interfejsu terminalowego: większość `[ui]` (motyw, układ, kolumny, wyświetlanie diffów i obrazów, język, opcje myszy i terminala, ...), cała tabela `[keybindings]` oraz `merge.side_by_side_min_width`. Wymieniają je [`[ui]` w `tui.toml`](tui-toml.md#ui-w-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) i [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) ma trzeci plik, [`desktop.toml`](desktop-toml.md), w tym samym folderze:
własną kopię kluczy `[ui]` właściwych każdemu interfejsowi i `[keybindings]`, plus kilka własnych
kluczy (rozmiar okna, powiększenie, pasek menu). Nigdy nie czyta ani nie zapisuje `tui.toml`. Zobacz
[Ustawienia: jeden plik wspólny, jeden plik na interfejs](desktop.md#ustawienia-jeden-plik-wspólny-jeden-plik-na-interfejs).

- **Jak pojawia się `tui.toml`.** GitPoulpi tworzy go samo, jako kopię ustawień
  interfejsu znalezionych w `config.toml`: gdy startuje interfejs terminalowy i
  `config.toml` istnieje albo przy pierwszej zmianie ustawienia interfejsu.
  `config.toml` nigdy przez to nie jest zmieniany.
- **Gdy już istnieje, jest jedynym źródłem** dla kluczy, które posiada. Klucz,
  którego w nim nie ma, przyjmuje wartość domyślną, a nie wartość, którą może
  jeszcze mieć stary `config.toml`. Aby zresetować taki klucz, usuń go z
  `tui.toml`.
- **Starsze GitPoulpi** zainstalowane obok tego nadal czyta swój własny pełny
  `config.toml`. Ustawienie zmienione później w starszej wersji nie jest
  przejmowane przez nowszą, i na odwrót.
- **W którym pliku jest klucz.** `gitpoulpi config get <key>` wypisuje plik w polu
  JSON `file` (z `--json`), `gitpoulpi config set <key> <value>` zapisuje do
  niego, a `gitpoulpi config path` wypisuje `path` (`config.toml`) i `tui_file`
  (`tui.toml`). `gitpoulpi config get`, `set` i zmienne `GITPOULPI_UI_*`
  zachowują te same nazwy kluczy (`ui.theme`), niezależnie od tego, który plik
  zawiera klucz; zmienna nadal wygrywa z obydwoma plikami.
- **Instalacje.** Wygląd instalacji innej niż główna zostaje w jej wpisie
  `[installation.settings.<id>]` w `config.toml` (zob.
  [`[installation]`](config-toml.md#installation-jeden-wpis-na-każde-gitpoulpi-na-tym-komputerze)).

## Gdzie jest plik i jak wybierana jest wartość

| | |
|---|---|
| Plik | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), a obok `tui.toml` i `desktop.toml`. `gitpoulpi config path` je wypisuje. |
| Inny folder | `GITPOULPI_CONFIG_DIR=<dir>` przenosi cały folder konfiguracji (pliki, `sessions/`, pliki portów demona): instalacja przenośna, test albo agent trzymany z dala od własnych ustawień. |
| Pierwszeństwo | wartość wbudowana, potem `config.toml` (`tui.toml` dla kluczy, które posiada), potem zmienna `GITPOULPI_*`, potem flaga wiersza poleceń. Wygrywa najwyższe. Błędna wartość (literówka w pliku, zła zmienna) jest błędem, nigdy nie jest po cichu ignorowana. |
| Zmienne | Zapisz klucz wielkimi literami i zamień kropki na podkreślenia: `general.auto_prune` to `GITPOULPI_GENERAL_AUTO_PRUNE`. Tylko dla kluczy, które GitPoulpi faktycznie czyta (nie dla oznaczonych jako *nieużywane* na stronach [`config.toml`](config-toml.md) i [`tui.toml`](tui-toml.md) ani dla list, jak `ui.log_columns_hidden`). |
| Flagi | `--backend git2\|system` ustawia główny backend gita (`git_backend.main`) demona uruchamianego przez to polecenie, niezależnie od tego, co mówią pliki. |
| Tokeny i klucze | Nigdy w tym pliku. Tokeny hostingu i klucze API AI trafiają do systemowego menedżera poświadczeń (Git Credential Manager, libsecret / `pass`, Keychain); plik zawiera tylko odwołanie (`token_ref`). Bez menedżera poświadczeń zapis tokenu kończy się komunikatem, a token żyje tylko do końca sesji. |

```
gitpoulpi config path                          # plik i to, czy już istnieje
gitpoulpi config get general.auto_stash        # wartość, warstwa, z której pochodzi (default/file/env/flag), i to, czy cokolwiek ją czyta
gitpoulpi --json config get ui                 # cała sekcja
gitpoulpi config set general.auto_stash always # sprawdzane ze schematem, potem zapisywane
```

`config set` utrzymuje plik oszczędnym (tylko klucze, które ktoś ustawił)
i zachowuje klucze, o które go nie pytano, ale usuwa komentarze. Odmawia list
i całych tabel, z wyjątkiem `keybindings.*` (kilka skrótów oddzielonych
spacjami; puste odpina). `[[profiles]]`, `[[integrations]]` i `[[ai.profiles]]`
edytuj w Ustawieniach albo ręcznie.

## Ustawienia repozytorium: `.gitpoulpi/repo-state.toml`

Trzymane wewnątrz repozytorium; folder sam się ignoruje (`.gitignore` z `*`),
więc nigdy nie pokazuje się jako zmiana. Zapisywane przez TUI i CLI; rzadko
trzeba je edytować.

| Klucz | Co to jest | Ustawiane przez |
|---|---|---|
| `[preferences] encoding` | Nadpisuje tu `git.default_encoding` | Ustawienia > Git i kodowanie |
| `[preferences] lfs_enabled` | Nadpisuje tu `git.lfs_enabled` | Ustawienia > Git i kodowanie |
| `[preferences.git_backend]` | `main` i `[preferences.git_backend.operations]`: własne wybory backendu gita tego repozytorium, w kształcie [`[git_backend]`](config-toml.md#git_backend-która-implementacja-wykonuje-pracę-gita); wygrywają z globalnymi | Ustawienia > Git i kodowanie (**Backend gita**, ten główny) |
| `[preferences] profile` | Id `[[profiles]]`, który podpisuje tu commity; brak oznacza `general.active_profile` | lista rozwijana profilu na pasku narzędzi, **Repozytorium: Zmień profil...** |
| `[preferences] autocrlf`, `eol` | *Jeszcze nieużywane* | Ustawienia > Git i kodowanie |
| `[preferences] push_after_commit` | Push gałęzi do jej upstreamu po każdym commicie (przy braku wyłączone) | Ustawienia > Ustawienia repozytorium > Commit |
| `[preferences] skip_hooks_by_default` | Pole Pomiń hooki w formularzu commita jest domyślnie zaznaczone (przy braku wyłączone) | Ustawienia > Ustawienia repozytorium > Commit |
| `[preferences] squash_merge` | Merge lokalnej gałęzi robi squash: dodaje do poczekalni, bez merge commita (przy braku wyłączone) | Ustawienia > Ustawienia repozytorium > Opcje: merge |
| `[preferences] template_apply`, `template_strip_comments` | Wstępnie wypełnia pusty formularz commita szablonem; usuwa linie komentarzy `#` przy tworzeniu commita (oba wyłączone przy braku) | Ustawienia > Ustawienia repozytorium > Szablon opisu |
| `[preferences] conflict_detection` | Proaktywne wykrywanie konfliktów dla tego repozytorium; brak podąża za `general.conflict_detection` | Ustawienia > Ustawienia repozytorium > Zapobieganie konfliktom |
| `[preferences] conflict_base_branches` | Własne wzorce Gałęzi bazowych repozytorium, po jednym w wierszu (nadal używane jako **Własna lista**) | Ustawienia > Ustawienia repozytorium > Zapobieganie konfliktom |
| `[preferences] conflict_base_source` | Skąd pochodzą Gałęzie bazowe: `default` (globalna lista domyślna), `list` (`conflict_base_list`) albo `own` (`conflict_base_branches`). Brak: własne wzorce, jeśli są, w przeciwnym razie domyślna | Ustawienia > Ustawienia repozytorium > Zapobieganie konfliktom |
| `[preferences] conflict_base_list` | `[conflict_prevention.lists.<name>]`, którą to repozytorium śledzi, gdy źródłem jest `list`; usunięta lista wraca do domyślnej | Ustawienia > Ustawienia repozytorium > Zapobieganie konfliktom |
| `commit-template.txt` (plik obok `repo-state.toml`) | Szablon commita; `commit.template` gita wskazuje na niego | Ustawienia > Ustawienia repozytorium > Szablon opisu |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: instrukcje AI tego repozytorium | Ustawienia > Ustawienia repozytorium > AI |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` dla jednej akcji tutaj | Ustawienia > Ustawienia repozytorium > AI |
| `default_remote` | Zdalne repozytorium używane przez jednoklikowe Push/Pull/Fetch | menu zdalnych repozytoriów, `gitpoulpi remote default <name>` |
| `hosting_integration` | Profil `[[integrations]]` przypięty tutaj | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Projekt dostawcy, który czytają listy PR / zgłoszeń, jako `{ integration, project, filter }`. `filter` jest opcjonalny: natywna dla dostawcy dodatkowa klauzula (fragment JQL Jira, warunek WIQL Azure, nazwy list Trello) dołączana przez AND do zapytania listy; GitHub i GitLab go ignorują. | sekcje panelu bocznego, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Nadpisuje tutaj `git.merge_fast_forward`: `never`, `allowed` lub `only` | Ustawienia > Ustawienia repozytorium > Opcje: merge |
| `[preferences] default_push_targets` | Zdalne, do których nowa gałąź też pushuje; kopiowane do gałęzi, gdy po raz pierwszy dostaje upstream | Ustawienia > Ustawienia repozytorium > Git i kodowanie; zob. [Kilka zdalnych](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Własne wartości tego repozytorium dla kluczy `[ai.review]` i `[ai.hosting_reply]`; brakujące klucze dziedziczą globalne | Ustawienia > Ustawienia repozytorium > AI |
| `hosting_post_as`, `hosting_identity` | Nazwa, pod którą w tym repozytorium publikowane są Twoje wiadomości do hosta (nadpisuje `general.hosting_post_as`), oraz login, który GitPoulpi poznaje z pierwszej wiadomości wysłanej tokenem bota, gdy żaden nie jest ustawiony | Ustawienia > Ustawienia repozytorium > SSH i poświadczenia; zob. [Rozmowy](conversations.md#publikowanie-jako) |
| `assignment_blocked` | Z GitPoulpi nie można nikogo przypisać w zgłoszeniach i pull requestach tego repozytorium | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Etykiety będące kolumnami tablicy zgłoszeń na hoście bez przepływu pracy, w kolejności tablicy | przycisk **Kolumny** tablicy |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Co ostatnio przeczytano w każdej rozmowie (reszta jest nieprzeczytana), czy pokazywać zdarzenia systemowe, oraz komentarze opublikowane z tej instalacji (te, które bot może edytować lub usuwać) | zapisywane przez widok rozmowy |
| `reviews` | Lokalny stan przeglądu w aplikacji dla każdego żądania: oczekujące komentarze, obejrzane pliki | zapisywane przez widok przeglądu |
| `ref_visibility` | Ukryte / wyróżnione solo refy | panel boczny Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Zdalne ukryte w grafie w całości (każda gałąź, także pobrane później) | ⊙ i menu zdalnego, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Zwinięte sekcje panelu bocznego oraz foldery gałęzi i tagów. `[folds]` zawiera też `status_folders` (zwinięte foldery drzew plików Unstaged / Staged) i `commit_folders` (zwinięte foldery drzewa zmienionych plików commita, takie same dla każdego commita), każde ograniczone do 500 ścieżek, najstarsze są odrzucane | panel boczny, drzewa plików |
| `pending_auto_stash` | Stash, który GitPoulpi utworzył i jeszcze nie przywrócił | zapisywany przez demona; zob. [Auto-stash](log-and-history.md#auto-stash) |

## Inne zmienne środowiskowe

| Zmienna | Działanie |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Folder konfiguracji (zob. wyżej). |
| `GITPOULPI_TOKEN_<ID>` | Token hostingu dla profilu `<ID>`, ponad zapisanym (CI, użycie jednorazowe). |
| `GITPOULPI_GIT` | Plik wykonywalny `git` do uruchamiania (domyślnie: `git` z `PATH`; w Windows prawdziwy `mingw64\bin\git.exe` za nakładką `cmd\git.exe` Git for Windows, co oszczędza proces na wywołanie). |
| `GITPOULPI_LANG=fr` | Język interfejsu, ponad `ui.language` (dowolna wartość `ui.language`; `qps` to pseudo-ustawienia regionalne dla tłumaczy). Nieznana lub pusta wartość jest ignorowana. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Żadnych obrazów, niezależnie od konfiguracji. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Wskazówki rozdzielczości obrazów (rozmiar komórki w pikselach; nadpróbkowanie, domyślnie 2, `1` oszczędza CPU). |
| `GITPOULPI_NO_BROWSER=1` | Nigdy nie uruchamia przeglądarki (adres URL nadal jest pokazywany). |
| `GITPOULPI_TIMING=1` | Zapisuje czasy żądań do `gitpoulpi-timing.log` w folderze tymczasowym (raporty wydajności). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Nie czeka na Enter po zakończeniu TUI z błędem. |
