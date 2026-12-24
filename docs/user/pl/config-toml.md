[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · **Polski** · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Opis `config.toml`

Każdy klucz pliku `config.toml`, jego wartość domyślna i działanie: ustawienia wspólne dla każdego sposobu używania GitPoulpi. Gdzie jest plik i jak wybierana jest wartość: [Opis konfiguracji](config-reference.md). Ustawienia interfejsu terminalowego są w [`tui.toml`](tui-toml.md).

W tabelach **Restart** oznacza, że wartość jest czytana przy starcie; wszystko
inne działa od razu (lub przy następnym odświeżeniu, fetch albo zamknięciu
Ustawień).

## `[general]`

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `general.default_backend` | `"git2"` | Starsza pisownia głównego backendu gita: `git2` lub `system`. Nadal czytana, gdy `git_backend.main` nie jest ustawione (a jej zmienna lub `--backend` nadal wygrywają z `git_backend.main` w pliku). Ustawienia zapisują `git_backend.main` i usuwają ten klucz. Zob. [`[git_backend]`](#git_backend-która-implementacja-wykonuje-pracę-gita). |
| `general.auto_stash` | `"ask"` | Gdy lokalne zmiany blokują checkout (także nowej gałęzi), pull, merge, rebase, cherry-pick, revert lub pop/apply stasha: `ask` (okno w TUI; CLI i MCP kończą się błędem i wskazują `--autostash`), `always` (stash, wykonanie, pop) lub `never` (odmowa). Zob. [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | Auto-stash obejmuje też pliki nieśledzone. |
| `general.initial_commits_in_graph` | `5000` | Commity wczytywane przez Log na początku (minimum 500). Więcej kosztuje pamięć i czas rysowania w ogromnych repozytoriach. |
| `general.lazy_load_commits_in_graph` | `true` | Wczytuje starsze commity, gdy przewijasz blisko końca. Wyłączone: Log zatrzymuje się na liczbie początkowej. |
| `general.commits_per_lazy_page` | `1000` | Commity na stronę wczytywaną w tle (minimum 50). |
| `general.max_commits_in_graph` | `100000` | Gdzie zatrzymuje się leniwe wczytywanie (około 300 bajtów na commit); `0` = bez limitu. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch wszystkich zdalnych w tle co N minut, od 0 do 60; `0` = wyłączone. **Restart.** |
| `general.auto_fetch_interval_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują interwał: `minutes`, `hours` albo `auto`. Tylko wyświetlanie: interwał to zawsze `auto_fetch_interval_minutes` minut. `auto` (i konfiguracja bez tego klucza) wybiera największą jednostkę, która dzieli minuty bez reszty (60 czyta się „1 godzina”, 45 „45 minut”); jednostka, która nie pasuje, jest ignorowana. Ustawienia zapisują oba klucze; starszy GitPoulpi ignoruje jednostkę i nadal czyta minuty. |
| `general.fetch_on_tab_open` | `true` | Fetch wszystkich zdalnych po otwarciu karty (pomijany, jeśli GitPoulpi pobrał to repozytorium mniej niż 60 s temu). |
| `general.post_quantum_tls` | `true` | Proponuje hybrydową postkwantową wymianę kluczy X25519MLKEM768 w bezpiecznych połączeniach samego GitPoulpi: hosting i trackery zgłoszeń, dostawcy AI, awatary, czcionki i pobieranie aktualizacji. Domyślnie włączone. Wyłącz, jeśli serwer proxy lub stary serwer odrzuca połączenie. Ruch samego gita (także SSH) nie jest objęty. Zmiana obowiązuje od następnego połączenia. Krok aktualizacji wykonywany z uprawnieniami administratora nie czyta tego pliku i zawsze proponuje grupę hybrydową. |
| `general.auto_prune` | `true` | Fetch usuwa też gałęzie śledzące zdalnych repozytoriów, których już nie ma. Nie można tego cofnąć: usunięty ref wraca przy następnym fetch, jeśli gałąź pojawi się ponownie. `false` je zachowuje. |
| `general.auto_prune_tags` | `false` | Fetch usuwa też lokalne tagi, które zniknęły ze zdalnego repozytorium (tylko te, które na nim były; tag, którego nigdy nie wypchnięto, zostaje). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Odświeżanie list pull requestów / zgłoszeń i znacznika na pasku narzędzi, od 0 do 120; `0` = tylko na żądanie i przy zdarzeniach. |
| `general.hosting_refresh_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują odświeżanie: `minutes`, `hours` albo `auto`, czytana tak jak `general.auto_fetch_interval_unit`. Tylko wyświetlanie. |
| `general.hosting_post_as` | `""` | Nazwa, pod którą wiadomości do hosta są publikowane, gdy token repozytorium należy do bota (token GitHub App), np. `my-app[bot]`: pokazywana w każdym edytorze i używana do rozpoznawania twoich własnych komentarzy. Puste: pytany jest host, a w razie braku odpowiedzi nazwa jest poznawana z pierwszej publikacji. Repozytorium może ją nadpisać (Ustawienia, SSH i dane uwierzytelniające repozytorium). |
| `general.keep_submodules_up_to_date` | `false` | Po checkout lub pull `git submodule update --init --recursive`, gdy submoduł jest nieaktualny. Zob. [Submoduły](submodules.md). |
| `general.default_branch_name` | `"main"` | Pierwsza gałąź repozytorium utworzonego przez Init; puste zostawia decyzję gitowi. Niczego nie zmienia. |
| `general.delete_orig_files_after_merge` | `false` | Po udanym merge usuwa pliki kopii zapasowych `*.orig`. |
| `general.optimistic_display` | `false` | „Pokazuj zmiany refów od razu”: usunięcie, zmiana nazwy, utworzenie lub fast-forward gałęzi oraz utworzenie, przesunięcie lub usunięcie tagu od razu pokazują oczekiwany wynik (plakietka znika, przesuwa się lub pojawia, kursywą jako oczekująca), dopóki nie nadejdą prawdziwe refy; nieudana akcja jest cofana, a pasek stanu o tym mówi. Do tego czasu akcja na oczekującym refie jest odrzucana z podaniem powodu. Działa na żywo. |
| `general.remember_tabs` | `true` | Otwiera ponownie karty z ostatniej sesji. Gdy wyłączone, start wewnątrz repozytorium otwiera tylko to repozytorium, a start poza repozytorium otwiera tylko kartę Start. **Restart.** |
| `general.radar_enabled` | `true` | [Radar](radar.md): jego karta, polecenia palety, `Alt+R` i pobieranie w tle. Wyłączone ukrywa to wszystko i nic się dla niego nie pobiera. Działa od razu; nie jest pokazywane w kompilacji bez funkcji `radar`. |
| `general.startup_tab_in_repo` | `"current-repo"` | Karta, na której otwiera się start, gdy folder, z którego go uruchomiono, leży w repozytorium: `"current-repo"` (karta tego repozytorium, w razie potrzeby otwierana), `"last"` (karta aktywna przy ostatnim zamknięciu), `"home"` lub `"radar"`. Repozytorium podane przez `--repo` zawsze otwiera własną kartę. `"last"` to Home przy wyłączonym `remember_tabs` lub gdy nic nie zapamiętano; `"radar"` to Home, gdy Radar jest wyłączony lub nie ma go w buildzie. Czytane raz przy starcie; wymaga restartu. |
| `general.startup_tab_outside_repo` | `"home"` | Karta, na której otwiera się start, gdy folder, z którego go uruchomiono, nie jest repozytorium (na przykład folder użytkownika): `"home"`, `"last"` lub `"radar"`. `"last"` to Home przy wyłączonym `remember_tabs` lub gdy nic nie zapamiętano; `"radar"` to Home, gdy Radar jest wyłączony lub nie ma go w buildzie. Czytane raz przy starcie; wymaga restartu. |
| `general.startup_tab_launcher` | `"last"` | Karta, na której otwiera się start, gdy GitPoulpi uruchomiono ze skrótu na pulpicie lub w menu Start, który sam utworzył (przekazuje `--launcher`), niezależnie od folderu: `"home"`, `"last"` lub `"radar"`. Ma pierwszeństwo przed dwoma ustawieniami powyżej. `"last"` to Home przy wyłączonym `remember_tabs` lub gdy nic nie zapamiętano; `"radar"` to Home, gdy Radar jest wyłączony lub nie ma go w buildzie. Czytane raz przy starcie; wymaga restartu. |
| `general.group_worktree_tabs` | `true` | Trzyma karty powiązanych worktree repozytorium tuż za kartą tego repozytorium: gdy worktree się otwiera, gdy karta worktree zostanie przeciągnięta gdzie indziej (wraca obok swojej grupy; karta repozytorium jest głową grupy, a jej worktree idą za nią) i gdy ustawienie zostanie włączone. Wyłączone zostawia karty tam, gdzie je ułożysz. |
| `general.undo_depth` | `100` | O ile operacji wstecz może cofnąć Cofanie; `0` = bez limitu. |
| `general.conflict_detection` | `true` | Proaktywne wykrywanie konfliktów: plakietka w Log, gdy merge bieżącej gałęzi do gałęzi, z której powstała, spowodowałby konflikt, liczona w tle (merge w pamięci: nic w twoich plikach, indeksie ani refach się nie zmienia). Repozytorium może je wyłączyć dla siebie (`[preferences] conflict_detection`). Gałęzie bazowe, z którymi porównuje, mają własne listy: [`[conflict_prevention]`](#conflict_prevention-listy-gałęzi-bazowych). Zob. [Rozwiązywanie konfliktów merge](merge-conflicts.md#zapobieganie-konfliktom). |
| `general.dev_mode` | brak (automatycznie) | Dla osób, które budują GitPoulpi z checkoutu; nigdy niepokazywane w Ustawieniach. Brak: włączone, gdy uruchomiony plik wykonywalny leży w `<checkout>/target/<profile>/` (`Cargo.toml` i `crates/gitpoulpi-tui` obok `target`). `true` / `false` wymusza wartość. Tryb deweloperski odblokowuje tylko `ui.launcher_build`. Liczy się też kompilacja w desktopowym obszarze roboczym checkoutu: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Zapisuje to, co powłoka lub agent AI zrobi z gałęziami, tagami, stashami i HEAD, jako wpisy historii cofania, oznaczone jako zewnętrzne, więc `Ctrl+Z` może to cofnąć. Zmiany plików nigdy nie są przechwytywane. Wymaga `undo_enabled`. Zob. [Cofnij i ponów](undo-redo.md#zmiany-wykonane-poza-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: brak jakiejkolwiek księgowości cofania (najszybciej), historia cofania jest kasowana, a przyciski Cofnij/Ponów znikają. Zob. [Cofnij i ponów](undo-redo.md). |
| `general.active_profile` | `""` | Id tożsamości `[[profiles]]`, z którą tworzone są commity. Puste albo profil z pustą nazwą lub e-mailem: `user.name` / `user.email` gita. |
| `general.external_editor` | `""` | Polecenie dla pozycji pliku *Otwórz w edytorze*, np. `code -r {file}`. Puste: VS Code, jeśli jest zainstalowany, w przeciwnym razie domyślna aplikacja systemu. |
| `general.external_diff_tool` | `""` | Polecenie dla *Otwórz w zewnętrznym narzędziu diff*: `{local}` (wersja zatwierdzona / HEAD), `{remote}` (wersja z drzewa roboczego / indeksu). Puste: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Polecenie dla *Otwórz w zewnętrznym narzędziu merge* na karcie konfliktu (plik binarny, LFS lub zbyt duży): `{base}`, `{local}` (A, bieżący), `{remote}` (B, przychodzący) i `{merged}` (plik, do którego narzędzie zapisuje wynik; GitPoulpi dodaje go do poczekalni, gdy narzędzie zakończy się powodzeniem). Puste: `git mergetool --no-prompt`. |
| `general.file_explorer` | zależnie od OS | Polecenie dla *Pokaż w folderze*: `{path}` (plik), `{dir}` (jego folder). Domyślnie: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Trzy szablony poleceń są najpierw dzielone na argumenty (`"..."` grupuje słowo),
dopiero potem wstawiane są symbole zastępcze, więc ścieżki ze spacjami pozostają
jednym argumentem. Powłoka nie jest używana.

```toml
[[profiles]]                # tożsamości commitów (Ustawienia > Profile)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` w `config.toml`

Kilka kluczy `[ui]`, które są takie same, z którego interfejsu korzystasz: zewnętrzne narzędzia tego komputera, tożsamość tej instalacji, które usługi sieciowe są pytane o awatary oraz wartości domyślne `log --format mermaid`. Są czytane tylko z `config.toml`; pozostałe klucze `[ui]` są w [`tui.toml`](tui-toml.md#ui-w-tuitoml).

**Otwieranie folderu gdzie indziej**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.open_in` | *(brak)* | Lista [Otwórz w](open-in.md), tablica tabel `[[ui.open_in]]` z `label` i `command`. Brak oznacza „jeszcze nieskonfigurowane”: lista jest wyliczana ze starych kluczy `ui.terminal_launch*` (wartość inna niż `auto` staje się pierwszym wpisem), eksploratora plików systemu, multiplekserów i terminali wykrytych ze środowiska (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) oraz edytorów znalezionych w `PATH`. Pierwszy zapis z Ustawień zapisuje listę. `open_in = []` to lista pusta. Nie da się ustawić przez `config set` (edytuj plik). |
| `ui.open_in_default` | `""` | Etykieta wpisu uruchamianego przez „Otwórz w domyślnym”; puste lub nieznane oznacza pierwszy wpis. |
| `ui.terminal_launch` | `"auto"` | Przestarzałe, zob. niżej i [Otwórz w](open-in.md). Jak dawny *Terminal tutaj* otwierał terminal: `auto` (ustawienie wstępne `ui.launch`, w przeciwnym razie `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), ustawienie wstępne lub `custom`. |
| `ui.terminal_launch_command` | `""` | Szablon `custom`; `{repo}` to folder. |

**Polecenia `ui.open_in`** są najpierw dzielone na argumenty (białe znaki, `'...'`, `"..."`), dopiero potem zmienne są podstawiane wewnątrz każdego argumentu, więc folder ze spacjami pozostaje jednym argumentem; powłoka nie jest używana, chyba że polecenie ją uruchamia (`sh -c '... "$GITPOULPI_CWD"'`). Zmienne: `${cwd}` (folder karty), `${repo}` (katalog główny repozytorium), `${name}` (nazwa folderu), `${branch}` (puste przy odłączonym HEAD), `${web_url}` (strona WWW zdalnego repozytorium `origin`, gdy to projekt GitHub lub GitLab, w przeciwnym razie puste; wpis, który jej używa, odmawia uruchomienia, gdy jest pusta), `${env:NAME}` (puste, gdy nieustawiona). Dawne `{repo}` nadal znaczy `${cwd}`. Każda inna `${...}` jest błędem wskazującym jej nazwę. Przykład:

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

Przestarzałe: `ui.terminal_launch` i `ui.terminal_launch_command` są nadal czytane (zasilają listę, dopóki brak `ui.open_in`: `custom` staje się „Terminal (custom)” z `{repo}` zamienionym na `${cwd}`, id ustawienia wstępnego staje się tym ustawieniem), ale zastępuje je `ui.open_in`.

**Edytory obrazów**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.image_editors` | *(brak)* | Edytory obrazów „Edytuj w”, tablica tabel `[[ui.image_editors]]` z `label` i `command`. Brak oznacza „jeszcze nieskonfigurowane”: lista to edytory wykryte na tym komputerze (programy w `PATH`, instalacje Flatpak, znane foldery instalacji w Windows, `/Applications` w macOS), potem domyślna aplikacja systemu. Pierwszy zapis z Ustawień zapisuje listę. `image_editors = []` to lista pusta. Nie da się ustawić przez `config set` (edytuj plik). |
| `ui.image_editor_default` | `""` | Etykieta edytora uruchamianego przez „Edytuj w domyślnym”; puste lub nieznane oznacza pierwszy wpis. |

**Polecenia `ui.image_editors`** są najpierw dzielone na argumenty (białe znaki, `'...'`, `"..."`), dopiero potem zmienne są podstawiane wewnątrz każdego argumentu, więc ścieżka ze spacjami pozostaje jednym argumentem; powłoka nie jest używana. Zmienne: `${file}` (bezwzględna ścieżka obrazu), `${dir}` (jego folder), `${name}` (nazwa pliku), `${repo}` (katalog główny repozytorium, puste dla kopii tymczasowej), `${env:NAME}` (puste, gdy nieustawiona). Każda inna `${...}` jest błędem wskazującym jej nazwę. Obraz, który nie jest plikiem z drzewa roboczego (wersja z commita, indeks, usunięty plik), jest otwierany jako **kopia tymczasowa tylko do odczytu**, więc edytor nie może dotknąć repozytorium. Edytorów bez wiersza poleceń (Affinity Photo ze Sklepu Microsoft, niektóre instalacje Photoshopa) nie ma wśród ustawień wstępnych: napisz wpis własny. Przykład:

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

**Uruchamianie i tożsamość**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.logo_color` | `""` | Wariant kolorystyczny logo w oknie About, slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); puste lub nieznane oznacza domyślny wariant kompilacji (`lavender`). Zapisywany po kliknięciu logo lub wybraniu koloru w About. |
| `ui.command_alias` | `""` | Nazwa polecenia, które uruchamia GitPoulpi z terminala, na przykład `gp` (Ustawienia > Uruchamianie z systemu, `gitpoulpi alias create`). Puste: brak. Tylko litery, cyfry, `-`, `_` i `.`. To tylko nazwa, której używa przycisk **Utwórz: alias polecenia**; nic nie istnieje, dopóki go nie utworzysz. |
| `ui.command_alias_add` | `""` | Nazwa drugiego polecenia, na przykład `gpa`, które uruchamia `gitpoulpi --add`: otwiera bieżący folder jako nową kartę w już uruchomionym GitPoulpi (Ustawienia > Uruchamianie z systemu, `gitpoulpi alias create gpa --add`). Puste: brak. Te same zasady nazw; tworzone razem z `ui.command_alias` przyciskiem **Utwórz**. |
| `ui.launcher_build` | `"current"` | Tylko w trybie deweloperskim (zob. `general.dev_mode`; tylko wtedy pokazywane w Ustawieniach > Uruchamianie z systemu, w przeciwnym razie ignorowane). `"current"`: skróty i alias polecenia uruchamiają kompilację, która je utworzyła. `"newest"`: uruchamiają najnowszą z `target/dist` i `target/release` checkoutu, wybieraną przy każdym kliknięciu, a uruchomienie którejkolwiek z nich nigdy ich nie przepisuje. Dla programu desktopowego `"newest"` wybiera między `desktop/target/dist` a `desktop/target/release`, nigdy kompilację terminalową. |

**Wyszukiwanie awatarów**

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Kolejność wyszukiwania: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Host GitLab jest odpytywany tylko przez podłączony profil. |

**Wartości domyślne Mermaid** (`log --format mermaid`; Kopiuj jako gitGraph Mermaid w Logu zapamiętuje wybory z okna)

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Poziom szczegółów funkcji Kopiuj jako gitGraph Mermaid w Logu: `structure`, `refs`, `subjects`, `full` (zapamiętywany z okna; domyślny dla `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Kierunek tego grafu: `lr` (od lewej do prawej) lub `tb` (od góry do dołu). |
| `ui.mermaid_fence` | `false` | Opakowuje skopiowany skrypt Mermaid w blok kodu `mermaid`. |
| `ui.mermaid_subject_width` | `40` | Opisy commitów są przycinane do tylu znaków w identyfikatorach Mermaid (`subjects`, `full`). |

## `[editor]`

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `editor.tab_size` | `4` | Kolumn na tabulator, od 1 do 8 (edytor i diffy). |
| `editor.eol` | `"auto"` | Koniec linii zapisywany przez wbudowany edytor: `auto` (zachowaj z pliku), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Kolory języka w edytorze. |
| `editor.line_numbers` | `true` | Numery linii w edytorze i diffach. |
| `editor.follow_selection` | `true` | Gdy edytor jest otwarty, zaznaczenie innego pliku w prawym panelu otwiera go także w edytorze, po zapytaniu o zapisanie niezapisanych zmian. Plik, którego nie można edytować, otwiera się w zwykłym widoku; plik z commita opuszcza edytor na rzecz swojego diffa. |

## `[git]`, `[credentials]`, `[ssh]`

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `git.pull_mode` | `"merge"` | Co robi Pull (przycisk, `Ctrl+G p`, `Git: Pull`): `merge` (fast-forward, gdy możliwy), `ff_only`, `rebase`. Zawsze jawnie przekazywane gitowi. Dawne `fetch_all` jest czytane jako `merge`. |
| `git.push_behavior` | `"direct"` | `direct` wypycha do domyślnego zdalnego repozytorium; `ask` najpierw pokazuje menu zdalnych repozytoriów. |
| `git.push_group_preflight` | `true` | Przed pushem gałęzi do kilku zdalnych sprawdza najpierw każdy cel (`ls-remote`, plus fetch tego zdalnego tylko wtedy, gdy się różni), więc problem na późniejszym zdalnym wychodzi przed pierwszym pushem. |
| `git.commit_graph_maintenance` | `true` | Utrzymuje aktualny plik commit-graph gita (`objects/info/commit-graph`, jedyny plik, który czyta też libgit2) każdego otwartego repozytorium: demon zapisuje go przez `git commit-graph write --reachable --changed-paths`, gdy go brakuje lub nie ma w nim wierzchołka którejś gałęzi (nowe commity, fetch), kilka sekund po żądaniu dotyczącym repozytorium, z niskim priorytetem, jeden zapis naraz, nigdy wbrew blokadzie innego zapisującego. Respektuje `core.commitGraph = false`. `false`: GitPoulpi nigdy go nie zapisuje. Domyślnie włączone, bo git sam domyślnie utrzymuje ten plik (`gc.writeCommitGraph`), a jest to pamięć podręczna, nie ustawienie: nic w twojej konfiguracji się nie zmienia. Na żywo. |
| `git.merge_fast_forward` | `"never"` | Co robi merge, który sam uruchamiasz (menu gałęzi, przeciągnięcie, paleta, `gitpoulpi merge`), gdy gałąź dałoby się przewinąć fast-forward: `never` zawsze tworzy merge commit (`--no-ff`), `allowed` robi fast-forward, gdy się da (domyślne zachowanie gita, obowiązuje `merge.ff`), `only` robi fast-forward albo odmawia. Własny wybór repozytorium (Ustawienia > Opcje: merge, `merge_fast_forward` w jego `repo-state.toml`) wygrywa; flagi CLI `--ff`, `--no-ff` i `--ff-only` wygrywają z obiema. Na żywo. |
| `git.default_encoding` | `"utf-8"` | Kodowanie tekstu, który **nie** jest poprawnym UTF-8 (zawartość plików, blame, diffy, opisy commitów bez nagłówka `encoding`): dowolna etykieta WHATWG (`windows-1252`, `shift_jis`, ...). Tylko do wyświetlania; staging nigdy nie koduje ponownie. Repozytorium może to nadpisać. |
| `git.lfs_enabled` | `true` | Pokazuje i obsługuje Git LFS. Repozytorium może to nadpisać. Zob. [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Przed pull lub push repozytorium używającego LFS instaluje jego filtry LFS / hook pre-push (`git lfs install --local`, tylko to repozytorium), gdy ich brakuje. Zob. [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Nieużywane*: `core.autocrlf` / `core.eol` repozytorium to własne ustawienia gita, edytowane w Ustawieniach > Git i kodowanie (lub przez `gitpoulpi repo-config`). To samo dotyczy `core.fsmonitor` i `core.untrackedCache` (przełączniki tej strony zapisują `true` albo usuwają klucz). |
| `credentials.https_mode` | `"credential_helper"` | Uwierzytelnianie HTTPS dla fetch, pull, push, clone: `credential_helper` (gita), `prompt` (ignoruje menedżery poświadczeń; git pyta w terminalu, więc w demonie działającym w tle kończy się niepowodzeniem), `none` (tylko publiczne zdalne repozytoria). Dawne wartości `encrypted_file` są czytane jako `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Typ tworzony przez *Generuj parę kluczy*: `ed25519`, `rsa` (4096 bitów), `ecdsa` (NIST P-256); plik to `gitpoulpi_<type>`. Samo SSH zawsze używa twojego ssh-agent i konfiguracji ssh. |
| `ssh.private_key_path`, `ssh.public_key_path` | nieustawione | Zapisywane przez *Generuj parę kluczy*. Gdy ustawiono `ssh.private_key_path`, fetch, pull, push i clone uruchamiają git z `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` robi to samo (ssh wybiera pasujący klucz agenta), gdy ścieżka prywatna jest pusta. Wygrywa `GIT_SSH_COMMAND`/`GIT_SSH` w środowisku lub `core.sshCommand` w konfiguracji git (przypięcie dla repozytorium, `gitpoulpi ssh-command set --key`). Czytane przed każdym transferem, więc zmiany działają od następnego. |

## `[git_backend]` (która implementacja wykonuje pracę gita)

Ustawienia > **Backend gita**. Na żywo: demon czyta te klucze przy każdym żądaniu,
więc zmiana działa od następnej operacji bez restartu (flaga `--backend`, z którą
uruchomiono demona, nadal wygrywa dla głównego backendu).

```toml
[git_backend]
main = "system-git"           # brak: general.default_backend, w przeciwnym razie libgit2

[git_backend.operations]
status = "libgit2"            # brak lub "inherit": główny backend
```

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `git_backend.main` | nieustawione (libgit2) | `libgit2` (w procesie, bez procesu przy większości odczytów; to, czego nie potrafi zrobić dokładnie tak jak git, nadal przekazuje programowi `git`), `system-git` (zainstalowany `git`) lub `wsl` (git w dystrybucji WSL, tylko Windows, zob. [Git w WSL](#git-w-wsl)). Starsze słowa `git2` i `system` są akceptowane. |
| `git_backend.wsl_distro` | `""` | Dystrybucja WSL, w której `wsl` uruchamia git, tak jak nazywa ją `wsl --list`; puste: domyślna dystrybucja WSL. Wartość własna repozytorium wygrywa. |
| `git_backend.operations.repository` | `"inherit"` | Otwieranie i tworzenie repozytoriów (repozytorium jeszcze nie ma, więc własny wybór repozytorium nie obowiązuje). |
| `git_backend.operations.status` | `"inherit"` | Status i stan rebase. libgit2 nadal używa `git` w repozytorium LFS i w trakcie rebase. |
| `git_backend.operations.log` | `"inherit"` | Log, opisy commitów i statystyki, reflog, nazwy z mailmap. libgit2 nadal używa `git` dla logu z filtrem ścieżki. Łączną liczbę commitów ustala `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Diffy. libgit2 nadal używa `git` dla diffów drzewa roboczego i indeksu w repozytorium LFS. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Zawartość plików, listy drzew, wyszukiwanie w drzewie, listy wskaźników LFS. |
| `git_backend.operations.refs` | `"inherit"` | Listy gałęzi, tagów, zdalnych, stashy, worktree i submodułów; wyszukiwanie rewizji, bazy merge, ahead/behind. |
| `git_backend.operations.conflicts` | `"inherit"` | Listy konfliktów i etapy, przewidywanie konfliktów. Gdy konflikty już są, ich wypisywanie i trójstronny merge pliku używają `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, odrzucanie zmian. Fragmenty i wiersze, a także wszystko w repozytorium LFS, używają `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Przy hookach commita albo przy kończeniu merge, cherry-pick lub revert libgit2 przekazuje commit do `git`. |
| `git_backend.operations.branches` | `"inherit"` | Tworzenie, zmiana nazwy, usuwanie, ustawianie upstreamu, fast-forward. Fast-forward wybranej gałęzi, a także wszystko w repozytorium LFS, używa `git`. |
| `git_backend.operations.tags` | `"inherit"` | Tworzenie, usuwanie, adnotowanie i przesuwanie tagów. |
| `git_backend.operations.reset` | `"inherit"` | Reset: libgit2 wykonuje tylko `soft`; `mixed` i `hard` zawsze używają `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword i amend. |
| `git_backend.operations.config` | `"inherit"` | Konfiguracja git repozytorium, jego polecenie SSH, adresy URL zdalnych (zdalne bez adresu URL używa `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Migawki historii cofania; sama historia cofania najpierw próbuje libgit2, niezależnie od wyboru. |

Każdy klucz `git_backend.operations.*` powyżej przyjmuje `inherit`, `libgit2`, `system-git` lub `wsl` (tylko Windows).

Rodziny, które wykonuje tylko program git, przyjmują `inherit`, `system-git` lub `wsl` (tylko Windows); `libgit2` jest akceptowany, ale nigdy za nie nie odpowiada. `inherit` używa backendu głównego, gdy jest on programem git (`system-git` lub `wsl`), w przeciwnym razie `system-git`.

| Klucz | Domyślnie | Co obejmuje |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, sprawdzanie zdalnych repozytoriów i zdalne refy. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, checkout gałęzi śledzącej, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick i revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktree. |
| `git_backend.operations.submodules` | `"inherit"` | Submoduły. |
| `git_backend.operations.rewrite` | `"inherit"` | Przepisywanie historii, dzielenie commitów, zmiany mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Pliki łatek, `git am`, odrzucanie hunków. |
| `git_backend.operations.file_history` | `"inherit"` | Historia pliku. |
| `git_backend.operations.patch_ids` | `"inherit"` | Równoważność patch-id (`git cherry`). Patch-id z libgit2 nie jest tym, który porównuje git. |
| `git_backend.operations.remotes` | `"inherit"` | Dodawanie, zmiana nazwy i usuwanie zdalnych repozytoriów. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Rozwiązywanie konfliktów. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Częściowy checkout (sparse checkout). |
| `git_backend.operations.file_edits` | `"inherit"` | Zmiany ignore, atrybutów i końców linii, usuwanie plików. |
| `git_backend.operations.recovery` | `"inherit"` | Przerwane operacje, blokada indeksu, utracone commity. |

`gitpoulpi config set` odrzuca `wsl` poza Windows; plik, który go wymienia (zsynchronizowany z komputera z Windows), nadal się wczytuje, a tam tę pracę wykonuje systemowy git. Opcja `--backend` zna tylko `git2` i `system`.

Repozytorium nadpisuje je w swoim `repo-state.toml` (`[preferences.git_backend]`,
ten sam kształt). Od najsilniejszego: wybór repozytorium dla danej operacji,
`main` repozytorium, globalny wybór dla operacji, globalny `main`.

### Git w WSL

`wsl` uruchamia git w dystrybucji Linuksa w Podsystemie Windows dla systemu Linux. Potrzebuje WSL, dystrybucji i gita 2.34 lub nowszego w niej; w przeciwnym razie każda operacja wysłana tam kończy się błędem z komunikatem, czego brakuje, a Ustawienia nie oferują tego wyboru. GitPoulpi uruchamia jeden `wsl.exe` na dystrybucję dla wszystkich swoich poleceń gita (uruchomienie `wsl.exe` kosztuje znacznie więcej niż większość poleceń gita), w którym działa mały pomocnik kopiowany przy pierwszym użyciu do `~/.cache/gitpoulpi/` w dystrybucji. Działają zarówno dystrybucje WSL 1, jak i WSL 2: GitPoulpi rozmawia tylko z `wsl.exe`. Dla repozytorium na dysku Windows WSL 1 jest zwykle szybszy dla gita (czyta dysk bezpośrednio, a WSL 2 idzie przez warstwę udostępniania plików); dla repozytorium we własnym systemie plików dystrybucji szybszy jest WSL 2.

| Temat | Co się dzieje |
|---|---|
| Ścieżki | Ścieżki Windows zamieniają się na ścieżki WSL i z powrotem: `C:\x` to `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (lub `\\wsl$\...`) to `/x` w tej dystrybucji. Repozytorium w innej dystrybucji lub na udziale sieciowym jest nieosiągalne. |
| Końce linii | Git dla Windows zwykle ustawia `core.autocrlf` we własnej konfiguracji, której Git w WSL nie czyta. Dla drzewa roboczego na dysku Windows GitPoulpi przekazuje Gitowi w WSL windowsowe `core.autocrlf` i `core.eol` jako jego konfigurację systemową, żeby oba widziały te same pliki; twój `~/.gitconfig` w WSL i konfiguracja samego repozytorium nadal wygrywają. |
| Tryby plików | Na dysku Windows pliki wyglądają dla Linuksa na wykonywalne; repozytoria utworzone przez Git dla Windows mają `core.filemode = false`, czego Git w WSL przestrzega. Repozytorium utworzone przez Git w WSL na dysku Windows dostaje tę samą odpowiedź od samego gita. |
| Jedna strona na repozytorium | Git dla Windows i Git w WSL zapisują w indeksie różne szczegóły plików, więc gdy jeden go odświeży, drugi czyta od nowa każdy plik. Trzymaj repozytorium po jednej stronie: Ustawienia i log ostrzegają, gdy operacje na indeksie repozytorium są podzielone między obie. |
| Zdalne repozytoria i konfiguracja | Wartości zapisane w konfiguracji repozytorium zachowują swój zapis, więc narzędzia Windows nadal mogą ich używać: zdalne dodane jako `C:\x\repo.git` takie zostaje, a Git w WSL sięga do niego przez przepisanie URL, które GitPoulpi przekazuje mu przy każdym poleceniu sieciowym (także postać `file:///C:/...` z Git LFS). Inne wartości konfiguracji ze ścieżkami Windows (pomocnik poświadczeń lub polecenie hooka, klucz podpisu, `lfs.url`) nie są tłumaczone. |
| Odświeżanie indeksu | Przed poleceniami, które ufają szczegółom plików w indeksie bez sprawdzania (`reset`, `read-tree`, `sparse-checkout`), GitPoulpi odświeża indeks dla Gita w WSL, żeby szczegóły zapisane przez Git dla Windows nie sprawiły, że odrzuci plik jako zmieniony. |
| Worktree | Worktree utworzone przez Git w WSL zapisuje w swoim pliku `.git` ścieżki Linuksa, za którymi narzędzia Windows nie podążą (i odwrotnie). |
| Reftable | Repozytorium w formacie reftable wymaga gita 2.45 lub nowszego w dystrybucji. |
| Poświadczenia | Git w WSL używa pomocnika poświadczeń z własnej konfiguracji. Aby współdzielić Menedżera poświadczeń Git dla Windows, ustaw w WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. Własne logowanie repozytorium ustawione w GitPoulpi nadal obowiązuje, a ścieżki programów są tłumaczone. |
| SSH | Własny `ssh`, klucze i agent dystrybucji. Plik klucza na dysku Windows zwykle jest tam odrzucany przez ssh (jego uprawnienia wyglądają na zbyt otwarte). |
| Hooki, LFS, podpisywanie | Hooki działają w Linuksie (z narzędziami Linuksa); Git LFS wymaga `git-lfs` zainstalowanego w dystrybucji; podpisywanie używa `gpg` lub ssh z dystrybucji. |

## `[[integrations]]` (hosting i trackery zgłoszeń)

Zapisywane przez Ustawienia > Integracje lub `gitpoulpi hosting integrations add`.
Każdy rodzaj ma klienta (tylko osobiste tokeny, bez OAuth).

```toml
[[integrations]]
id = "corp"                         # to, co przyjmuje --id; token jest zapisany pod integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # z niego wyprowadzany jest korzeń API
token_ref = "integration:corp"      # odwołanie, nigdy sam token
name = "Corp GitLab"                # opcjonalna nazwa wyświetlana
account = "me@example.com"          # opcjonalne, zob. niżej
enabled = true                      # false: pomijane przy dopasowaniu hosta
```

Serwer hostowany samodzielnie może działać po zwykłym http: `url = "http://localhost:3000"` zostaje
zapisany tak, jak go wpisano (schemat i port trafiają do każdego żądania, a zdalne repozytorium na tym hoście
pasuje do profilu). Token wysłany zwykłym http jest przesyłany bez szyfrowania, więc używaj
http tylko w sieci lokalnej lub zaufanej.

`kind` przyjmuje też `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` i `gerrit`
(Gitea i Forgejo dzielą jednego klienta; profil Forgejo domyślnie ma `https://codeberg.org`). Jira,
Trello, Linear, YouTrack i Redmine to wyłącznie trackery zgłoszeń; Gerrit służy tylko do przeglądu (jego zmiany to
pull requesty, nie ma zgłoszeń). Bitbucket Cloud nie ma trackera
zgłoszeń.

`account` to niesekretna tożsamość obok tokenu, pusta i pomijana dla większości
rodzajów: e-mail konta Atlassian dla `jira_cloud` i `bitbucket` (puste konto
Bitbucket oznacza token dostępu workspace lub repozytorium, wysyłany jako
Bearer), klucz API dla `trello`, nazwa użytkownika dla `gerrit` (token to jego hasło HTTP,
wysyłane jako HTTP basic). Sam token pozostaje jedynym sekretem. Dla
`azure_devops` `url` to `https://dev.azure.com/<organization>`; adres
`https://<organization>.visualstudio.com` jest czytany jako ta sama organizacja.
Dla `azure_devops_server` to korzeń kolekcji, np.
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (podłączone konto) i `ssh` (wybór klucza profilu) są zapisywane za
ciebie. Token pochodzi z `GITPOULPI_TOKEN_<ID>` (id wielkimi literami, znaki
niealfanumeryczne jako `_`), w przeciwnym razie z zapisanego tokenu, w
przeciwnym razie z twojego menedżera poświadczeń dla tego hosta, gdy używa go
tylko jeden profil (tylko profile GitHub i GitLab: inne rodzaje nigdy nie czytają
menedżera poświadczeń). Szczegóły: [Integracje z hostingiem i trackerami
zgłoszeń](hosting-integration.md). Dawna tabela `[[hosting]]` jest *nieużywana*.

Dla `local_markdown` (folder notatek Markdown jako źródło zgłoszeń) `url` to
folder, względny względem każdego repozytorium lub bezwzględny, a tokenu nie ma. Jego
opcjonalna tabela `[integrations.local]` ustawia `statuses` (kolejność kolumn tablicy,
domyślnie `todo`, `doing`, `done`), `done_status` (domyślnie `done`),
`reference_prefix` (`LOC` pokazuje `LOC-12`) i `me` (kogo oznacza „przypisane do mnie”).
Zob. [Zgłoszenia lokalne i Obsidian](local-issues.md).

### `git_https` (użyj tego konta dla gita przez HTTPS)

Opcjonalny klucz profilu hosta kodu, domyślnie `false` (i pomijany):

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull i push zdalnych https:// na gitlab.example.com logują się tym tokenem
```

Włączony sprawia, że każde repozytorium ze zdalnym adresem `https://` na hoście
profilu używa tokenu profilu dla gita zamiast systemowego menedżera poświadczeń
(bez okna Git Credential Manager). Pierwszeństwo, od najwyższego: własne
ustawienie HTTPS `repo-auth` repozytorium, potem ta wartość domyślna, potem
pomocniki systemowe. `gitpoulpi repo-auth show` podaje skuteczne źródło
(`https_source`: `repository`, `integration_default` albo `system`, oraz
`https_source_text`, na przykład `integration default: gitlab`). Obowiązują te
same odmowy co przy jawnym `repo-auth set --https integration:<id>`: token jest
wysyłany tylko do własnego hosta profilu i tylko przez `https`, a profil
wyłączony, niezaufany lub bez tokenu odmawia transferu zamiast wracać do
poświadczeń maszyny. Repozytorium, którego zdalne są ssh, na innym hoście lub na
zwykłym `http`, nie jest dotknięte. Tylko jeden profil na host może go mieć
włączonego: włączenie dla drugiego jest odrzucane (ręcznie edytowany plik z dwoma
jest czytany jako pierwszy w kolejności pliku, a `repo-auth show` ostrzega).
Ustaw go przez `gitpoulpi hosting integrations git-https <id> --enabled on|off`
albo w Ustawienia > Integracje (pole połączonego profilu). Repozytorium, które ma
też zdalne na innym hoście, powinno zachować jawne ustawienie `repo-auth`: przy
ustawieniu domyślnym ten drugi host nie dostaje od tego profilu żadnego
poświadczenia ani monitu.

### `[integrations.radar]` (listy obejmujące całe konto)

Opcjonalna tabela profilu hosta kodu (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; nie Bitbucket Cloud). Brak
oznacza, że każdy klucz jest wyłączony. Zapisywana przez `gitpoulpi hosting integrations radar`; czytana przez
`gitpoulpi hosting radar` i Radar, a edytowana w Ustawieniach > Integracje (blok Radar połączonego profilu).

```toml
[integrations.radar]
review_requests = true    # żądania czekające na mój przegląd, każde repozytorium
open_requests = false     # każde otwarte żądanie moich przestrzeni nazw
include_drafts = false    # zachowaj szkice żądań na tych listach
assigned_issues = true    # otwarte zgłoszenia przypisane do mnie, każde repozytorium
namespaces = ["acme", "orbit/products"]  # jeden wpis na wiersz w Ustawieniach; puste = bez limitu
namespaces_regex = false  # true: każdy wpis to wyrażenie regularne dla pełnej ścieżki repozytorium
review_mode = "ask"       # ask | clone | api
```

| Klucz | Domyślnie | Znaczenie |
|---|---|---|
| `review_requests` | `false` | Otwarte żądania, które proszą o twój przegląd, niezależnie od tego, czy repozytorium jest sklonowane |
| `open_requests` | `false` | Każde otwarte żądanie twojej własnej przestrzeni nazw i każdej organizacji lub grupy, do której należysz (albo z `namespaces`), nigdy „wszystko, co widzi token” |
| `include_drafts` | `false` | Szkice żądań są pomijane na tych listach, chyba że to jest włączone |
| `assigned_issues` | `false` | Otwarte zgłoszenia przypisane do ciebie, każde repozytorium |
| `namespaces` | `[]` | Które repozytoria zachowuje każda lista (żądania do przeglądu, przypisane zgłoszenia, otwarte żądania); puste oznacza brak limitu, a `open_requests` przeszukuje wtedy twoją własną przestrzeń nazw plus każdą, do której należysz (GitHub: przeszukiwanych jest najwyżej 12, GitLab: 10 grup i 10 własnych projektów, Gitea, Forgejo i Gerrit: 10). Wpis pasuje do pełnej ścieżki repozytorium (`grupa/podgrupa/projekt`, w Azure DevOps `Projekt/repo`, w Bitbucket Data Center `KLUCZ/repo`), gdy jest jej równy albo jest jej prefiksem kończącym się na `/`: `orbit` zachowuje `orbit/products/x`, nie `orbitx/y`; wielkość liter jest ignorowana. Ustawienia pokazują jeden wpis na wiersz; starszy plik może zawierać jeden ciąg rozdzielony przecinkami (`"orbit, formation"`), który nadal się wczytuje i jest zapisywany z powrotem jako lista |
| `namespaces_regex` | `false` | Czyta każdy wpis `namespaces` jako wyrażenie regularne dopasowywane do pełnej ścieżki repozytorium, tak jak ją zapisujesz (więc `^orbit/(products\|infra)/` zakotwicza na początku; bez `^` lub `$` pasuje w dowolnym miejscu ścieżki; dodaj `(?i)`, by ignorować wielkość liter). `open_requests` przeszukuje wtedy twoje członkostwa, a wyrażenia filtrują wiersze. Nieprawidłowe wyrażenie jest pokazywane pod polem w Ustawieniach i nie jest zapisywane; w ręcznie edytowanym pliku zostawia listy puste z notką |
| `review_mode` | `"ask"` | Co robi przegląd żądania z niesklonowanego repozytorium: `ask`, `clone` (sklonuj, potem przejrzyj) albo `api` (przejrzyj przez API hosta) |

Odpowiedzi są przez pięć minut buforowane dla każdego profilu w `radar-account.json` obok
`config.toml`; plik jest pamięcią podręczną i można go bezpiecznie usunąć.

### Magazyn zaufania (nie w `config.toml`)

To, czemu zaufano każdej integracji i każdemu profilowi AI z kluczem API (jego adres,
id konta, przypięty klucz certyfikatu, czy zezwolono na zwykłe http), leży w `trust.toml`
w prywatnym folderze danych dostępnym tylko dla użytkownika (`<data>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` w Windows, `~/.local/share/gitpoulpi/private/`
w Linuksie). Celowo nie jest częścią `config.toml`: kto może edytować
konfigurację, nie może poszerzyć zaufania przez jej edycję. Zmieniaj go przez
`gitpoulpi hosting integrations trust` i `gitpoulpi ai trust` (zob.
[kontrola bezpieczeństwa](hosting-integration.md#kontrola-bezpieczeństwa)); plik
jest przepisywany przez GitPoulpi, nie ręcznie.

## `[mcp]` (co mogą robić agenci AI)

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `mcp.allow_mutations` | `false` | Wyłączone: narzędzia MCP zmieniające cokolwiek są odrzucane; odczyty, `ui_*` i propozycje nadal działają. `true` pozwala agentom zmieniać repozytorium. |
| `mcp.mutation_allowlist` | `[]` | Niepusta: tylko te nazwy narzędzi mogą coś zmieniać (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: odrzuca narzędzia `ui_*`, które poruszają twoim oknem (nie `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (okno pokazuje znacznik do potwierdzenia), `auto` (stosowane, chyba że jesteś zajęty), `off`. `--ui-control` w poleceniu serwera nadpisuje to dla danego agenta. Dotyczy też `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Zezwala na `ui_propose_*` / `gitpoulpi ui propose`: wstępnie wypełnione okna, które potwierdzasz sam. |
| `mcp.allow_history_purge` | `false` | Tylko w `config.toml` (bez wiersza w Ustawieniach). `true` udostępnia agentom narzędzie `rewrite_purge` (nadal wymaga `allow_mutations`). Wyłączone, agent w ogóle nie widzi tego narzędzia: purge usuwa na stałe starą historię przepisania, jego cofnięcie i jego reflogi. CLI i TUI nie podlegają tej blokadzie. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (i jego alias `gitpoulpi-mcp`) odmawia startu, z komunikatem wskazującym ten klucz. Ustawienia > Agenci i MCP > *Serwer MCP*. Czytane, gdy agent uruchamia serwer. |
| `mcp.bind` | `"127.0.0.1:8808"` | Adres, na którym nasłuchuje `--http`, gdy żadnego nie podasz (`--http ADDR` / `--bind` wygrywają). Tylko pętla zwrotna, chyba że `--allow-remote`. Puste lub dawne `"stdio"` oznaczają wartość domyślną. Ustawienia > Agenci i MCP > *Port serwera MCP* edytuje port i zachowuje host. |
| `mcp.http_auth` | `true` | `--http` odpowiada tylko na żądanie z `Authorization: Bearer <token>` (token z `gitpoulpi mcp token`). `false` usuwa sprawdzanie; serwer ostrzega wtedy na stderr, a `--allow-remote` jest odrzucane. Ustawienia > Agenci i MCP > *Uwierzytelnianie HTTP*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (certyfikat generowany raz w prywatnym folderze danych, jego odcisk SHA-256 jest wypisywany przy starcie) lub `files` (`tls_cert` i `tls_key`). Przy włączonym TLS serwer sam kończy TLS i nie istnieje żaden zwykły nasłuch. Ustawienia > Agenci i MCP > *TLS*. |
| `mcp.tls_cert` | `""` | Łańcuch certyfikatów PEM używany z `tls = "files"`. |
| `mcp.tls_key` | `""` | Klucz prywatny PEM używany z `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Oświadczasz, że szyfrowanie zapewnia tunel lub zwrotne proxy przed punktem końcowym. Z wnętrza serwera nie da się tego sprawdzić, więc `--allow-remote` bez TLS wymaga tego ustawienia. Odcinek między proxy a serwerem jest w tej sieci zwykłym tekstem. Ustawienia > Agenci i MCP > *Za tunelem lub zwrotnym proxy*. |
| `mcp.allow_sensitive_staging` | `false` | Tylko w `config.toml`. Wyłączone: narzędzia MCP do dodawania do poczekalni nie oferują `allow_sensitive`, a dodanie, które objęłoby oznaczony plik (zob. `[privacy]`), jest odrzucane z komunikatem mówiącym agentowi, by zapytał ciebie. Włączone: agent może przekazać `allow_sensitive`. CLI i TUI nie są przez to bramkowane: pytają ciebie. |

`allow_mutations`, `mutation_allowlist` i `allow_ui` bramkują tylko serwer MCP;
CLI to twoja własna powłoka i nie jest przez nie bramkowane. Zob. [MCP
i agenci](mcp-and-agents.md#uprawnienia).

## `[ai]` (wbudowane AI, domyślnie wyłączone)

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `ai.enabled` | `false` | Przełącznik. Wyłączone: nigdzie nie widać niczego z AI i nic nie jest wysyłane. |
| `ai.default_profile` | `"default"` | Id profilu, którego używają akcje niewskazujące żadnego. |
| `ai.global_instructions` | `""` | Tekst dodawany do promptu każdej akcji. Może używać `${repo}`, `${uilang}`, ... (zob. [AI > Zmienne promptu](ai.md#zmienne-promptu)); to samo dotyczy instrukcji akcji i repozytorium. |
| `ai.actions.<action>.profile` | `""` | Profil dla jednej akcji; puste = domyślny. Akcje: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Obszar roboczy (`workspaces.toml`, `[workspace.ai_instructions]` i `[workspace.ai_overrides.<action>]`) i repozytorium mogą te instrukcje uzupełnić lub zastąpić: zob. [AI](ai.md#instrukcje). |
| `ai.actions.<action>.instructions` | `""` | Tekst dodawany tylko dla tej akcji. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` lub `no`: czy lokalny agent szkicu przeglądu kodu pracuje wewnątrz repozytorium w tym przebiegu, nadpisując `workdir` profilu AI. Repozytorium może mieć własną wartość (`gitpoulpi ai review-context --repo`). Zob. [AI > Kontekst przeglądu](ai.md#kontekst-przeglądu). |
| `ai.review.include_claude_md` | `true` | Przekaż szkicowi przeglądu kodu plik `CLAUDE.md` repozytorium (katalog główny, odczytany w gałęzi, do której zmierza żądanie; obcinany przy 200 KB). |
| `ai.review.include_agents_md` | `true` | To samo dla `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Jeszcze jeden plik dla szkicu przeglądu kodu: ścieżka względem katalogu głównego repozytorium, ścieżka bezwzględna albo link do pliku na hoście kodu (czytany przez pasujący profil integracji, inaczej anonimowo). Wszystkie pliki razem są obcinane przy 200 KB. |
| `ai.privacy.redact_secrets` | `true` | Zastępuje każdy sekret rozpoznany przez skaner w żądaniu (token, blok klucza prywatnego, hasło w URL, wartość `password = ...` wyglądającą na losową) przez `[REDACTED:<rule>]`, zanim żądanie wyjdzie. Ustawienia > AI pokazują czerwone ostrzeżenie, gdy jest wyłączone. |
| `ai.privacy.exclude_sensitive_files` | `true` | Pomija w wysyłanym diff każdego pliku pasującego do `privacy.sensitive_patterns`. Lokalny agent pracujący w folderze repozytorium nadal może sam czytać pliki: zob. [AI > Prywatność](ai.md#prywatność). |
| `ai.limits.conflict_bytes` | `40000` | Najwięcej bajtów, jakie może mieć jeden konflikt merge (jego bloki bazowy, bieżący i przychodzący razem), gdy wysyła go „Zasugeruj rozwiązanie”. Powyżej limitu GitPoulpi nie kończy się błędem: ostrzega i oferuje *Wyślij mimo to* (tylko to żądanie), *Otwórz ustawienie* i *Anuluj*; konflikt nigdy nie jest obcinany. Limit to własne zabezpieczenie GitPoulpi, a nie limit modelu: podnieś go, gdy twój model ma zapas. Utrzymywany między 1000 a 50000000; ustawiany w Ustawienia > AI > Limity. Pozostałe limity poniżej działają tak samo i wszystkie są w tej grupie. |
| `ai.limits.diff_bytes` | `200000` | Najwięcej bajtów diffa, jakie może nieść opis commita, wyjaśnienie, nazwa stasha, opis pull requesta, plan commitów lub podział commita, oraz całego diffa przeglądu kodu. Powyżej limitu nic nie jest obcinane po cichu: w TUI okno *Przekroczono limit AI* oferuje *Wyślij wszystko* (tylko to żądanie, nic nie obcięte), *Wyślij obcięte* (koniec jest pomijany, jak dawniej), *Otwórz ustawienie* i *Anuluj*; CLI i MCP obcinają i zgłaszają to w `truncated` (`--send-all` wysyła wszystko). Utrzymywany między 1000 a 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Najwięcej bajtów diffa jednego pliku w przeglądzie kodu. Powyżej limitu to samo pytanie i te same dwie odpowiedzi; *Wyślij obcięte* skraca ten plik z widoczną adnotacją. Ten sam zakres. |
| `ai.limits.review_text_bytes` | `200000` | Najwięcej bajtów opisu przeglądanego pull requesta. Powyżej limitu *Wyślij obcięte* ucina opis z adnotacją `[text cut]`. Ten sam zakres. |
| `ai.limits.review_threads_bytes` | `200000` | Najwięcej bajtów listy istniejących komentarzy przeglądu (podawanych, by model ich nie powtarzał). Powyżej limitu *Wyślij obcięte* ucina listę. Ten sam zakres. |
| `ai.limits.review_context_file_bytes` | `200000` | Najwięcej bajtów jednego pliku kontekstu projektu (`CLAUDE.md`, `AGENTS.md`, dodatkowy plik) podawanego przeglądowi kodu. Powyżej limitu *Wyślij obcięte* skraca plik z adnotacją. Ten sam zakres. |
| `ai.limits.review_context_bytes` | `200000` | Najwięcej bajtów wszystkich plików kontekstu razem. Powyżej limitu *Wyślij obcięte* skraca plik, który go przekracza, i pomija kolejne. Ten sam zakres. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Najwięcej bajtów wszystkiego, co przygotowywana odpowiedź (lub opis zgłoszenia) dostaje poza twoim własnym tekstem: elementu i jego rozmowy. Powyżej tego najpierw pomijane są najstarsze komentarze, a cięcie jest zgłaszane w `truncated`. Ten sam zakres co inne limity bajtów. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Najwięcej bajtów jednego pliku repozytorium podawanego do przygotowywanej odpowiedzi. Używane, gdy AI czyta repozytorium. Ten sam zakres. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Najwięcej bajtów mapy repozytorium podawanej do przygotowywanej odpowiedzi. Używane, gdy AI czyta repozytorium. Ten sam zakres. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Najwięcej trafień wyszukiwania zachowywanych na jeden termin przygotowywanej odpowiedzi. Używane, gdy AI czyta repozytorium. Utrzymywane między 1 a 200. |
| `ai.limits.hosting_reply_terms` | `8` | Najwięcej terminów, które przygotowywana odpowiedź wyszukuje. Używane, gdy AI czyta repozytorium. Utrzymywane między 1 a 50. |
| `ai.limits.<limit>_enabled` | `true` | Czy obowiązuje limit o tej samej nazwie, jeden klucz na każdy limit powyżej (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): pole wyboru tuż przed jego liczbą w Ustawienia > AI > Limity. `false` oznacza brak limitu dla tych danych: są wysyłane w całości, bez pytania, i nic nie jest zgłaszane jako obcięte (także w CLI i MCP). Liczba zostaje w pliku, więc `true` przywraca ten sam limit. Brak klucza oznacza `true`. |
| `ai.hosting_reply.base_prompt` | `""` | Prompt bazowy obu akcji pisania (`hosting_reply`, `issue_body`). Puste używa wbudowanego; tekst tutaj go zastępuje, a poziomy instrukcji nadal po nim następują. Edytowany w Ustawieniach > AI > Odpowiedzi na hoście. |
| `ai.hosting_reply.read_repository` | `false` | Czy „Pozwól AI czytać repozytorium” zaczyna zaznaczone. Domyślnie wyłączone: repozytorium jest czytane tylko wtedy, gdy zaznaczysz to przy danym użyciu. Lokalny agent lub profil API czyta je wtedy tak, jak opisano w [rozdziale o AI](ai.md#dostęp-do-repozytorium). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Zachowuje sesję lokalnego agenta między dwiema odpowiedziami, gdy jego harness to obsługuje. Działa, gdy AI może czytać repozytorium. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Jak długo kontekst repozytorium zbudowany na potrzeby odpowiedzi jest używany ponownie. Utrzymywane między 1 a 1440. Działa, gdy AI może czytać repozytorium. |
| `ai.sent_preview.<action>` | `true` | Jeden klucz na akcję (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): pokazuje „Co zostanie wysłane” przed wysłaniem żądania. „Nie pokazuj ponownie dla ...” w oknie zapisuje `false`; Ustawienia > AI > *Pokazuj, co zostanie wysłane, przed...* włączają je z powrotem. `rewrite_script` i `rewrite_rules` są przyjmowane, ale nie mają skutku: okna przepisywania historii zawsze pokazują własny panel. `worktree_name` też jest przyjmowane bez skutku: wysyła tylko to, co wpisano w oknie Utwórz worktree, i nazwy lokalnych gałęzi. |

Własna tabela `[preferences.ai_review]` repozytorium (w jego `repo-state.toml` albo wpis repozytorium, które nie jest
sklonowane, w `remote-reviews.toml`) przyjmuje te same klucze, wszystkie opcjonalne, plus `no_extra_file = true`: brak
dodatkowego pliku dla tego repozytorium, cokolwiek mówi `ai.review.extra_file`. Nieustawiony klucz, nieustawiony
`extra_file` i brakujące `no_extra_file` dziedziczą wartość globalną; ustawienie `extra_file` na plik czyści
przełącznik i odwrotnie.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # puste = domyślny model rodzaju
base_url = ""           # puste = domyślny adres rodzaju (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # gdzie jest zapisany klucz API; nigdy sam klucz
command = ""            # tylko local_agent: dokładny program ("claude", alias, skrypt opakowujący, ścieżka)
harness = ""            # tylko local_agent: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; puste = wnioskowane z `command`
args = []               # tylko local_agent, np. ["-p", "--model", "haiku"]
run_mode = "headless"   # tylko local_agent: headless (domyślnie) | terminal (interaktywny ekran agenta w terminalu wirtualnym)
terminal_args = []      # tylko local_agent: argumenty trybu terminal (args zachowuje zestaw headless)
workdir = "default"     # tylko local_agent: default | dedicated | repository (default = folder dedykowany w trybie terminal, folder GitPoulpi w trybie headless)
timeout_secs = 0        # tylko local_agent: sekundy do zatrzymania agenta; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # tylko local_agent, opcjonalnie: zmienne ustawiane tylko dla tego procesu
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = jedna z własnych zmiennych GitPoulpi
```

`harness` wybiera podpowiedzi oferowane przez Ustawienia > AI (argumenty
headless, opcje, flagę i listę modeli, zmienne środowiskowe) niezależnie od
`command`; oba klucze są pomijane w pliku, gdy są puste. Wartości zmiennych
środowiskowych nigdy nie trafiają do logów i są ukrywane w Ustawieniach, gdy
wyglądają na sekrety.

Ustawienia > AI oferuje ustawienia wstępne dla `harness`/`command`/`args`/`env`
(popularne agenty CLI, z ich flagami headless, flagą modelu i przydatnymi
zmiennymi środowiskowymi) oraz dla `kind`/`base_url`/`model` (hostowani i lokalni
dostawcy HTTP); zob. [AI > Konfiguracja](ai.md#konfiguracja-ai).

Profil o nazwie *Default* jest tworzony, gdy żadnego nie ma. Stare pliki
`[[ai.presets]]` / `[ai.defaults]` są migrowane przy wczytaniu i zachowywane w
`[[ai.legacy_presets]]`. Reszta: [Wsparcie AI](ai.md).

## `[repos]`, `[session]`

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `repos.clone_root` | `""` | Folder, od którego zaczyna się okno Clone; puste = `%USERPROFILE%\source\repos` lub `~/src`. |
| `repos.clone_start_source` | `"last"` | Źródło, od którego otwiera się okno Clone: `last` (domyślnie, albo puste) = to, które pokazywało przy ostatnim zamknięciu, `url` = zawsze Klonuj z URL, albo id profilu integracji (`id` we wpisie `[[integrations]]`). Profil, którego nie ma, jest wyłączony lub niepołączony, wraca do Klonuj z URL. Samo ostatnie źródło to stan, trzymany w `clone-source.toml` w folderze konfiguracji, nie tutaj. |
| `repos.browse_root` | `""` | Folder, w którym otwiera się Przeglądaj; puste = ostatnio wybrany folder, potem katalog domowy. |
| `repos.show_hidden` | `false` | Selektor folderów pokazuje foldery ukryte (`Alt+H` przełącza i zapisuje). |
| `repos.show_siblings` | `false` | Lewe drzewo selektora folderów wypisuje też pozostałe foldery każdego otwartego poziomu, jako prawdziwą hierarchię (`Alt+S` przełącza i zapisuje). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Gdzie GitPoulpi przechowuje to, co pamięta o jednym repozytorium (filtry refów, stan zwinięć, osobisty wariant przepływu pracy, pamięć podręczna hostingu): `in_git_dir` = `<git dir>/gitpoulpi` (wspólne dla wszystkich worktree, nigdy nie widać w `git status`), `in_worktree` = `<repo>/.gitpoulpi` (jedyne miejsce, w którym zespół może zatwierdzić `workflow.toml`), `user_data` = `<folder danych systemu>/repos/<name>-<id>` (`%APPDATA%\GitPoulpi\data` w Windows, `$XDG_DATA_HOME/gitpoulpi` w Linuksie, `~/Library/Application Support/GitPoulpi` w macOS). Stara wartość `".gitpoulpi"` nadal oznacza `in_worktree`. Zmiana niczego nie przenosi z powrotem: dane znalezione w starym `<repo>/.gitpoulpi` są przenoszone na wybrane miejsce przy pierwszej potrzebie. |

## `[log]` (dziennik aplikacji)

To, co pokazuje karta Aplikacja Dziennika aktywności i co cytuje „Kopiuj diagnostykę”. Szczegóły: [Gdy coś się nie powiedzie](troubleshooting.md#gdy-coś-się-nie-powiedzie).

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `log.level` | `"info"` | Najbardziej szczegółowy wiersz, który jest zapisywany: `error`, `warn`, `info`, `debug` lub `trace`. Pole poziomu w Dzienniku aktywności go zmienia (i zapisuje tutaj). |
| `log.retention_days` | `7` | Liczba dni, przez które przechowywane są pliki dziennika, wliczając dzisiejszy: od 1 do 3650, czyli dziesięć lat (większa lub mniejsza wartość jest przycinana). Zawsze liczba dni, niezależnie od jednostki, w której pokazują ją Ustawienia. Starsze pliki są usuwane przy uruchomieniu GitPoulpi. Plik z jednego dnia ma też limit `log.max_file_mb`, więc najgorszy przypadek to około `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują `log.retention_days`: `days`, `weeks`, `months`, `years` albo `auto`. Tylko wyświetlanie, nigdy nie zmienia czasu przechowywania plików. Tydzień to 7 dni, miesiąc to 30 dni (nie miesiąc kalendarzowy, więc zawsze ta sama liczba dni) i rok to 365 dni. `auto` oraz konfiguracja zapisana przed pojawieniem się tego klucza wybierają największą jednostkę, która dzieli dni bez reszty (14 dni czyta się „2 tygodnie”, 45 dni „45 dni”). Jednostka, która nie dzieli dni (`retention_days = 10` z `weeks`), jest ignorowana i pokazywane są dni. Ustawienia zapisują oba klucze; starszy GitPoulpi ignoruje jednostkę i nadal czyta dni. |
| `log.max_file_mb` | `5` | Plik z jednego dnia jest przy tym rozmiarze rotowany do jednej kopii `.old`, więc dzień nigdy nie zajmuje więcej niż dwukrotność. |
| `log.max_file_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują rozmiar: `mib`, `gib` (1024 MiB) albo `auto`. Tylko wyświetlanie: rozmiar to zawsze `max_file_mb` MiB, od 1 do 1024. |
| `log.timings` | `true` | Karta Operacje git Dziennika aktywności pokazuje, jak długo trwała każda operacja (`Push - 123 ms`: otwarcie repozytorium, odświeżenie, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). Czasy mierzy okno, od żądania do odpowiedzi demona, więc obejmują drogę IPC tam i z powrotem. Wyłączone ukrywa czasy i wpisy udanych operacji. Niepowodzenia są zawsze wypisane. |
| `log.extended` | `false` | „Rozszerzone logowanie”: karta Operacje git wypisuje też operacje w tle (okresowe odświeżanie odpytujące o status, auto-fetch) z ich czasami. Zawsze trafiają one do dziennika aplikacji na poziomie `debug`. |
| `log.git_timings` | `false` | „Pokazuj czasy git w dzienniku aktywności”: każde wywołanie gita z okna jest wypisywane z backendem, który je wykonał (`git2`: libgit2, z systemowym gitem w tle dla tego, czego libgit2 nie robi; `system`: systemowy git; `wsl`: git w WSL), każdym procesem git z gitem, który go uruchomił (`system git` lub `wsl`), jego argumentami i czasem trwania, czasem w procesie, operacją, do której należy, i drogą tam i z powrotem. Każde wywołanie to wiersz dziennika aplikacji (karta Aplikacja Dziennika aktywności); karta Operacje git dostaje jeden wpis na akcję (jej wywołania) i jeden na odświeżenie po akcji (czas od odpowiedzi na akcję do odrysowania, podzielony na oczekiwanie, odczyty i rysowanie, a potem każdy odczyt). Czas procesu liczy się do startu następnego, więc obejmuje odczyt jego wyjścia. Działa na żywo. |
| `log.commit_count` | `"system-git"` | Jak pasek stanu ustala łączną liczbę w `wczytane / łącznie`. `"system-git"` uruchamia `git rev-list --count` (jeden proces, zwykle najszybciej: git czyta plik commit-graph). `"libgit2"` liczy w procesie przez revwalk libgit2 i niczego nie uruchamia: wybierz go tam, gdzie uruchamianie procesu jest wolne; przy 50 000 commitów trwa to w tle około 200 ms zamiast 12 ms, ale żaden proces nie jest uruchamiany. `"off"` nigdy nie liczy: pasek pokazuje tylko wczytane commity. Działa na żywo. Liczenie z filtrem ścieżki zawsze używa systemowego gita. |
| `log.use_mailmap` | `true` | Pokazuje każdego autora tak, jak nazywa go `.mailmap` repozytorium (i `mailmap.file`) w Logu, w blame i w historii pliku: demon prosi git o `%aN`/`%aE` (backend systemowy) albo sam stosuje te same pliki (backend libgit2), więc odpowiedź jest taka sama. Zapisane commity się nie zmieniają i nic nie jest przepisywane. Wyszukiwanie w Logu po autorze dopasowuje nazwy w takiej postaci, w jakiej są pokazywane. Działa na żywo; Log wczytuje się ponownie w ciągu 2 s odpytywania. |

Pliki nazywają się `gitpoulpi-YYYY-MM-DD.log` i leżą w folderze stanu systemu (`~/.local/state/gitpoulpi/logs` w Linuksie; `<cache>\logs` w Windows i macOS; `<config>/cache/logs` przy `GITPOULPI_CONFIG_DIR`). Tokeny, hasła i nagłówki `Authorization` są maskowane, zanim cokolwiek zostanie zapisane.

## `[search]` (wyszukiwanie w obszarze roboczym)

To, co przeszukuje `gitpoulpi search` (i jego narzędzie MCP). Szczegóły: [Obszary robocze i wyszukiwanie w CLI](cli-reference.md#obszary-robocze-i-wyszukiwanie).

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `search.commit_limit` | `200000` | Commity (od najnowszego, ze wszystkich gałęzi, gałęzi zdalnych i tagów), których opisy indeks wyszukiwania trzyma w pamięci dla każdego repozytorium, około 100 bajtów plus opis każdego. Dłuższa historia jest tu ucinana, a odpowiedź mówi, że jest `partial`. `0` wyłącza wyszukiwanie commitów (gałęzie, tagi, stashe i worktree nadal są przeszukiwane). Czytane na żywo: następne wyszukiwanie uwzględnia zmianę. |

## `[rewrite]` (przepisywanie historii)

To, czego pilnuje `gitpoulpi rewrite` i warsztat przepisywania historii. Szczegóły: [Przepisywanie historii](history-rewrite.md).

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Gałęzie (nazwy albo wzorce, w których `*` pasuje do dowolnego tekstu), które przepisanie zostawia w spokoju, gdy są już wypchnięte, chyba że uruchomienie je wymienia (`--include-protected BRANCH`; `--include-all-protected` przy wypchnięciu; pole wyboru przy każdej gałęzi w warsztacie). Dochodzą do baz, które `workflow.toml` repozytorium oznacza jako `protected`. Wypchnięcie przepisania pomija je tak samo. To własna ochrona GitPoulpi: o przyjęciu force push nadal decyduje ochrona gałęzi po stronie hosta. Czytane na żywo: następny podgląd stosuje zmianę. |
| `rewrite.external_scripts` | `["shell"]` | Jakich zewnętrznych języków skryptów może używać reguła Skrypt: dowolne z `"shell"` (bash lub sh; pwsh albo powershell dla skryptów PowerShell), `"python"`, `"lua"` (zainstalowany Lua; wbudowany Lua jest zawsze włączony i nie potrzebuje wpisu). **Skrypt zewnętrzny nie działa w piaskownicy: działa z twoimi uprawnieniami.** Język, którego nie ma na liście, jest w warsztacie wyszarzony, a CLI, MCP i demon go odmawiają (`scripts_disabled`). Nawet przy wpisie skrypt zewnętrzny pochodzący z repozytorium lub wspólnego przepisu działa dopiero po tym, jak mu zaufasz (`gitpoulpi rewrite script trust FILE` albo pytanie w warsztacie); zaufanie jest powiązane z hashem zawartości skryptu, więc zmieniony skrypt pyta ponownie. Pythona włączysz, edytując `config.toml` (listy nie da się ustawić przez `config set`): `[rewrite]`, a potem `external_scripts = ["shell", "python"]`. Czytane na żywo. |
| `rewrite.script_timeout_ms` | `5000` | Ile czasu skrypt zewnętrzny ma na odpowiedź dla jednego commita. Po przekroczeniu całe drzewo procesów jest zabijane, a przepisanie kończy się błędem (`script_failed`, z nazwą commita); nic się nie przesunęło. `0` jest czytane jako wartość domyślna. Czytane na żywo. |
| `rewrite.script_timeout_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują ten limit czasu: `milliseconds`, `seconds` albo `auto`. Tylko wyświetlanie: limit to zawsze `script_timeout_ms` milisekund. Ustawienia przyjmują od 1 do 600000 (dziesięć minut); `0` nadal jest czytane jako wartość domyślna. Czytane na żywo. |
| `rewrite.script_total_timeout_s` | `3600` | Ile może trwać w sumie jeden przebieg skryptu zewnętrznego. `0` jest czytane jako wartość domyślna. Czytane na żywo. |
| `rewrite.script_total_timeout_unit` | `"auto"` | Jednostka, w której Ustawienia pokazują ten limit czasu: `seconds`, `minutes`, `hours` albo `auto`. Tylko wyświetlanie: limit to zawsze `script_total_timeout_s` sekund. Ustawienia przyjmują od 1 do 86400 (doba); `0` nadal jest czytane jako wartość domyślna. Czytane na żywo. |

## `[updates]` (szukanie nowszego wydania)

Co robi znaczek wersji na pasku tytułu w sprawie nowszych wydań. Szczegóły: [Aktualizacje](updates.md).

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` raz dziennie, w tle, pyta GitHub, czy istnieje nowsze wydanie, i zamienia znaczek wersji w `vX.Y.Z dostępna`. `"auto"` dodatkowo sam pobiera i przygotowuje aktualizację, gdy ta kompilacja pochodzi z archiwum wydania (przed ponownym uruchomieniem nadal pyta); dla każdej innej kompilacji zachowuje się jak `"notify"`. `"off"` nigdy nie wysyła zapytań. Działa na żywo. |
| `updates.channel` | `"stable"` | `"stable"` uwzględnia tylko pełne wydania; `"prerelease"` oferuje też wersje kandydujące (`-rc.1`). Działa na żywo. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | `owner/name` na github.com, którego wydania są sprawdzane. Dopóki to repozytorium jest prywatne, GitHub odpowiada 404, chyba że dla github.com zapisano token (Ustawienia > Integracje); bez niego sprawdzenie cicho się nie udaje i zapisuje jeden wiersz w dzienniku aplikacji. |

Administrator może ustawić `mode`, `channel` (jako `release_channel`) i `repo`, oraz kilka dalszych opcji aktualizacji, w pliku polityki obowiązującej na całym komputerze albo w rejestrze Windows. Klucz ustawiony przez politykę wygrywa z `config.toml` i w Ustawieniach pokazuje się jako **Ustawione przez administratora**. `mode` w polityce to pułap: możesz wybrać niższą wartość, nigdy wyższą. Zob. [Dystrybucja w przedsiębiorstwie](enterprise-distribution.md#plik-polityki-i-rejestr).

## `[privacy]` (wrażliwe pliki)

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Wzorce ścieżek w stylu gitignore. Wzorzec bez `/` pasuje do nazwy pliku na dowolnej głębokości, z `/` do całej ścieżki (początkowe `/` kotwiczy go w korzeniu); `*` i `?` zostają w obrębie jednego folderu, `**` przechodzi przez foldery; `!` ponownie zezwala na to, co dopasował wcześniejszy wzorzec, a wygrywa ostatnie dopasowanie; wielkość liter jest ignorowana. Używane przez strażnika dodawania do poczekalni i przez `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Dodanie do poczekalni pliku pasującego do wzorca albo mającego w treści rozpoznany sekret najpierw pyta (TUI), jest odrzucane, chyba że podano `--allow-sensitive` (CLI), albo chyba że `mcp.allow_sensitive_staging` pozwala agentowi przekazać `allow_sensitive` (MCP). Pliki tekstowe do 1 MiB każdy i 32 MiB łącznie są czytane; pliki binarne są dopasowywane tylko po nazwie. Zob. [Stage i commity](staging-and-committing.md#wrażliwe-pliki). |

## `[conflict_prevention]` (listy gałęzi bazowych)

To, które gałęzie proaktywne wykrywanie konfliktów może uznać za bazę bieżącej gałęzi, jest listą wzorców (zob. [Rozwiązywanie konfliktów merge](merge-conflicts.md#zapobieganie-konfliktom)). Listy mogą mieć nazwy i być współdzielone; edytuje je Ustawienia > Zapobieganie konfliktom.

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `conflict_prevention.default_list` | `""` | Nazwa listy, której używa repozytorium bez własnej listy. Puste albo nazwa, której żadna lista nie ma, oznacza wbudowane `**` (każda gałąź). Czytane ponownie przy każdym sprawdzeniu, więc zmiana działa w otwartych repozytoriach bez restartu. |
| `conflict_prevention.lists` | brak | Nazwane listy, po jednej tabeli: `[conflict_prevention.lists.release]` z `patterns = ["origin/release/**", "!origin/release/old"]`. Pusta `patterns` dopuszcza każdą gałąź. Edycja listy działa w każdym repozytorium, które z niej korzysta. |

Którą listę repozytorium śledzi, jest w jego `repo-state.toml` (poniżej). Kolejność: własne wzorce repozytorium, potem nazwana lista, którą śledzi, potem `default_list`, potem `**`.

## `[installation]` (jeden wpis na każde GitPoulpi na tym komputerze)

Kilka instalacji może dzielić jeden `config.toml` (pakiet, repozytorium deweloperskie, kompilacja cargo, rozpakowane archiwum). Każda jest rozpoznawana po swoim folderze (16-cyfrowy identyfikator szesnastkowy) i trzyma własny wygląd i nazwy w `[installation.settings.<id>]`, więc kolor lub aliasy jednej instalacji nigdy nie zmieniają innej. Nikt nie jest instalacją główną, dopóki jej nie wybierzesz; instalacja główna ma nazwy skrótów `GitPoulpi` bez dopisków oraz wspólne klucze `ui.logo_color`, `ui.command_alias` i `ui.command_alias_add`, które czytają starsze wersje. Zapisywane przez samo GitPoulpi (i `set_installation_in_file`), nie przez `config set`.

| Klucz | Domyślnie | Wartości i działanie |
|---|---|---|
| `installation.primary` | brak | Identyfikator instalacji głównej. Brak: nikt. |
| `installation.settings.<id>` | brak | Jedna tabela na instalację: `path` (jej folder, odświeżany po przeniesieniu), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informacyjnie), `name` (nazwa programu uruchamiającego, `GitPoulpi (<label>)`, zamrożona przy pierwszym uruchomieniu), `desktop_name` (nazwa programu uruchamiającego aplikacji desktopowej; puste: `GitPoulpi Desktop`, numerowane `GitPoulpi Desktop 2`, gdy ma ją już inna instalacja, obliczane i nigdy niezapisywane), `name_with_version` (domyślnie wyłączone; włączone dopisuje `<major>.<minor>` do nazwy, `GitPoulpi Desktop 1.5` dla aplikacji desktopowej), `logo_color` (kolor ośmiornicy interfejsu terminalowego), `desktop_logo_color` (kolor ośmiornicy programu desktopowego, wybierany w jego oknie O programie lub w Ustawieniach; puste: nosi `logo_color`, dopóki kolor terminala nie zmieni się po raz pierwszy, potem zachowuje własny: wybór w jednym programie nigdy nie przemalowuje drugiego), `command_alias`, `command_alias_add`, `folder_menu_submenu` (puste: wpis menu folderów jest na najwyższym poziomie), `env` (puste: własny identyfikator; instalacje o tej samej nazwie współdzielą demony, sesje i historię cofania), `mcp_bind` (puste: `mcp.bind`). Pusta wartość wraca do `ui.*` dla instalacji głównej, a w przeciwnym razie do domyślnej dla rodzaju (repozytorium deweloperskie nosi `sun`). |

## `[[sequences]]`

Nazwane sekwencje akcji: lista poleceń palety uruchamianych jedno po drugim
(na przykład Backup: stage wszystkiego, opis napisany przez AI, commit,
push). Jedna tabela na sekwencję, jej kroki jako `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # slug: jej klucz w [keybindings.sequence] i nazwa w CLI
name = "Backup"                  # twój tekst, nigdy nie tłumaczony
description = "Stage, commit with an AI message, push"   # opcjonalny
scope = "installation"           # installation (domyślnie) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # id instalacji; ustawiane przy scope = "installation"

[[sequences.steps]]
run = "stage_all"                # id polecenia palety

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # szablon: ${branch} ${date} (rrrr-mm-dd) ${time} (gg-mm) ${n} (pierwszy wolny numer)
open_tab = true
```

| Klucz | Znaczenie |
|---|---|
| `scope` | `installation`: widzi ją tylko instalacja, której id to `owner`. `machine`: każda instalacja współdzieląca ten `config.toml`. `repo`: przechowywana w repozytorium w `.gitpoulpi/sequences.toml` (ten sam kształt `[[sequences]]`), widoczna tylko tam i dopiero po zaufaniu temu plikowi, bo zatwierdzony plik to cudze polecenia. |
| `steps[].run` | Id polecenia palety, nazwa w snake_case pokazywana w `[keybindings.palette]`. Przyjmowana jest tylko stała lista dozwolonych: stage, commit, stash push, nowa gałąź / tag, fetch, pull, push (oraz warianty push do wszystkich, pull wszystkich, push tagów), polecenia opisu od AI i kompozytora commitów, tworzenie worktree, otwarcie karty lub terminala oraz force push z lease. Polecenia destrukcyjne (discard, reset, usuwanie, usunięcie worktree, stash drop, przepisanie historii, wyjście, Ustawienia) i inne sekwencje nie mogą być krokami. Krok, którego ta wersja nie zna, zostaje w pliku i jest zgłaszany. |
| `steps[].pause` | `default`: krok zatrzymuje się na swoim zwykłym oknie dialogowym, gdy potrzebuje danych. `always`: zatrzymaj przed nim i zapytaj, czy kontynuować. `never`: nigdy się nie zatrzymuj; krok potrzebuje wtedy opcji, o które zapytałoby jego okno (`name` dla nowej gałęzi lub worktree). Force push z lease nie może mieć `never`. |
| `steps[].options` | Odpowiedzi per krok: `name` (nowa gałąź, tag, worktree), `branch` (worktree z wybranej gałęzi), `open_tab` (otwórz nowy worktree w karcie), `message` (commit), `label` (wpis Otwórz w), `profile` (profil agenta). |
| najwyżej 32 kroki | Sekwencja ma od 1 do 32 kroków. |

Nieznane klucze sekwencji lub kroku są zachowywane, gdy GitPoulpi przepisuje
plik. Zduplikowane id wśród sekwencji, które widzisz, są zgłaszane. Przypisz
jedną przez `[keybindings.sequence] <id> = "<chord>"`, na przykład
`backup = "Ctrl+G b"`.
