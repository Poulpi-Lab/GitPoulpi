[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · **Deutsch** · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Referenz der `config.toml`

Jeder Schlüssel der `config.toml`, sein Standardwert und was er bewirkt: die Einstellungen, die für jede Art, GitPoulpi zu benutzen, gleich sind. Wo die Datei liegt und wie ein Wert gewählt wird: [Konfigurationsreferenz](config-reference.md). Die Oberflächeneinstellungen der Terminal-UI stehen in [`tui.toml`](tui-toml.md).

In den Tabellen bedeutet **Neustart**, dass der Wert beim Start gelesen wird; alles andere
gilt sofort (oder bei der nächsten Aktualisierung, dem nächsten Fetch oder dem Schließen der
Einstellungen).

## `[general]`

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `general.default_backend` | `"git2"` | Die ältere Schreibweise des Haupt-Git-Backends: `git2` oder `system`. Wird weiterhin gelesen, wenn `git_backend.main` nicht gesetzt ist (und seine Variable oder `--backend` haben weiterhin Vorrang vor einem `git_backend.main` in der Datei). Die Einstellungen schreiben `git_backend.main` und entfernen diesen Schlüssel. Siehe [`[git_backend]`](#git_backend-welche-implementierung-die-git-arbeit-erledigt). |
| `general.auto_stash` | `"ask"` | Wenn lokale Änderungen einen Checkout (auch den eines neuen Branches), Pull, Merge, Rebase, Cherry-Pick, Revert oder Stash-Pop/-Apply blockieren: `ask` (ein Dialog in der TUI; die CLI und MCP scheitern und nennen `--autostash`), `always` (stashen, ausführen, poppen) oder `never` (ablehnen). Siehe [Auto-Stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | Der Auto-Stash nimmt auch nicht verfolgte Dateien mit. |
| `general.initial_commits_in_graph` | `5000` | Commits, die das Log zuerst lädt (mindestens 500). Höher kostet bei riesigen Repositories Speicher und Zeichenzeit. |
| `general.lazy_load_commits_in_graph` | `true` | Ältere Commits laden, wenn Sie nahe ans Ende scrollen. Aus: Das Log endet bei der Anfangszahl. |
| `general.commits_per_lazy_page` | `1000` | Commits pro Seite im Hintergrund (mindestens 50). |
| `general.max_commits_in_graph` | `100000` | Wo das verzögerte Laden endet (etwa 300 Byte pro Commit); `0` = keine Grenze. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch All im Hintergrund alle N Minuten, 0 bis 60; `0` = aus. **Neustart.** |
| `general.auto_fetch_interval_unit` | `"auto"` | Die Einheit, in der Einstellungen das Intervall zeigt: `minutes`, `hours` oder `auto`. Nur Anzeige: Das Intervall sind immer `auto_fetch_interval_minutes` Minuten. `auto` (und eine Konfiguration ohne den Schlüssel) wählt die größte Einheit, die die Minuten ohne Rest teilt (60 lesen sich als „1 Stunde“, 45 als „45 Minuten“); eine Einheit, die nicht passt, wird ignoriert. Einstellungen schreibt beide Schlüssel; ein älteres GitPoulpi ignoriert die Einheit und liest weiter die Minuten. |
| `general.fetch_on_tab_open` | `true` | Fetch All, wenn ein Tab geöffnet wird (übersprungen, wenn GitPoulpi dieses Repository vor weniger als 60 s gefetcht hat). |
| `general.post_quantum_tls` | `true` | Bietet auf den eigenen sicheren Verbindungen von GitPoulpi den hybriden Post-Quanten-Schlüsselaustausch X25519MLKEM768 an: Hosting und Issue-Tracker, KI-Anbieter, Avatare, Schriften und Update-Downloads. Standardmäßig an. Schalten Sie ihn aus, wenn ein Proxy oder ein alter Server die Verbindung ablehnt. Der Datenverkehr von git selbst (auch SSH) ist nicht betroffen. Eine Änderung gilt ab der nächsten Verbindung. Der mit Administratorrechten laufende Schritt eines Updates liest diese Datei nicht und bietet immer die hybride Gruppe an. |
| `general.auto_prune` | `true` | Fetches bereinigen auch Remote-Tracking-Branches, die es nicht mehr gibt. Nicht rückgängig zu machen: Eine bereinigte Ref kommt beim nächsten Fetch zurück, wenn der Branch wieder auftaucht. `false` behält sie. |
| `general.auto_prune_tags` | `false` | Ein Fetch löscht auch die lokalen Tags, die das Remote gelöscht hat (nur Tags, die dort lagen; ein Tag, den Sie nie gepusht haben, bleibt erhalten). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Aktualisierung der Listen von Pull Requests / Issues und des Chips der Symbolleiste, 0 bis 120; `0` = nur auf Anforderung und bei Ereignissen. |
| `general.hosting_post_as` | `""` | Der Name, unter dem Nachrichten an einen Host gesendet werden, wenn das Token des Repositorys das eines Bots ist (ein GitHub-App-Token), z. B. `my-app[bot]`: In jedem Textfeld angezeigt und genutzt, um Ihre eigenen Kommentare zu erkennen. Leer: wird beim Host erfragt, sonst aus der ersten Nachricht gelernt. Ein Repository kann es überschreiben (Einstellungen, SSH und Zugangsdaten des Repositorys). |
| `general.hosting_refresh_unit` | `"auto"` | Die Einheit, in der Einstellungen die Aktualisierung zeigt: `minutes`, `hours` oder `auto`, gelesen wie `general.auto_fetch_interval_unit`. Nur Anzeige. |
| `general.keep_submodules_up_to_date` | `false` | Nach einem Checkout oder Pull `git submodule update --init --recursive`, wenn ein Submodul nicht mehr passt. Siehe [Submodule](submodules.md). |
| `general.default_branch_name` | `"main"` | Erster Branch eines mit Init angelegten Repositorys; leer lässt git entscheiden. Benennt nichts um. |
| `general.delete_orig_files_after_merge` | `false` | Nach einem gelungenen Merge die Sicherungsdateien `*.orig` löschen. |
| `general.optimistic_display` | `false` | „Ref-Änderungen sofort anzeigen“: Löschen, Umbenennen, Anlegen oder Fast-Forward eines Branches sowie Anlegen, Verschieben oder Löschen eines Tags zeigen ihr erwartetes Ergebnis sofort an (die Pille entfernt, verschoben oder hinzugefügt, kursiv als ausstehend), bis die echten Refs eintreffen; eine fehlgeschlagene Aktion wird zurückgenommen, und die Statuszeile meldet es. Eine Aktion auf einer ausstehenden Ref wird bis dahin mit Begründung abgelehnt. Wirkt sofort. |
| `general.remember_tabs` | `true` | Die Tabs der letzten Sitzung wieder öffnen. Aus, öffnet ein Start in einem Repository nur dieses Repository, und ein Start außerhalb eines Repositorys öffnet nur Home. **Neustart.** |
| `general.radar_enabled` | `true` | Das [Radar](radar.md): sein Tab, seine Paletteneinträge, `Alt+R` und sein Abrufen im Hintergrund. Ausgeschaltet verschwindet das alles, und dafür wird nichts abgerufen. Wirkt sofort; in einem Build ohne die Funktion `radar` nicht angezeigt. |
| `general.startup_tab_in_repo` | `"current-repo"` | Der Tab, auf dem ein Start öffnet, wenn der Ordner, in dem er beginnt, in einem Repository liegt: `"current-repo"` (der Tab dieses Repositorys, bei Bedarf neu geöffnet), `"last"` (der beim letzten Beenden aktive Tab), `"home"` oder `"radar"`. Ein mit `--repo` angegebenes Repository öffnet immer seinen eigenen Tab. `"last"` ist Home bei ausgeschaltetem `remember_tabs` oder wenn nichts gemerkt wurde; `"radar"` ist Home, wenn das Radar aus ist oder im Build fehlt. Wird einmal beim Start gelesen; erfordert einen Neustart. |
| `general.startup_tab_outside_repo` | `"home"` | Der Tab, auf dem ein Start öffnet, wenn der Ordner, in dem er beginnt, kein Repository ist (etwa ein Benutzerordner): `"home"`, `"last"` oder `"radar"`. `"last"` ist Home bei ausgeschaltetem `remember_tabs` oder wenn nichts gemerkt wurde; `"radar"` ist Home, wenn das Radar aus ist oder im Build fehlt. Wird einmal beim Start gelesen; erfordert einen Neustart. |
| `general.startup_tab_launcher` | `"last"` | Der Tab, auf dem ein Start öffnet, wenn GitPoulpi über die Desktop- oder Startmenü-Verknüpfung gestartet wird, die es angelegt hat (sie übergibt `--launcher`), egal in welchem Ordner: `"home"`, `"last"` oder `"radar"`. Hat Vorrang vor den beiden Einstellungen darüber. `"last"` ist Home bei ausgeschaltetem `remember_tabs` oder wenn nichts gemerkt wurde; `"radar"` ist Home, wenn das Radar aus ist oder im Build fehlt. Wird einmal beim Start gelesen; erfordert einen Neustart. |
| `general.group_worktree_tabs` | `true` | Die Tabs der verknüpften Worktrees eines Repositorys direkt hinter dem Tab dieses Repositorys halten: wenn ein Worktree geöffnet wird, wenn ein Worktree-Tab weggezogen wird (er springt zu seiner Gruppe zurück; der Repository-Tab ist der Kopf der Gruppe, seine Worktrees folgen ihm) und wenn die Einstellung eingeschaltet wird. Ausgeschaltet bleiben die Tabs dort, wo Sie sie ablegen. |
| `general.undo_depth` | `100` | Wie viele Operationen Rückgängig zurückgehen kann; `0` = unbegrenzt. |
| `general.conflict_detection` | `true` | Proaktive Konflikterkennung: ein Abzeichen im Log, wenn ein Merge des aktuellen Branches in den Branch, von dem er abzweigte, Konflikte verursachen würde, im Hintergrund berechnet (ein Merge im Arbeitsspeicher: an Ihren Dateien, dem Index und den Refs ändert sich nichts). Ein Repository kann sie für sich ausschalten (`[preferences] conflict_detection`). Die Basis-Branches, mit denen sie vergleicht, haben eigene Listen: [`[conflict_prevention]`](#conflict_prevention-basis-branch-listen). Siehe [Merge-Konflikte lösen](merge-conflicts.md#konfliktvermeidung). |
| `general.dev_mode` | fehlt (automatisch) | Für alle, die GitPoulpi aus einem Checkout bauen; nie in den Einstellungen gezeigt. Fehlt er: an, wenn die laufende exe in `<checkout>/target/<profile>/` liegt (`Cargo.toml` und `crates/gitpoulpi-tui` neben `target`). `true` / `false` erzwingt es. Der Entwicklermodus schaltet nur `ui.launcher_build` frei. Auch der Build im Desktop-Workspace des Checkouts zählt: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Aufzeichnen, was eine Shell oder ein KI-Agent an Branches, Tags, Stashes und HEAD tut, als Einträge des Rückgängig-Verlaufs, als „außerhalb“ markiert, sodass `Ctrl+Z` es zurücknehmen kann. Änderungen an Dateien werden nie erfasst. Setzt `undo_enabled` voraus. Siehe [Rückgängig und Wiederholen](undo-redo.md#änderungen-außerhalb-von-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: keine Rückgängig-Buchführung (am schnellsten), der Rückgängig-Verlauf wird gelöscht, die Schaltflächen Rückgängig/Wiederholen verschwinden. Siehe [Rückgängig und Wiederholen](undo-redo.md). |
| `general.active_profile` | `""` | ID der Identität aus `[[profiles]]`, mit der Commits gemacht werden. Leer oder ein Profil mit leerem Namen oder leerer E-Mail: `user.name` / `user.email` von git. |
| `general.external_editor` | `""` | Befehl für den Eintrag *Im Editor öffnen* einer Datei, z. B. `code -r {file}`. Leer: VS Code, falls installiert, sonst der Standard des Systems. |
| `general.external_diff_tool` | `""` | Befehl für *Im externen Diff-Tool öffnen*: `{local}` (committete / HEAD-Version), `{remote}` (Version des Arbeitsverzeichnisses / des Index). Leer: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Befehl für *Im externen Merge-Tool öffnen* auf einer Konfliktkarte (eine binäre, LFS- oder zu große Datei): `{base}`, `{local}` (A, aktuell), `{remote}` (B, eingehend) und `{merged}` (die Datei, in die das Tool das Ergebnis schreibt; GitPoulpi stagt sie, wenn das Tool erfolgreich endet). Leer: `git mergetool --no-prompt`. |
| `general.file_explorer` | je OS | Befehl für *Im Ordner anzeigen*: `{path}` (die Datei), `{dir}` (ihr Ordner). Standards: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Die drei Befehlsvorlagen werden zuerst in Argumente zerlegt (`"..."` fasst ein Wort
zusammen), dann werden die Platzhalter gefüllt, sodass Pfade mit Leerzeichen ein
Argument bleiben. Es ist keine Shell beteiligt.

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` in `config.toml`

Die wenigen `[ui]`-Schlüssel, die für jede Oberfläche gleich sind: externe Werkzeuge dieses Rechners, die Identität dieser Installation, welche Netzwerkdienste nach Avataren gefragt werden, und die Standardwerte von `log --format mermaid`. Sie werden nur aus `config.toml` gelesen; die übrigen `[ui]`-Schlüssel stehen in [`tui.toml`](tui-toml.md#ui-in-tuitoml).

**Einen Ordner anderswo öffnen**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.open_in` | *(fehlt)* | Die Liste [Öffnen in](open-in.md), ein Array von Tabellen `[[ui.open_in]]` mit `label` und `command`. Fehlend bedeutet „noch nicht konfiguriert“: Die Liste wird berechnet aus den alten Schlüsseln `ui.terminal_launch*` (ein Wert ungleich `auto` wird der erste Eintrag), dem Datei-Explorer des Betriebssystems, den aus der Umgebung erkannten Multiplexern und Terminals (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) und den im `PATH` gefundenen Editoren. Das erste Speichern aus den Einstellungen schreibt die Liste. `open_in = []` ist eine leere Liste. Mit `config set` nicht setzbar (die Datei bearbeiten). |
| `ui.open_in_default` | `""` | Bezeichnung des Eintrags, den „Im Standardeintrag öffnen“ ausführt; leer oder unbekannt bedeutet den ersten Eintrag. |
| `ui.terminal_launch` | `"auto"` | Veraltet, siehe unten und [Öffnen in](open-in.md). Wie das alte *Terminal hier* ein Terminal öffnete: `auto` (die Voreinstellung `ui.launch`, sonst `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), eine Voreinstellung oder `custom`. |
| `ui.terminal_launch_command` | `""` | Die Vorlage `custom`; `{repo}` ist der Ordner. |

Die **Befehle von `ui.open_in`** werden zuerst in Argumente zerlegt (Leerraum, `'...'`, `"..."`), dann werden die Variablen in jedem Argument ersetzt, sodass ein Ordner mit Leerzeichen ein Argument bleibt; es ist keine Shell beteiligt, außer der Befehl startet eine (`sh -c '... "$GITPOULPI_CWD"'`). Variablen: `${cwd}` (der Ordner des Tabs), `${repo}` (Repository-Wurzel), `${name}` (Basisname des Ordners), `${branch}` (leer bei losgelöstem HEAD), `${web_url}` (die Webseite des Remotes `origin`, wenn es ein GitHub- oder GitLab-Projekt ist, sonst leer; ein Eintrag, der sie nutzt, weigert sich zu laufen, wenn sie leer ist), `${env:NAME}` (leer, wenn nicht gesetzt). Das alte `{repo}` bedeutet weiterhin `${cwd}`. Jedes andere `${...}` ist ein Fehler, der es nennt. Beispiel:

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

Veraltet: `ui.terminal_launch` und `ui.terminal_launch_command` werden weiterhin gelesen (sie bestücken die Liste, solange `ui.open_in` fehlt: `custom` wird zu „Terminal (custom)“ mit `{repo}` umgeschrieben zu `${cwd}`, eine Voreinstellungs-ID wird zu dieser Voreinstellung), sind aber durch `ui.open_in` ersetzt.

**Bildeditoren**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.image_editors` | *(fehlt)* | Die Bildeditoren für „Bearbeiten in“, ein Array von Tabellen `[[ui.image_editors]]` mit `label` und `command`. Fehlend bedeutet „noch nicht konfiguriert“: Die Liste sind die auf diesem Rechner erkannten Editoren (Programme im `PATH`, Flatpak-Installationen, bekannte Installationsordner unter Windows, `/Applications` unter macOS), dann die Standard-App des Betriebssystems. Das erste Speichern aus den Einstellungen schreibt die Liste. `image_editors = []` ist eine leere Liste. Mit `config set` nicht setzbar (die Datei bearbeiten). |
| `ui.image_editor_default` | `""` | Bezeichnung des Editors, den „Im Standardeditor bearbeiten“ ausführt; leer oder unbekannt bedeutet den ersten Eintrag. |

Die **Befehle von `ui.image_editors`** werden zuerst in Argumente zerlegt (Leerraum, `'...'`, `"..."`), dann werden die Variablen in jedem Argument ersetzt, sodass ein Pfad mit Leerzeichen ein Argument bleibt; es ist keine Shell beteiligt. Variablen: `${file}` (der absolute Pfad des Bildes), `${dir}` (sein Ordner), `${name}` (sein Dateiname), `${repo}` (die Repository-Wurzel, leer bei einer temporären Kopie), `${env:NAME}` (leer, wenn nicht gesetzt). Jedes andere `${...}` ist ein Fehler, der es nennt. Ein Bild, das nicht die Datei des Arbeitsverzeichnisses ist (die Version eines Commits, der Index, eine gelöschte Datei), wird als **schreibgeschützte temporäre Kopie** geöffnet, sodass ein Editor das Repository nicht berühren kann. Editoren ohne Kommandozeile (Affinity Photo aus dem Microsoft Store, manche Photoshop-Installationen) stehen nicht in den Voreinstellungen: Schreiben Sie einen eigenen Eintrag. Beispiel:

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

**Starter und Identität**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.logo_color` | `""` | Farbvariante des Logos im Info-Fenster, ein Slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); leer oder unbekannt bedeutet den Standard des Builds (`lavender`). Geschrieben, wenn Sie auf das Logo klicken oder im Info-Fenster eine Farbe wählen. |
| `ui.command_alias` | `""` | Der Name des Befehls, der GitPoulpi in einem Terminal startet, zum Beispiel `gp` (Einstellungen > Starter, `gitpoulpi alias create`). Leer: keiner. Nur Buchstaben, Ziffern, `-`, `_` und `.`. Es ist lediglich der Name, den die Schaltfläche **Erstellen: Befehlsalias** verwendet; es existiert nichts, bis Sie ihn erstellen. |
| `ui.command_alias_add` | `""` | Der Name des zweiten Befehls, zum Beispiel `gpa`, der `gitpoulpi --add` ausführt: Er öffnet den aktuellen Ordner als neuen Tab im bereits laufenden GitPoulpi (Einstellungen > Starter, `gitpoulpi alias create gpa --add`). Leer: keiner. Dieselben Namensregeln; wird von der Schaltfläche **Erstellen** zusammen mit `ui.command_alias` angelegt. |
| `ui.launcher_build` | `"current"` | Nur im Entwicklermodus (siehe `general.dev_mode`; nur dann unter Einstellungen > Starter gezeigt, sonst ignoriert). `"current"`: Verknüpfungen und der Befehls-Alias starten den Build, der sie angelegt hat. `"newest"`: Sie starten den zuletzt gebauten von `target/dist` und `target/release` des Checkouts, bei jedem Klick neu entschieden, und das Starten eines der beiden Builds schreibt sie nie neu. Für das Desktop-Programm wählt `"newest"` zwischen `desktop/target/dist` und `desktop/target/release`, nie einen Terminal-Build. |

**Avatar-Suche**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Suchreihenfolge: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Ein GitLab-Host wird nur über ein verbundenes Profil gefragt. |

**Mermaid-Standardwerte** (`log --format mermaid`; „Als Mermaid gitGraph kopieren“ im Log merkt sich seine Auswahl aus dem Popup)

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Detail von „Als Mermaid gitGraph kopieren“ im Log: `structure`, `refs`, `subjects`, `full` (wird vom Popup gemerkt; der Standard von `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Richtung dieses Graphen: `lr` (von links nach rechts) oder `tb` (von oben nach unten). |
| `ui.mermaid_fence` | `false` | Das kopierte Mermaid-Skript mit einem `mermaid`-Codeblock umschließen. |
| `ui.mermaid_subject_width` | `40` | Commit-Betreffzeilen werden in den Mermaid-IDs auf so viele Zeichen gekürzt (`subjects`, `full`). |

## `[editor]`

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `editor.tab_size` | `4` | Spalten pro Tabstopp, 1 bis 8 (Editor und Diffs). |
| `editor.eol` | `"auto"` | Zeilenende, das der eingebaute Editor schreibt: `auto` (das der Datei behalten), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Sprachfarben im Editor. |
| `editor.line_numbers` | `true` | Zeilennummern im Editor und in den Diffs. |
| `editor.follow_selection` | `true` | Solange der Editor offen ist, öffnet die Auswahl einer anderen Datei im rechten Bereich diese ebenfalls im Editor, nachdem gefragt wurde, ob ungespeicherte Änderungen gespeichert werden sollen. Eine Datei, die sich nicht bearbeiten lässt, öffnet sich in ihrer gewohnten Ansicht. Eine Datei eines Commits verlässt den Editor für ihren Diff. |

## `[git]`, `[credentials]`, `[ssh]`

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `git.pull_mode` | `"merge"` | Was Pull tut (Schaltfläche, `Ctrl+G p`, `Git: Pull`): `merge` (Fast-Forward, wenn möglich), `ff_only`, `rebase`. Wird git immer ausdrücklich übergeben. Das alte `fetch_all` wird als `merge` gelesen. |
| `git.push_behavior` | `"direct"` | `direct` pusht zum Standard-Remote; `ask` zeigt zuerst das Remote-Menü. |
| `git.push_group_preflight` | `true` | Vor dem Push eines Branches an mehrere Remotes zuerst jedes Ziel prüfen (`ls-remote`, plus ein Fetch dieses Remotes nur, wenn es abweicht), damit ein Problem bei einem späteren Remote vor dem ersten Push gefunden wird. |
| `git.commit_graph_maintenance` | `true` | Hält die Commit-Graph-Datei von Git (`objects/info/commit-graph`, die einzige Datei, die auch libgit2 liest) jedes geöffneten Repositorys aktuell: Der Daemon schreibt sie mit `git commit-graph write --reachable --changed-paths`, wenn sie fehlt oder eine Branch-Spitze nicht darin steht (neue Commits, ein Fetch), einige Sekunden nach einer Anfrage für das Repository, mit niedriger Priorität, ein Schreibvorgang nach dem anderen, nie über die Sperre eines anderen Schreibers hinweg. Respektiert `core.commitGraph = false`. `false`: GitPoulpi schreibt sie nie. Standardmäßig an, weil Git selbst die Datei standardmäßig pflegt (`gc.writeCommitGraph`) und sie ein Cache ist, keine Einstellung: An Ihrer Konfiguration ändert sich nichts. Wirkt sofort. |
| `git.merge_fast_forward` | `"never"` | Was ein von Ihnen gestarteter Merge (Branch-Menü, Drag-and-drop, Palette, `gitpoulpi merge`) tut, wenn sich der Branch vorspulen ließe: `never` erzeugt immer einen Merge-Commit (`--no-ff`), `allowed` spult vor, wenn möglich (Gits Standard, `merge.ff` gilt), `only` spult vor oder lehnt ab. Die eigene Wahl eines Repositorys (Einstellungen > Merge-Optionen, `merge_fast_forward` in seiner `repo-state.toml`) gewinnt; `--ff`, `--no-ff` und `--ff-only` der CLI gewinnen gegen beide. Live. |
| `git.default_encoding` | `"utf-8"` | Codierung für Text, der **kein** gültiges UTF-8 ist (Dateiinhalte, Blame, Diffs, Commit-Nachrichten ohne Header `encoding`): jedes WHATWG-Label (`windows-1252`, `shift_jis`, ...). Nur Anzeige; Staging kodiert nie um. Ein Repository kann es überschreiben. |
| `git.lfs_enabled` | `true` | Git LFS anzeigen und steuern. Ein Repository kann es überschreiben. Siehe [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Vor einem Pull oder Push eines Repositorys, das LFS nutzt, seine LFS-Filter / den Pre-Push-Hook installieren (`git lfs install --local`, nur dieses Repository), wenn sie fehlen. Siehe [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Nicht genutzt*: `core.autocrlf` / `core.eol` eines Repositorys sind eigene Git-Einstellungen, bearbeitet unter Einstellungen > Git & Codierung (oder `gitpoulpi repo-config`). Dasselbe gilt für `core.fsmonitor` und `core.untrackedCache` (die Schalter der Seite schreiben `true` oder entfernen den Schlüssel). |
| `credentials.https_mode` | `"credential_helper"` | HTTPS-Authentifizierung für Fetch, Pull, Push, Klonen: `credential_helper` (der von git), `prompt` (Helper ignorieren; git fragt in einem Terminal, scheitert also im Hintergrund-Daemon), `none` (nur öffentliche Remotes). Alte Werte `encrypted_file` werden als `credential_helper` gelesen. |
| `ssh.key_type` | `"ed25519"` | Typ, den *Schlüsselpaar erzeugen* anlegt: `ed25519`, `rsa` (4096 Bit) oder `ecdsa` (NIST P-256); die Datei heißt `gitpoulpi_<type>`. SSH selbst verwendet immer Ihren ssh-agent und Ihre ssh-Konfiguration. |
| `ssh.private_key_path`, `ssh.public_key_path` | nicht gesetzt | Von *Schlüsselpaar erzeugen* eingetragen. Ist `ssh.private_key_path` gesetzt, führen Fetch, Pull, Push und Klonen git mit `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes` aus; `ssh.public_key_path` tut dasselbe (ssh wählt den passenden Agent-Schlüssel), wenn der private Pfad leer ist. Ein `GIT_SSH_COMMAND`/`GIT_SSH` in der Umgebung oder ein `core.sshCommand` in der Git-Konfiguration (die Zuordnung pro Repository, `gitpoulpi ssh-command set --key`) gewinnt. Vor jeder Übertragung gelesen, sodass Änderungen für die nächste gelten. |

## `[git_backend]` (welche Implementierung die Git-Arbeit erledigt)

Einstellungen > **Git-Backend**. Live: Der Daemon liest diese Werte bei jeder Anfrage, daher
gilt eine Änderung ohne Neustart für den nächsten Vorgang (ein `--backend`, mit dem der
Daemon gestartet wurde, hat für das Haupt-Backend weiterhin Vorrang).

```toml
[git_backend]
main = "system-git"           # absent: general.default_backend, else libgit2

[git_backend.operations]
status = "libgit2"            # absent or "inherit": the main backend
```

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `git_backend.main` | nicht gesetzt (libgit2) | `libgit2` (im Prozess, bei den meisten Lesevorgängen ohne eigenen Prozess; was es nicht genau wie git kann, gibt es weiterhin an das Programm `git` ab), `system-git` (das installierte `git`) oder `wsl` (git in einer WSL-Distribution, nur Windows, siehe [Git in WSL](#git-in-wsl)). Die älteren Wörter `git2` und `system` werden akzeptiert. |
| `git_backend.wsl_distro` | `""` | Die WSL-Distribution, in der `wsl` git ausführt, so benannt, wie `wsl --list` sie nennt; leer: die Standarddistribution von WSL. Der eigene Wert eines Repositorys hat Vorrang. |
| `git_backend.operations.repository` | `"inherit"` | Repositorys öffnen und anlegen (noch kein Repository, daher gilt die eigene Wahl eines Repositorys hier nicht). |
| `git_backend.operations.status` | `"inherit"` | Status und Rebase-Zustand. libgit2 nutzt in einem LFS-Repository und während eines laufenden Rebase weiterhin `git`. |
| `git_backend.operations.log` | `"inherit"` | Das Log, Commit-Nachrichten und -Statistiken, Reflog, Mailmap-Namen. libgit2 nutzt für ein nach Pfad gefiltertes Log weiterhin `git`. Die Gesamtzahl der Commits regelt `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Diffs. libgit2 nutzt für Diffs von Arbeitsverzeichnis und Index in einem LFS-Repository weiterhin `git`. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Dateiinhalte, Baumlisten, Suche im Baum, LFS-Pointer-Listen. |
| `git_backend.operations.refs` | `"inherit"` | Listen von Branches, Tags, Remotes, Stashes, Worktrees und Submodulen; Revisionsauflösung, Merge-Basen, voraus/zurück. |
| `git_backend.operations.conflicts` | `"inherit"` | Konfliktlisten und -stufen, Konfliktvorhersage. Sobald es Konflikte gibt, nutzen ihre Liste und der 3-Wege-Merge einer Datei `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stagen, Unstagen, Verwerfen. Hunks und Zeilen sowie alles in einem LFS-Repository nutzen `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Mit Commit-Hooks oder beim Abschließen eines Merge, Cherry-Pick oder Revert gibt libgit2 den Commit an `git` ab. |
| `git_backend.operations.branches` | `"inherit"` | Anlegen, Umbenennen, Löschen, Upstream setzen, Fast-Forward. Der Fast-Forward des ausgecheckten Branches sowie alles in einem LFS-Repository nutzen `git`. |
| `git_backend.operations.tags` | `"inherit"` | Tags anlegen, löschen, annotieren, verschieben. |
| `git_backend.operations.reset` | `"inherit"` | Reset: Nur `soft` erledigt libgit2; `mixed` und `hard` nutzen immer `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword und Amend. |
| `git_backend.operations.config` | `"inherit"` | Die Git-Konfiguration des Repositorys, sein SSH-Befehl, Remote-URLs (ein Remote noch ohne URL nutzt `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Die Snapshots des Rückgängig-Verlaufs; der Rückgängig-Verlauf selbst versucht es unabhängig von der Wahl zuerst mit libgit2. |

Jeder Schlüssel `git_backend.operations.*` oben akzeptiert `inherit`, `libgit2`, `system-git` oder `wsl` (nur Windows).

Die Familien, die nur ein Git-Programm ausführt, akzeptieren `inherit`, `system-git` oder `wsl` (nur Windows); `libgit2` wird akzeptiert, antwortet für sie aber nie. `inherit` nimmt das Haupt-Backend, wenn es ein Git-Programm ist (`system-git` oder `wsl`), sonst `system-git`.

| Schlüssel | Standard | Was es abdeckt |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, Pull, Push, Clone, Prüfungen von Remotes und Remote-Refs. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, ein ausgecheckter Tracking-Branch, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-Pick und Revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktrees. |
| `git_backend.operations.submodules` | `"inherit"` | Submodule. |
| `git_backend.operations.rewrite` | `"inherit"` | Verlauf umschreiben, Commit aufteilen, mailmap-Änderungen. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Patch-Dateien, `git am`, Verwerfen von Hunks. |
| `git_backend.operations.file_history` | `"inherit"` | Der Dateiverlauf. |
| `git_backend.operations.patch_ids` | `"inherit"` | Patch-ID-Äquivalenz (`git cherry`). Die Patch-ID von libgit2 ist nicht die, die git vergleicht. |
| `git_backend.operations.remotes` | `"inherit"` | Remotes hinzufügen, umbenennen, entfernen. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Konfliktlösung. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse Checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Änderungen an Ignore, Attributen und Zeilenenden, Löschen von Dateien. |
| `git_backend.operations.recovery` | `"inherit"` | Unterbrochene Vorgänge, die Index-Sperre, verlorene Commits. |

`gitpoulpi config set` weist `wsl` außerhalb von Windows ab; eine Datei, die es nennt (von einem Windows-Rechner synchronisiert), wird trotzdem geladen, und dort erledigt System-Git diese Arbeit. Die Option `--backend` kennt nur `git2` und `system`.

Ein Repository überschreibt sie in seiner `repo-state.toml` (`[preferences.git_backend]`,
gleiche Form). Stärkste zuerst: die Wahl des Repositorys für den Vorgang, das `main` des
Repositorys, die globale Wahl für den Vorgang, das globale `main`.

### Git in WSL

`wsl` führt git in einer Linux-Distribution des Windows-Subsystems für Linux aus. Es braucht WSL, eine Distribution und darin git 2.34 oder neuer; sonst schlägt jeder dorthin gesendete Vorgang mit einer Meldung fehl, die sagt, was fehlt, und die Einstellungen bieten die Wahl nicht an. GitPoulpi startet pro Distribution ein einziges `wsl.exe` für alle seine git-Befehle (das Starten von `wsl.exe` kostet weit mehr als die meisten git-Befehle) und führt dort ein kleines Hilfsprogramm aus, das bei der ersten Verwendung nach `~/.cache/gitpoulpi/` in der Distribution kopiert wird. WSL-1- und WSL-2-Distributionen funktionieren beide: GitPoulpi spricht nur mit `wsl.exe`. Für ein Repository auf einem Windows-Laufwerk ist WSL 1 für git meist schneller (es liest das Laufwerk direkt, während WSL 2 über eine Dateifreigabe-Schicht geht); für ein Repository im eigenen Dateisystem der Distribution ist es WSL 2.

| Thema | Was passiert |
|---|---|
| Pfade | Windows-Pfade werden zu WSL-Pfaden und zurück: `C:\x` ist `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (oder `\\wsl$\...`) ist `/x` in dieser Distribution. Ein Repository in einer anderen Distribution oder auf einer Netzwerkfreigabe ist nicht erreichbar. |
| Zeilenenden | Git für Windows setzt `core.autocrlf` meist in seiner eigenen Konfiguration, die Git in WSL nicht liest. Für ein Arbeitsverzeichnis auf einem Windows-Laufwerk übergibt GitPoulpi Git in WSL die Windows-Werte `core.autocrlf` und `core.eol` als dessen Systemkonfiguration, sodass beide dieselben Dateien sehen; Ihre WSL-`~/.gitconfig` und die Konfiguration des Repositorys haben weiterhin Vorrang. |
| Dateimodi | Auf einem Windows-Laufwerk erscheinen Dateien für Linux als ausführbar; von Git für Windows angelegte Repositorys haben `core.filemode = false`, dem Git in WSL folgt. Ein von Git in WSL auf einem Windows-Laufwerk angelegtes Repository bekommt dieselbe Antwort von git selbst. |
| Eine Seite pro Repository | Git für Windows und Git in WSL speichern unterschiedliche Dateidetails im Index, sodass nach einer Aktualisierung durch das eine das andere jede Datei neu einliest. Halten Sie ein Repository auf einer Seite: Die Einstellungen und das Log warnen, wenn die Index-Vorgänge eines Repositorys auf beide verteilt sind. |
| Remotes und Konfiguration | In die Konfiguration des Repositorys geschriebene Werte behalten ihre Schreibweise, damit Windows-Werkzeuge sie weiter nutzen können: Ein als `C:\x\repo.git` hinzugefügtes Remote bleibt so, und Git in WSL erreicht es über eine URL-Umschreibung, die GitPoulpi ihm für jeden Netzwerkbefehl übergibt (ebenso die Form `file:///C:/...` von Git LFS). Andere Konfigurationswerte mit Windows-Pfaden (ein Credential-Helper oder Hook-Befehl, ein Signaturschlüssel, eine `lfs.url`) werden nicht übersetzt. |
| Index-Aktualisierung | Vor den Befehlen, die den Dateidetails des Index ohne Prüfung vertrauen (`reset`, `read-tree`, `sparse-checkout`), aktualisiert GitPoulpi den Index für Git in WSL, damit die von Git für Windows gespeicherten Details es nicht dazu bringen, eine Datei als geändert abzulehnen. |
| Worktrees | Ein von Git in WSL angelegter Worktree speichert Linux-Pfade in seiner `.git`-Datei, denen Windows-Werkzeuge nicht folgen können (und umgekehrt). |
| Reftable | Ein Repository im Reftable-Format braucht git 2.45 oder neuer in der Distribution. |
| Anmeldedaten | Git in WSL nutzt den Credential-Helper seiner eigenen Konfiguration. Um den Anmeldeinformationsmanager von Git für Windows zu teilen, setzen Sie in WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. Die in GitPoulpi eingestellte eigene Anmeldung eines Repositorys gilt weiterhin, ihre Programmpfade werden übersetzt. |
| SSH | Das `ssh`, die Schlüssel und der Agent der Distribution. Eine Schlüsseldatei auf einem Windows-Laufwerk wird dort von ssh meist abgelehnt (ihre Berechtigungen wirken zu offen). |
| Hooks, LFS, Signieren | Hooks laufen unter Linux (mit Linux-Werkzeugen); Git LFS braucht `git-lfs` in der Distribution; das Signieren nutzt das `gpg` oder ssh der Distribution. |

## `[[integrations]]` (Hosting und Issue-Tracker)

Geschrieben von Einstellungen > Integrationen oder `gitpoulpi hosting integrations add`.
Jede Art hat einen Client (nur persönliche Tokens, kein OAuth).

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

Ein selbst gehosteter Server kann einfaches http nutzen: `url = "http://localhost:3000"`
bleibt wie eingegeben (Schema und Port gehen in jede Anfrage ein, und ein Remote auf
diesem Host passt zum Profil). Ein über einfaches http gesendetes Token wird
unverschlüsselt übertragen, nutzen Sie http daher nur in einem lokalen oder
vertrauenswürdigen Netz.

`kind` akzeptiert außerdem `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` und `gerrit`
(Gitea und Forgejo teilen einen Client; ein Forgejo-Profil hat als Standard `https://codeberg.org`). Jira,
Trello, Linear, YouTrack und Redmine sind nur Issue-Tracker; Gerrit ist nur fürs Review (seine Changes sind die
Pull Requests, Issues hat es nicht). Bitbucket Cloud hat keinen Issue-Tracker.

`account` ist die nicht geheime Identität neben dem Token, bei den meisten Arten leer und
weggelassen: die E-Mail des Atlassian-Kontos für `jira_cloud` und `bitbucket` (ein leeres
Bitbucket-Konto bedeutet ein Zugriffstoken für Workspace oder Repository, als Bearer
gesendet), der API-Schlüssel für `trello`, der Benutzername für `gerrit` (das Token ist sein HTTP-
Passwort, gesendet als HTTP-Basic). Das Token selbst bleibt das einzige Geheimnis. Bei
`azure_devops` ist die `url` `https://dev.azure.com/<organization>`; eine URL
`https://<organization>.visualstudio.com` wird als dieselbe Organisation gelesen. Bei
`azure_devops_server` ist es die Wurzel der Collection, etwa
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (das verbundene Konto) und `ssh` (die Schlüsselwahl des Profils) werden für Sie
geschrieben. Das Token stammt aus `GITPOULPI_TOKEN_<ID>` (ID großgeschrieben,
Nicht-Alphanumerisches als `_`), sonst dem gespeicherten Token, sonst Ihrem Credential-Helper
für diesen Host, wenn nur ein Profil ihn nutzt (nur GitHub- und GitLab-Profile: die anderen
Arten lesen nie den Credential-Helper). Einzelheiten: [Hosting- und Issue-Tracker-Integrationen](hosting-integration.md).
Die alte Tabelle `[[hosting]]` ist *nicht genutzt*.

Bei `local_markdown` (ein Ordner mit Markdown-Notizen als Issue-Quelle) ist `url` der
Ordner, relativ zu jedem Repository oder absolut, und es gibt kein Token. Seine
optionale Tabelle `[integrations.local]` setzt `statuses` (die Spaltenreihenfolge des Boards,
Standard `todo`, `doing`, `done`), `done_status` (Standard `done`),
`reference_prefix` (`LOC` zeigt `LOC-12`) und `me` (wer „Mir zugewiesen“ ist).
Siehe [Lokale Issues und Obsidian](local-issues.md).

### `git_https` (dieses Konto für Git über HTTPS verwenden)

Optionaler Schlüssel eines Code-Host-Profils, standardmäßig `false` (und weggelassen):

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # Fetch, Pull und Push von https://-Remotes auf gitlab.example.com melden sich mit diesem Token an
```

Eingeschaltet verwendet jedes Repository mit einem `https://`-Remote auf dem Host
des Profils für Git das Token des Profils statt des System-Credential-Helpers (kein
Fenster des Git Credential Managers). Vorrang, höchster zuerst: die eigene
HTTPS-Einstellung `repo-auth` des Repositorys, dann dieser Standard, dann die
System-Helper. `gitpoulpi repo-auth show` nennt die wirksame Quelle (`https_source`:
`repository`, `integration_default` oder `system`, und `https_source_text`, zum
Beispiel `integration default: gitlab`). Es gelten dieselben Ablehnungen wie bei einem
ausdrücklichen `repo-auth set --https integration:<id>`: Das Token geht nur an den
eigenen Host des Profils und nur über `https`, und ein Profil, das deaktiviert, nicht
vertrauenswürdig oder ohne Token ist, lehnt die Übertragung ab, statt auf die
Zugangsdaten des Rechners auszuweichen. Ein Repository, dessen Remotes SSH, auf einem
anderen Host oder über einfaches `http` sind, ist nicht betroffen. Pro Host kann nur ein
Profil es eingeschaltet haben: Es für ein zweites einzuschalten wird abgelehnt (eine von
Hand bearbeitete Datei mit zwei wird als das erste in Dateireihenfolge gelesen, und
`repo-auth show` warnt). Setzen Sie es mit
`gitpoulpi hosting integrations git-https <id> --enabled on|off` oder in
Einstellungen > Integrationen (das Kontrollkästchen eines verbundenen Profils). Ein
Repository, das auch Remotes auf einem anderen Host hat, sollte eine ausdrückliche
Einstellung `repo-auth` behalten: Unter dem Standard bekommt dieser andere Host keine
Zugangsdaten von diesem Profil und keine Abfrage.

### `[integrations.radar]` (kontoweite Listen)

Optionale Tabelle eines Code-Host-Profils (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; nicht Bitbucket Cloud). Fehlt sie,
ist jeder Schlüssel aus. Geschrieben von `gitpoulpi hosting integrations radar`; gelesen von
`gitpoulpi hosting radar` und dem Radar, und bearbeitet in Einstellungen > Integrationen (der Block Radar eines verbundenen Profils).

```toml
[integrations.radar]
review_requests = true    # requests waiting for my review, every repository
open_requests = false     # every open request of my namespaces
include_drafts = false    # keep draft requests in these lists
assigned_issues = true    # open issues assigned to me, every repository
namespaces = ["acme", "orbit/products"]  # ein Eintrag pro Zeile in den Einstellungen; leer = keine Begrenzung
namespaces_regex = false  # true: jeder Eintrag ist ein regulärer Ausdruck über den vollständigen Repository-Pfad
review_mode = "ask"       # ask | clone | api
```

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `review_requests` | `false` | Offene Requests, die um Ihr Review bitten, ob das Repository geklont ist oder nicht |
| `open_requests` | `false` | Jeder offene Request Ihres eigenen Namespace und jeder Organisation oder Gruppe, in der Sie Mitglied sind (oder der `namespaces`), nie „alles, was der Token sieht“ |
| `include_drafts` | `false` | Entwurfs-Requests bleiben aus diesen Listen draußen, solange dies nicht an ist |
| `assigned_issues` | `false` | Offene Issues, die Ihnen zugewiesen sind, in jedem Repository |
| `namespaces` | `[]` | Welche Repositories jede Liste behält (Review-Anfragen, zugewiesene Issues, offene Anfragen); leer heißt keine Begrenzung, und `open_requests` durchsucht dann Ihren eigenen Namespace plus jede Mitgliedschaft (GitHub: höchstens 12 werden durchsucht, GitLab: 10 Gruppen und 10 eigene Projekte, Gitea, Forgejo und Gerrit: 10). Ein Eintrag passt auf den vollständigen Pfad eines Repositorys (`group/sub/project`, bei Azure DevOps `Project/repo`, bei Bitbucket Data Center `KEY/repo`), wenn er ihm entspricht oder ein Pfadpräfix ist, das an einem `/` endet: `orbit` behält `orbit/products/x`, nicht `orbitx/y`; die Groß-/Kleinschreibung wird ignoriert. Die Einstellungen zeigen einen Eintrag pro Zeile; eine ältere Datei kann eine kommagetrennte Zeichenkette enthalten (`"orbit, formation"`), die weiterhin geladen und als Liste zurückgespeichert wird |
| `namespaces_regex` | `false` | Jeden `namespaces`-Eintrag als regulären Ausdruck lesen, der gegen den vollständigen Repository-Pfad geprüft wird, so wie Sie ihn schreiben (`^orbit/(products\|infra)/` verankert also am Anfang; ohne `^` oder `$` passt er irgendwo im Pfad; mit `(?i)` wird die Groß-/Kleinschreibung ignoriert). `open_requests` durchsucht dann Ihre Mitgliedschaften, und die Ausdrücke filtern die Zeilen. Ein ungültiger Ausdruck wird in den Einstellungen unter dem Feld angezeigt und nicht gespeichert; in einer von Hand bearbeiteten Datei lässt er die Listen mit einem Hinweis leer |
| `review_mode` | `"ask"` | Was das Prüfen eines Requests tut, dessen Repository nicht geklont ist: `ask`, `clone` (klonen, dann prüfen) oder `api` (über die API des Hosts prüfen) |

Die Antworten werden pro Profil fünf Minuten in `radar-account.json` neben
`config.toml` zwischengespeichert; die Datei ist ein Cache und kann gefahrlos gelöscht werden.

### Der Vertrauensspeicher (nicht in `config.toml`)

Wofür jede Integration und jedes KI-Profil mit API-Schlüssel als vertrauenswürdig galt (seine Adresse,
die Konto-ID, ein angehefteter Zertifikatschlüssel, ob einfaches http erlaubt wurde), liegt in
`trust.toml` im privaten Datenordner, der nur dem Benutzer gehört (`<data>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` unter Windows, `~/.local/share/gitpoulpi/private/`
unter Linux). Er ist bewusst nicht Teil der `config.toml`: Wer die
Konfiguration bearbeiten kann, darf das Vertrauen nicht durch Bearbeiten erweitern können. Ändern Sie ihn mit
`gitpoulpi hosting integrations trust` und `gitpoulpi ai trust` (siehe
[die Sicherheitsprüfung](hosting-integration.md#die-sicherheitsprüfung)); die Datei wird
von GitPoulpi neu geschrieben, nicht von Hand.

## `[mcp]` (was KI-Agenten dürfen)

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `mcp.allow_mutations` | `false` | Aus: MCP-Tools, die irgendetwas ändern, werden abgelehnt; Lesezugriffe, `ui_*` und Vorschläge funktionieren weiter. `true` lässt Agenten das Repository ändern. |
| `mcp.mutation_allowlist` | `[]` | Nicht leer: Nur diese Tool-Namen dürfen etwas ändern (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: lehnt die `ui_*`-Tools ab, die Ihr Fenster bewegen (nicht `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (das Fenster zeigt einen Chip, den Sie bestätigen), `auto` (angewandt, außer Sie sind beschäftigt), `off`. `--ui-control` am Serverbefehl überschreibt es pro Agent. Gilt auch für `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | `ui_propose_*` / `gitpoulpi ui propose` erlauben: vorausgefüllte Dialoge, die Sie selbst bestätigen. |
| `mcp.allow_history_purge` | `false` | Nur in der `config.toml` (keine Zeile in den Einstellungen). `true` führt das Werkzeug `rewrite_purge` für Agenten auf (es braucht weiterhin `allow_mutations`). Aus sieht ein Agent das Werkzeug gar nicht: Ein Bereinigen löscht den alten Verlauf eines Umschreibens, dessen Rückgängig und seine Reflogs endgültig. CLI und TUI unterliegen dieser Sperre nicht. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (und sein Alias `gitpoulpi-mcp`) verweigern den Start, mit einer Meldung, die diesen Schlüssel nennt. Einstellungen > Agenten & MCP > *MCP-Server*. Wird gelesen, wenn ein Agent den Server startet. |
| `mcp.bind` | `"127.0.0.1:8808"` | Die Adresse, auf der `--http` lauscht, wenn Sie keine angeben (`--http ADDR` / `--bind` gewinnen). Nur Loopback, außer `--allow-remote`. Leer oder das alte `"stdio"` bedeuten den Standard. Einstellungen > Agenten & MCP > *Port des MCP-Servers* ändert den Port und behält den Host. |
| `mcp.http_auth` | `true` | `--http` beantwortet nur eine Anfrage mit `Authorization: Bearer <token>` (dem Token von `gitpoulpi mcp token`). `false` entfernt die Prüfung; der Server warnt dann auf stderr, und `--allow-remote` wird abgelehnt. Einstellungen > Agenten & MCP > *HTTP-Authentifizierung*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (ein einmal erzeugtes Zertifikat im privaten Datenordner, sein SHA-256-Fingerabdruck wird beim Start ausgegeben) oder `files` (`tls_cert` und `tls_key`). Bei eingeschaltetem TLS beendet der Server TLS selbst, und es gibt keinen unverschlüsselten Listener. Einstellungen > Agenten & MCP > *TLS*. |
| `mcp.tls_cert` | `""` | PEM-Zertifikatskette, die mit `tls = "files"` verwendet wird. |
| `mcp.tls_key` | `""` | PEM-Privatschlüssel, der mit `tls = "files"` verwendet wird. |
| `mcp.behind_proxy` | `false` | Sie erklären, dass ein Tunnel oder Reverse-Proxy vor dem Endpunkt die Verschlüsselung übernimmt. Das lässt sich innerhalb des Servers nicht prüfen, daher muss es für `--allow-remote` ohne TLS gesetzt sein. Der Abschnitt zwischen Proxy und Server ist in diesem Netzwerk Klartext. Einstellungen > Agenten & MCP > *Hinter Tunnel oder Reverse-Proxy*. |
| `mcp.allow_sensitive_staging` | `false` | Nur in `config.toml`. Aus: Die MCP-Stage-Tools bieten `allow_sensitive` nicht an, und ein Staging, das eine markierte Datei hinzufügen würde (siehe `[privacy]`), wird mit einer Meldung abgelehnt, die den Agenten anweist, Sie zu fragen. An: Ein Agent darf `allow_sensitive` übergeben. Die CLI und die TUI unterliegen dem nicht: Sie fragen Sie. |

`allow_mutations`, `mutation_allowlist` und `allow_ui` sperren nur den MCP-Server; die CLI
ist Ihre eigene Shell und wird von ihnen nicht gesperrt. Siehe
[MCP und Agenten](mcp-and-agents.md#berechtigungen).

## `[ai]` (eingebaute KI, standardmäßig aus)

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ai.enabled` | `false` | Der Schalter. Aus zeigt sich nirgends etwas von der KI, und nichts wird gesendet. |
| `ai.default_profile` | `"default"` | ID des Profils, das Aktionen nutzen, wenn sie keines nennen. |
| `ai.global_instructions` | `""` | Text, der dem Prompt jeder Aktion hinzugefügt wird. Darf `${repo}`, `${uilang}`, ... nutzen (siehe [KI > Prompt-Variablen](ai.md#prompt-variablen)); dasselbe gilt für die Anweisungen pro Aktion und pro Repository. |
| `ai.actions.<action>.profile` | `""` | Profil für eine Aktion; leer = der Standard. Aktionen: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Ein Workspace (`workspaces.toml`, `[workspace.ai_instructions]` und `[workspace.ai_overrides.<action>]`) und ein Repository können diese Anweisungen ergänzen oder ersetzen: siehe [KI](ai.md#anweisungen). |
| `ai.actions.<action>.instructions` | `""` | Text, der nur für diese Aktion hinzugefügt wird. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` oder `no`: ob der lokale Agent eines Code-Review-Entwurfs für diesen Lauf im Repository arbeitet und dabei das `workdir` des KI-Profils überstimmt. Ein Repository kann ein eigenes setzen (`gitpoulpi ai review-context --repo`). Siehe [KI > Review-Kontext](ai.md#review-kontext). |
| `ai.review.include_claude_md` | `true` | Einem Code-Review-Entwurf die `CLAUDE.md` des Repositorys geben (Wurzel, gelesen auf dem Branch, auf den die Anfrage zielt; bei 200 KB gekürzt). |
| `ai.review.include_agents_md` | `true` | Dasselbe für `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Eine weitere Datei für einen Code-Review-Entwurf: ein Pfad relativ zur Repository-Wurzel, ein absoluter Pfad oder ein Link auf eine Datei eines Code-Hosts (gelesen über das passende Integrationsprofil, sonst anonym). Alle Dateien zusammen werden bei 200 KB gekürzt. |
| `ai.privacy.redact_secrets` | `true` | Ersetzt jedes Geheimnis, das der Scanner in einer Anfrage erkennt (ein Token, einen privaten Schlüsselblock, ein Passwort in einer URL, einen `password = ...`-Wert, der zufällig aussieht), durch `[REDACTED:<rule>]`, bevor sie hinausgeht. Einstellungen > KI zeigt eine rote Warnung, solange es aus ist. |
| `ai.privacy.exclude_sensitive_files` | `true` | Lässt den Diff jeder Datei, die zu `privacy.sensitive_patterns` passt, aus dem Gesendeten heraus. Ein lokaler Agent, der im Repository-Ordner arbeitet, kann Dateien weiterhin selbst lesen: siehe [KI > Datenschutz](ai.md#datenschutz). |
| `ai.limits.conflict_bytes` | `40000` | Höchstzahl Bytes, die ein Merge-Konflikt (seine Blöcke Basis, aktuell und eingehend zusammen) haben darf, wenn „Lösung vorschlagen“ ihn sendet. Darüber schlägt GitPoulpi nicht fehl: Es warnt und bietet *Trotzdem senden* (nur diese Anfrage), *Einstellung öffnen* und *Abbrechen* an; ein Konflikt wird nie gekürzt. Das Limit ist GitPoulpis eigene Schranke, nicht die des Modells: Erhöhen Sie es, wenn Ihr Modell genug Platz hat. Zwischen 1000 und 50000000 gehalten; einstellbar unter Einstellungen > KI > Limits. Die übrigen Limits unten funktionieren genauso und stehen alle in dieser Gruppe. |
| `ai.limits.diff_bytes` | `200000` | Höchstzahl Bytes des Diffs, den eine Nachricht zu einem Commit, eine Erklärung, ein Stash-Name, eine Pull-Request-Beschreibung, ein Commit-Plan oder eine Commit-Aufteilung tragen darf, und des gesamten Diffs eines Code-Reviews. Darüber wird nichts stillschweigend gekürzt: In der TUI bietet *Über dem KI-Limit* *Alles senden* (nur diese Anfrage, nichts gekürzt), *Gekürzt senden* (das Ende wird ausgelassen, wie bisher), *Einstellung öffnen* und *Abbrechen* an; CLI und MCP kürzen und melden es in `truncated` (`--send-all` sendet alles). Zwischen 1000 und 50000000 gehalten. |
| `ai.limits.review_file_bytes` | `200000` | Höchstzahl Bytes des Diffs einer Datei in einem Code-Review. Darüber dieselbe Frage und dieselben zwei Antworten; *Gekürzt senden* kürzt diese Datei mit einem sichtbaren Hinweis. Gleicher Bereich. |
| `ai.limits.review_text_bytes` | `200000` | Höchstzahl Bytes der Beschreibung des begutachteten Pull Requests. Darüber kürzt *Gekürzt senden* die Beschreibung mit einem Hinweis `[text cut]`. Gleicher Bereich. |
| `ai.limits.review_threads_bytes` | `200000` | Höchstzahl Bytes der Liste bereits vorhandener Review-Kommentare (damit das Modell sie nicht wiederholt). Darüber kürzt *Gekürzt senden* die Liste. Gleicher Bereich. |
| `ai.limits.review_context_file_bytes` | `200000` | Höchstzahl Bytes einer Projekt-Kontextdatei (`CLAUDE.md`, `AGENTS.md`, die zusätzliche Datei), die ein Code-Review erhält. Darüber kürzt *Gekürzt senden* die Datei mit einem Hinweis. Gleicher Bereich. |
| `ai.limits.review_context_bytes` | `200000` | Höchstzahl Bytes aller Kontextdateien zusammen. Darüber kürzt *Gekürzt senden* die Datei, die das Limit überschreitet, und lässt die danach aus. Gleicher Bereich. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Höchstzahl Bytes von allem, was ein entworfener Antwort- (oder Issue-Beschreibungs-)Text außer Ihrem eigenen Text erhält: das Element und seine Unterhaltung. Darüber entfallen die ältesten Kommentare zuerst, und die Kürzung wird in `truncated` gemeldet. Derselbe Bereich wie die anderen Byte-Limits. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Höchstzahl Bytes einer Repository-Datei für eine entworfene Antwort. Gilt, wenn die KI das Repository liest. Derselbe Bereich. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Höchstzahl Bytes der Repository-Übersicht für eine entworfene Antwort. Gilt, wenn die KI das Repository liest. Derselbe Bereich. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Höchstzahl Suchtreffer je Suchbegriff einer entworfenen Antwort. Gilt, wenn die KI das Repository liest. Auf 1 bis 200 begrenzt. |
| `ai.limits.hosting_reply_terms` | `8` | Höchstzahl Suchbegriffe, die eine entworfene Antwort nachschlägt. Gilt, wenn die KI das Repository liest. Auf 1 bis 50 begrenzt. |
| `ai.limits.<limit>_enabled` | `true` | Ob das gleichnamige Limit gilt, ein Schlüssel je Limit oben (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): das Kästchen direkt vor seiner Zahl unter Einstellungen > KI > Limits. `false` heißt: kein Limit für diese Eingabe, sie wird vollständig gesendet, ohne Rückfrage, und nichts wird als gekürzt gemeldet (CLI und MCP eingeschlossen). Die Zahl bleibt in der Datei, `true` bringt also dasselbe Limit zurück. Fehlt der Schlüssel, gilt `true`. |
| `ai.hosting_reply.base_prompt` | `""` | Der Basis-Prompt der beiden Schreibaktionen (`hosting_reply`, `issue_body`). Leer verwendet den eingebauten; Text hier ersetzt ihn, und die Anweisungsebenen folgen weiterhin. Bearbeitet in Einstellungen > KI > Antworten auf einem Host. |
| `ai.hosting_reply.read_repository` | `false` | Ob „Die KI das Repository lesen lassen“ vorab angekreuzt ist. Standardmäßig aus: Das Repository wird nur gelesen, wenn Sie es für den jeweiligen Fall ankreuzen. Ein lokaler Agent oder ein API-Profil liest es dann wie im [KI-Kapitel](ai.md#repository-zugriff) beschrieben. |
| `ai.hosting_reply.reuse_agent_session` | `true` | Die Sitzung eines lokalen Agenten zwischen zwei Antworten behalten, wenn sein Harness das unterstützt. Wirkt, sobald die KI das Repository lesen darf. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Wie lange ein für eine Antwort gebauter Repository-Kontext wiederverwendet wird. Auf 1 bis 1440 begrenzt. Wirkt, sobald die KI das Repository lesen darf. |
| `ai.sent_preview.<action>` | `true` | Ein Schlüssel je Aktion (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): „Was gesendet wird“ anzeigen, bevor die Anfrage hinausgeht. „Für ... nicht mehr anzeigen“ im Dialog schreibt `false`; Einstellungen > KI > *Gesendetes anzeigen vor...* schaltet sie wieder ein. `rewrite_script` und `rewrite_rules` werden akzeptiert, haben aber keine Wirkung: Die Dialoge zum Umschreiben der Historie zeigen immer ihren eigenen Bereich. `worktree_name` wird ebenfalls akzeptiert, hat aber auch keine Wirkung: Die Aktion sendet nur, was Sie im Dialog Worktree erstellen getippt haben, und die Namen der lokalen Branches. |

Die eigene Tabelle `[preferences.ai_review]` eines Repositorys (in seiner `repo-state.toml` oder, bei einem nicht
geklonten Repository, der Eintrag in `remote-reviews.toml`) nimmt dieselben Schlüssel, alle optional, plus
`no_extra_file = true`: keine zusätzliche Datei für dieses Repository, was auch immer `ai.review.extra_file` sagt. Ein
nicht gesetzter Schlüssel, ein nicht gesetztes `extra_file` und ein fehlendes `no_extra_file` erben den globalen Wert;
`extra_file` auf eine Datei zu setzen löscht den Schalter und umgekehrt.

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

`harness` wählt die Vorschläge, die Einstellungen > KI anbietet (Argumente ohne
Oberfläche, Optionen, Modelloption und -liste, Umgebungsvariablen) unabhängig von
`command`; beide Schlüssel werden aus der Datei weggelassen, wenn sie leer sind.
Umgebungswerte werden nie protokolliert und in den Einstellungen verborgen, wenn sie wie
Geheimnisse aussehen.

Einstellungen > KI bietet Voreinstellungen für `harness`/`command`/`args`/`env` (die
gängigen Agenten-CLIs mit ihren Optionen ohne Oberfläche, ihrer Modelloption und nützlichen
Umgebungsvariablen) und für `kind`/`base_url`/`model` (die gehosteten und lokalen
HTTP-Anbieter); siehe [KI > Die KI konfigurieren](ai.md#die-ki-konfigurieren).

Ein Profil namens *Default* wird angelegt, wenn es keines gibt. Alte Dateien mit
`[[ai.presets]]` / `[ai.defaults]` werden beim Laden migriert und in `[[ai.legacy_presets]]`
aufbewahrt. Alles andere: [KI-Unterstützung](ai.md).

## `[repos]`, `[session]`

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `repos.clone_root` | `""` | Wo der Klon-Dialog beginnt; leer = `%USERPROFILE%\source\repos` oder `~/src`. |
| `repos.clone_start_source` | `"last"` | Die Quelle, bei der der Klon-Dialog beginnt: `last` (Standard, oder leer) = die Quelle, die beim letzten Schließen angezeigt wurde, `url` = immer Per URL klonen, oder die ID eines Integrationsprofils (`id` in seinem `[[integrations]]`-Eintrag). Ein Profil, das fehlt, deaktiviert oder nicht verbunden ist, fällt auf Per URL klonen zurück. Die letzte Quelle selbst ist Zustand und steht in `clone-source.toml` im Konfigurationsordner, nicht hier. |
| `repos.browse_root` | `""` | Wo Durchsuchen sich öffnet; leer = der zuletzt gewählte Ordner, dann Home. |
| `repos.show_hidden` | `false` | Die Ordnerauswahl zeigt versteckte Ordner (`Alt+H` schaltet um und speichert es). |
| `repos.show_siblings` | `false` | Der linke Baum der Ordnerauswahl listet auch die anderen Ordner jeder geöffneten Ebene, als echte Hierarchie (`Alt+S` schaltet um und speichert es). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Wo GitPoulpi ablegt, was es sich über ein Repository merkt (Ref-Filter, Faltzustand, die persönliche Workflow-Überschreibung, den Hosting-Cache): `in_git_dir` = `<git dir>/gitpoulpi` (von allen Worktrees geteilt, erscheint nie in `git status`), `in_worktree` = `<repo>/.gitpoulpi` (der einzige Ort, an dem ein Team `workflow.toml` committen kann), `user_data` = `<OS-Datenordner>/repos/<name>-<id>` (`%APPDATA%\GitPoulpi\data` unter Windows, `$XDG_DATA_HOME/gitpoulpi` unter Linux, `~/Library/Application Support/GitPoulpi` unter macOS). Der alte Wert `".gitpoulpi"` bedeutet weiterhin `in_worktree`. Eine Änderung verschiebt nichts zurück: Daten in einem alten `<repo>/.gitpoulpi` werden beim ersten Bedarf an den gewählten Ort verschoben. |

## `[log]` (das Anwendungsprotokoll)

Was der Tab „Anwendung“ des Aktivitätsprotokolls zeigt und was „Diagnose kopieren“ zitiert. Einzelheiten: [Wenn etwas fehlschlägt](troubleshooting.md#wenn-etwas-fehlschlägt).

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `log.level` | `"info"` | Die ausführlichste Zeile, die noch aufgezeichnet wird: `error`, `warn`, `info`, `debug` oder `trace`. Das Stufenfeld im Aktivitätsprotokoll ändert sie (und speichert sie hier). |
| `log.retention_days` | `7` | Tage, für die Protokolldateien aufbewahrt werden, der heutige eingeschlossen: 1 bis 3650, zehn Jahre (ein größerer oder kleinerer Wert wird begrenzt). Immer eine Anzahl Tage, in welcher Einheit Einstellungen sie auch zeigt. Ältere Dateien werden beim Start von GitPoulpi gelöscht. Die Datei eines Tages ist außerdem durch `log.max_file_mb` begrenzt, der ungünstigste Fall liegt also bei etwa `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | Die Einheit, in der Einstellungen `log.retention_days` zeigt: `days`, `weeks`, `months`, `years` oder `auto`. Nur Anzeige, sie ändert nie, wie lange Dateien aufbewahrt werden. Eine Woche sind 7 Tage, ein Monat 30 Tage (kein Kalendermonat, also immer dieselbe Zahl von Tagen, wann auch angewendet) und ein Jahr 365 Tage. `auto`, und eine Konfiguration aus der Zeit vor diesem Schlüssel, wählt die größte Einheit, die die Tage ohne Rest teilt (14 Tage lesen sich als „2 Wochen“, 45 Tage als „45 Tage“). Eine Einheit, die die Tage nicht teilt (`retention_days = 10` mit `weeks`), wird ignoriert, und die Tage werden gezeigt. Einstellungen schreibt beide Schlüssel; ein älteres GitPoulpi ignoriert die Einheit und liest weiter die Tage. |
| `log.max_file_mb` | `5` | Die Datei eines Tages wird bei dieser Größe in eine einzige `.old`-Sicherung rotiert, ein Tag belegt also nie mehr als das Doppelte. |
| `log.max_file_unit` | `"auto"` | Die Einheit, in der Einstellungen die Größe zeigt: `mib`, `gib` (1024 MiB) oder `auto`. Nur Anzeige: Die Größe sind immer `max_file_mb` MiB, 1 bis 1024. |
| `log.timings` | `true` | Der Tab Git-Vorgänge des Aktivitätsprotokolls zeigt, wie lange jeder Vorgang gedauert hat (`Push - 123 ms`: Repository öffnen, Aktualisieren, Fetch, Pull, Push, Commit, Checkout, Merge, Rebase, Stash, Klonen). Die Dauer misst das Fenster, von der Anfrage bis zur Antwort des Daemons, sie enthält also die IPC-Laufzeit. Aus: keine Dauer und keine Einträge für erfolgreiche Vorgänge. Fehlschläge werden immer aufgelistet. |
| `log.extended` | `false` | „Erweiterte Protokollierung“: Der Tab Git-Vorgänge listet auch die Hintergrundvorgänge (die periodische Aktualisierung, die den Status abfragt, Auto-Fetch) mit ihrer Dauer auf. Sie werden immer auf Stufe `debug` ins Anwendungsprotokoll geschrieben. |
| `log.git_timings` | `false` | „Git-Zeiten im Aktivitätsprotokoll anzeigen“: Jeder Git-Aufruf des Fensters wird mit dem Backend aufgeführt, das ihn ausgeführt hat (`git2`: libgit2, mit System-Git dahinter für das, was libgit2 nicht kann; `system`: System-Git; `wsl`: Git in WSL), jeder Git-Prozess mit dem Git, das ihn ausgeführt hat (`system git` oder `wsl`), seinen Argumenten und seiner Dauer, die Zeit im Prozess, der Vorgang, zu dem er gehört, und die Laufzeit hin und zurück. Jeder Aufruf ist eine Zeile des Anwendungsprotokolls (Tab Anwendung des Aktivitätsprotokolls); der Tab Git-Vorgänge erhält einen Eintrag pro Aktion (ihre Aufrufe) und einen pro Aktualisierung nach einer Aktion (die Zeit von der Antwort der Aktion bis zum Neuzeichnen, aufgeteilt in Warten, Lesen und Zeichnen, dann jeder Lesevorgang). Die Dauer eines Prozesses reicht bis zum Start des nächsten, schließt also das Lesen seiner Ausgabe ein. Wirkt sofort. |
| `log.commit_count` | `"system-git"` | Wie die Statuszeile die Gesamtzahl für `geladen / gesamt` ermittelt. `"system-git"` führt `git rev-list --count` aus (ein Prozess, auf einem normalen Rechner am schnellsten: Git liest die Commit-Graph-Datei). `"libgit2"` zählt im Prozess mit einem libgit2-Revwalk und startet nichts: Wählen Sie es, wo das Starten eines Prozesses langsam ist; bei 50 000 Commits dauert es im Hintergrund etwa 200 ms statt 12 ms, aber es wird kein Prozess gestartet. `"off"` zählt nie: Die Statuszeile zeigt nur die geladenen Commits. Wirkt sofort. Eine nach Pfad gefilterte Zählung nutzt immer das System-Git. |
| `log.use_mailmap` | `true` | Jeden Autor im Log, in Blame und im Dateiverlauf so zeigen, wie ihn die `.mailmap` des Repositorys (und `mailmap.file`) nennt: Der Daemon fragt Git nach `%aN`/`%aE` (System-Backend) oder wendet dieselben Dateien selbst an (libgit2-Backend), die Antwort ist also identisch. Die gespeicherten Commits werden nicht geändert und nichts wird umgeschrieben. Die Suche im Log nach Autor findet die Namen, wie sie angezeigt werden. Wirkt sofort; das Log liest innerhalb seiner 2-s-Abfrage neu. |

Die Dateien heißen `gitpoulpi-YYYY-MM-DD.log` und liegen im Statusordner des Betriebssystems (`~/.local/state/gitpoulpi/logs` unter Linux; `<cache>\logs` unter Windows und macOS; `<config>/cache/logs` mit `GITPOULPI_CONFIG_DIR`). Tokens, Passwörter und `Authorization`-Header werden maskiert, bevor etwas geschrieben wird.

## `[search]` (die Suche im Workspace)

Was `gitpoulpi search` (und sein MCP-Tool) durchsucht. Details: [Workspaces und Suche in der CLI](cli-reference.md#workspaces-und-suche).

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `search.commit_limit` | `200000` | Commits (neueste zuerst, über jeden Branch, Remote-Branch und Tag), deren Nachrichten der Suchindex pro Repository im Speicher hält, je etwa 100 Byte plus die Nachricht. Ein größerer Verlauf wird dort abgeschnitten, und die Antwort sagt, dass sie `partial` ist. `0` schaltet die Commit-Suche aus (Branches, Tags, Stashes und Worktrees werden weiter durchsucht). Live gelesen: Die nächste Suche befolgt eine Änderung. |

## `[rewrite]` (Verlauf umschreiben)

Was `gitpoulpi rewrite` und die Werkbank zum Umschreiben des Verlaufs schützen. Details: [Verlauf umschreiben](history-rewrite.md).

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Branches (Namen oder Muster, bei denen `*` beliebigen Text trifft), die ein Umschreiben in Ruhe lässt, wenn sie schon gepusht sind, außer der Lauf nennt sie (`--include-protected BRANCH`; `--include-all-protected` für den Push; das Kästchen pro Branch in der Werkbank). Kommt zu den Basen hinzu, die die `workflow.toml` eines Repositorys als `protected` markiert. Der Push eines Umschreibens überspringt sie ebenso. Das ist der eigene Schutz von GitPoulpi: Ob der Force-Push angenommen wird, entscheidet weiterhin der Branch-Schutz des Hosts. Wirkt sofort: Die nächste Vorschau beachtet eine Änderung. |
| `rewrite.external_scripts` | `["shell"]` | Welche externen Skriptsprachen die Skriptregel verwenden darf: beliebig aus `"shell"` (bash oder sh; pwsh oder powershell für PowerShell-Skripte), `"python"`, `"lua"` (ein installiertes Lua; das eingebaute Lua ist immer an und braucht keinen Eintrag). **Ein externes Skript hat keine Sandbox: Es läuft mit Ihren Rechten.** Eine Sprache, die nicht in der Liste steht, ist in der Werkbank ausgegraut und wird von CLI, MCP und Daemon abgelehnt (`scripts_disabled`). Auch wenn sie in der Liste steht, läuft ein externes Skript aus dem Repository oder einem geteilten Rezept erst, nachdem Sie ihm vertraut haben (`gitpoulpi rewrite script trust FILE` oder die Frage in der Werkbank); das Vertrauen hängt am Inhalts-Hash des Skripts, ein geändertes Skript fragt also erneut. Python schalten Sie in der `config.toml` ein (eine Liste lässt sich nicht mit `config set` setzen): `[rewrite]`, dann `external_scripts = ["shell", "python"]`. Wirkt sofort. |
| `rewrite.script_timeout_ms` | `5000` | Wie lange ein externes Skript Zeit hat, einen Commit zu beantworten. Bei einer Zeitüberschreitung wird der ganze Prozessbaum beendet und das Umschreiben schlägt fehl (`script_failed`, mit dem Commit); nichts hat sich bewegt. `0` gilt als der Standard. Wirkt sofort. |
| `rewrite.script_timeout_unit` | `"auto"` | Die Einheit, in der Einstellungen das Zeitlimit zeigt: `milliseconds`, `seconds` oder `auto`. Nur Anzeige: Das Limit sind immer `script_timeout_ms` Millisekunden. Einstellungen akzeptiert 1 bis 600000 (zehn Minuten); `0` gilt weiter als der Standard. Wirkt sofort. |
| `rewrite.script_total_timeout_s` | `3600` | Wie lange ein Durchlauf eines externen Skripts insgesamt dauern darf. `0` gilt als der Standard. Wirkt sofort. |
| `rewrite.script_total_timeout_unit` | `"auto"` | Die Einheit, in der Einstellungen das Zeitlimit zeigt: `seconds`, `minutes`, `hours` oder `auto`. Nur Anzeige: Das Limit sind immer `script_total_timeout_s` Sekunden. Einstellungen akzeptiert 1 bis 86400 (ein Tag); `0` gilt weiter als der Standard. Wirkt sofort. |

## `[updates]` (die Suche nach einem neueren Release)

Was der Versions-Chip der Titelleiste bei neueren Releases tut. Details: [Updates](updates.md).

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` fragt einmal täglich im Hintergrund bei GitHub nach, ob es ein neueres Release gibt, und macht aus dem Versions-Chip `vX.Y.Z verfügbar`. `"auto"` lädt das Update zusätzlich von selbst herunter und legt es bereit, wenn dieser Build aus einem Release-Archiv stammt (vor dem Neustart wird weiterhin gefragt); bei jedem anderen Build verhält es sich wie `"notify"`. `"off"` stellt nie eine Anfrage. Wirkt sofort. |
| `updates.channel` | `"stable"` | `"stable"` berücksichtigt nur vollständige Releases; `"prerelease"` bietet auch Release Candidates an (`-rc.1`). Wirkt sofort. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | Das `owner/name` auf github.com, dessen Releases geprüft werden. Solange dieses Repository privat ist, antwortet GitHub mit 404, sofern kein Token für github.com gespeichert ist (Einstellungen > Integrationen); ohne eines scheitert die Prüfung leise und schreibt eine Zeile ins Anwendungsprotokoll. |

Ein Administrator kann `mode`, `channel` (als `release_channel`) und `repo` sowie einige weitere Update-Optionen in einer computerweiten Richtliniendatei oder der Windows-Registry festlegen. Ein Schlüssel, den die Richtlinie setzt, gewinnt gegenüber der `config.toml` und erscheint in den Einstellungen als **Vom Administrator festgelegt**. `mode` in der Richtlinie ist eine Obergrenze: Sie können einen niedrigeren Wert wählen, nie einen höheren. Siehe [Unternehmensverteilung](enterprise-distribution.md#die-richtliniendatei-und-die-registry).

## `[privacy]` (sensible Dateien)

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Pfadmuster im gitignore-Stil. Ein Muster ohne `/` passt auf den Dateinamen in beliebiger Tiefe, eines mit `/` auf den ganzen Pfad (ein führendes `/` verankert es an der Wurzel); `*` und `?` bleiben innerhalb eines Ordners, `**` überschreitet Ordner; ein `!` erlaubt wieder, was ein früheres Muster erfasst hat, und die letzte Übereinstimmung gewinnt; Groß-/Kleinschreibung wird ignoriert. Wird vom Staging-Schutz und von `ai.privacy.exclude_sensitive_files` verwendet. |
| `privacy.staging_guard` | `true` | Beim Stagen einer Datei, die zu einem Muster passt oder deren Inhalt ein erkanntes Geheimnis enthält, wird zuerst gefragt (TUI), es wird abgelehnt, außer `--allow-sensitive` ist angegeben (CLI) oder `mcp.allow_sensitive_staging` erlaubt dem Agenten, `allow_sensitive` zu übergeben (MCP). Textdateien bis zu 1 MiB je Datei und 32 MiB insgesamt werden gelesen; Binärdateien werden nur nach Namen geprüft. Siehe [Staging und Committen](staging-and-committing.md#sensible-dateien). |

## `[conflict_prevention]` (Basis-Branch-Listen)

Welche Branches die proaktive Konflikterkennung als Basis des aktuellen Branches annehmen darf, ist eine Liste von Mustern (siehe [Merge-Konflikte lösen](merge-conflicts.md#konfliktvermeidung)). Listen können benannt und geteilt werden; Einstellungen > Konfliktvermeidung bearbeitet sie.

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `conflict_prevention.default_list` | `""` | Der Name der Liste, die ein Repository verwendet, wenn es keine eigene hat. Leer oder ein Name, den keine Liste hat, bedeutet das integrierte `**` (jeder Branch). Wird bei jeder Prüfung neu gelesen, eine Änderung gilt also für geöffnete Repositories ohne Neustart. |
| `conflict_prevention.lists` | keine | Die benannten Listen, je eine Tabelle: `[conflict_prevention.lists.release]` mit `patterns = ["origin/release/**", "!origin/release/old"]`. Leere `patterns` erlauben jeden Branch. Das Bearbeiten einer Liste gilt für jedes Repository, das ihr folgt. |

Welcher Liste ein Repository folgt, steht in seiner `repo-state.toml` (unten). Vorrang: die eigenen Muster des Repositorys, dann die benannte Liste, der es folgt, dann `default_list`, dann `**`.

## `[installation]` (ein Eintrag pro GitPoulpi auf diesem Rechner)

Mehrere Installationen können sich eine `config.toml` teilen (ein Paket, ein Dev-Checkout, ein cargo-Build, ein entpacktes Archiv). Jede wird an ihrem Ordner erkannt (eine 16-stellige Hex-ID) und führt ihr Aussehen und ihre Namen in `[installation.settings.<id>]`, sodass Farbe oder Aliasse einer Installation nie die einer anderen ändern. Bis Sie eine wählen, ist keine Installation die primäre; die primäre besitzt die schlichten Starternamen `GitPoulpi` und die gemeinsamen Schlüssel `ui.logo_color`, `ui.command_alias` und `ui.command_alias_add`, die ältere Versionen lesen. Von GitPoulpi selbst geschrieben (und von `set_installation_in_file`), nicht von `config set`.

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `installation.primary` | fehlt | Die ID der primären Installation. Fehlt sie: keine. |
| `installation.settings.<id>` | keine | Eine Tabelle pro Installation: `path` (ihr Ordner, bei einem Umzug aktualisiert), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informativ), `name` (der Startername, `GitPoulpi (<label>)`, beim ersten Start festgeschrieben), `desktop_name` (der Startername des Desktop-Programms; leer: `GitPoulpi Desktop`, nummeriert `GitPoulpi Desktop 2`, wenn eine andere Installation ihn schon hat, berechnet und nie gespeichert), `name_with_version` (standardmäßig aus; an hängt es `<major>.<minor>` an den Namen an, `GitPoulpi Desktop 1.5` für das Desktop-Programm), `logo_color` (die Oktopusfarbe der Terminal-Oberfläche), `desktop_logo_color` (die Oktopusfarbe des Desktop-Programms, gewählt in seinem Fenster „Über GitPoulpi“ oder seinen Einstellungen; leer: sie trägt `logo_color`, bis die Terminalfarbe zum ersten Mal geändert wird, und behält danach ihre eigene: die Wahl des einen Programms färbt das andere nie um), `command_alias`, `command_alias_add`, `folder_menu_submenu` (leer: der Dateimanager-Eintrag steht auf der obersten Ebene), `env` (leer: die eigene ID; Installationen mit gleichem Namen teilen Daemons, Sitzungen und Rückgängig-Verlauf), `mcp_bind` (leer: `mcp.bind`). Ein leerer Wert fällt bei der primären Installation auf `ui.*` zurück, sonst auf den Standard der Art (ein Dev-Checkout trägt `sun`). |

## `[[sequences]]`

Benannte Aktionssequenzen: eine Liste von Palettenbefehlen, die nacheinander laufen
(zum Beispiel Sicherung: alles stagen, die Nachricht mit der KI schreiben, committen,
pushen). Eine Tabelle pro Sequenz, ihre Schritte als `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # der Slug: ihr Schlüssel in [keybindings.sequence] und ihr CLI-Name
name = "Sicherung"               # Ihr Text, nie übersetzt
description = "Stagen, mit KI-Nachricht committen, pushen"   # optional
scope = "installation"           # installation (Standard) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # die Installations-ID; gesetzt bei scope = "installation"

[[sequences.steps]]
run = "stage_all"                # eine Palettenbefehls-ID

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # eine Vorlage: ${branch} ${date} (jjjj-mm-tt) ${time} (hh-mm) ${n} (erste freie Nummer)
open_tab = true
```

| Schlüssel | Bedeutung |
|---|---|
| `scope` | `installation`: Nur die Installation, deren ID `owner` ist, sieht sie. `machine`: jede Installation, die diese `config.toml` teilt. `repo`: im Repository unter `.gitpoulpi/sequences.toml` abgelegt (dieselbe `[[sequences]]`-Form), nur dort sichtbar und erst, nachdem Sie dieser Datei vertrauen, denn eine committete Datei enthält die Befehle anderer. |
| `steps[].run` | Eine Palettenbefehls-ID, der in Snake-Case geschriebene Name aus `[keybindings.palette]`. Akzeptiert wird nur eine feste Positivliste: Stagen, Commit, Stash push, neuer Branch / Tag, Fetch, Pull, Push (und die Varianten Push an alle, Pull aller, Tags pushen), die KI-Nachrichten- und Commit-Composer-Befehle, das Erstellen von Worktrees, das Öffnen eines Tabs oder Terminals und Force-Push mit Lease. Zerstörerische Befehle (Verwerfen, Reset, Löschen, Worktree entfernen, Stash drop, Verlauf umschreiben, Beenden, Einstellungen) und andere Sequenzen können keine Schritte sein. Ein Schritt, den diese Version nicht kennt, bleibt in der Datei und wird gemeldet. |
| `steps[].pause` | `default`: Der Schritt hält in seinem üblichen Dialog an, wenn er eine Eingabe braucht. `always`: davor anhalten und um Fortsetzen bitten. `never`: nie anhalten; der Schritt braucht dann die Optionen, nach denen sein Dialog gefragt hätte (einen `name` für einen neuen Branch oder Worktree). Force-Push mit Lease kann nicht `never` sein. |
| `steps[].options` | Antworten pro Schritt: `name` (neuer Branch, Tag, Worktree), `branch` (Worktree aus einem gewählten Branch), `open_tab` (den neuen Worktree in einem Tab öffnen), `message` (Commit), `label` (Eintrag von „Öffnen in“), `profile` (Agentenprofil). |
| höchstens 32 Schritte | Eine Sequenz hat zwischen 1 und 32 Schritte. |

Unbekannte Schlüssel einer Sequenz oder eines Schritts bleiben erhalten, wenn GitPoulpi
die Datei neu schreibt. Doppelte IDs unter den Sequenzen, die Sie sehen können, werden
gemeldet. Binden Sie eine mit `[keybindings.sequence] <id> = "<Tastenfolge>"`, zum
Beispiel `backup = "Ctrl+G b"`.
