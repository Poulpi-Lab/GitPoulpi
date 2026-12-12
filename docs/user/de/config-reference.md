[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · **Deutsch** · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Konfigurationsreferenz

Welche Konfigurationsdatei was enthält, wo die Dateien liegen und wie ein Wert gewählt wird. Jeder Schlüssel, sein Standardwert und was er bewirkt, steht auf der Seite seiner Datei: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) und [`desktop.toml`](desktop-toml.md). Sie müssen
eine Datei selten von Hand bearbeiten: Der [Einstellungsbildschirm](settings.md) (`Ctrl+,`)
schreibt sie beim Ändern, und `gitpoulpi config set` ebenfalls.

## Zwei Dateien: `config.toml` und `tui.toml`

Die Einstellungen liegen in zwei Dateien desselben Ordners.

| Datei | Enthält |
|---|---|
| `config.toml` | Alles, was für jede Art, GitPoulpi zu benutzen, gleich ist: Repositories, Konten und Integrationen, Git-Verhalten, KI, MCP, Updates, Installationen, externe Werkzeuge und die wenigen `[ui]`-Schlüssel unter [`[ui]` in `config.toml`](config-toml.md#ui-in-configtoml). |
| `tui.toml` | Die Oberflächeneinstellungen der Terminal-UI: den größten Teil von `[ui]` (Design, Layout, Spalten, Anzeige von Diff und Bildern, Sprache, Maus- und Terminaloptionen, ...), die ganze Tabelle `[keybindings]` und `merge.side_by_side_min_width`. Sie stehen unter [`[ui]` in `tui.toml`](tui-toml.md#ui-in-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) und [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) hat eine dritte Datei, [`desktop.toml`](desktop-toml.md), im selben Ordner:
seine eigene Kopie der oberflächeneigenen `[ui]`-Schlüssel und von `[keybindings]`, dazu einige eigene
Schlüssel (Fenstergröße, Zoom, Menüleiste). Es liest und schreibt `tui.toml` nie. Siehe
[Einstellungen: eine gemeinsame Datei, eine Datei pro Oberfläche](desktop.md#einstellungen-eine-gemeinsame-datei-eine-datei-pro-oberfläche).

- **Wie `tui.toml` entsteht.** GitPoulpi legt sie selbst an, als Kopie der
  Oberflächeneinstellungen aus `config.toml`: wenn die Terminal-UI startet und
  `config.toml` existiert, oder bei der ersten Änderung einer Oberflächeneinstellung.
  `config.toml` wird dadurch nie verändert.
- **Sobald sie existiert, ist sie die einzige Quelle** für die Schlüssel, die sie
  besitzt. Ein Schlüssel, den sie nicht nennt, nimmt seinen Standardwert, nicht den
  Wert, den eine alte `config.toml` dafür noch enthält. Um einen solchen Schlüssel
  zurückzusetzen, entfernen Sie ihn aus `tui.toml`.
- **Ein älteres GitPoulpi**, das neben diesem installiert ist, liest weiter seine
  eigene vollständige `config.toml`. Eine Einstellung, die danach in der älteren
  Version geändert wird, übernimmt die neuere nicht, und umgekehrt.
- **In welcher Datei ein Schlüssel steht.** `gitpoulpi config get <key>` gibt die
  Datei im JSON-Feld `file` aus (mit `--json`), `gitpoulpi config set <key> <value>`
  schreibt in sie, und `gitpoulpi config path` gibt `path` (`config.toml`) und
  `tui_file` (`tui.toml`) aus. `gitpoulpi config get`, `set` und die Variablen
  `GITPOULPI_UI_*` behalten dieselben Schlüsselnamen (`ui.theme`), egal welche Datei
  den Schlüssel enthält; eine Variable gewinnt weiterhin über beide Dateien.
- **Installationen.** Das Aussehen einer Installation, die nicht die primäre ist,
  bleibt in ihrem Eintrag `[installation.settings.<id>]` der `config.toml` (siehe
  [`[installation]`](config-toml.md#installation-ein-eintrag-pro-gitpoulpi-auf-diesem-rechner)).

## Wo sie liegt und wie ein Wert gewählt wird

| | |
|---|---|
| Datei | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), sowie `tui.toml` und `desktop.toml` daneben. `gitpoulpi config path` gibt sie aus. |
| Ein anderer Ordner | `GITPOULPI_CONFIG_DIR=<dir>` verschiebt den ganzen Konfigurationsordner (die Dateien, `sessions/`, die Port-Dateien des Daemons): eine portable Installation, ein Test oder ein Agent, der von Ihren eigenen Einstellungen ferngehalten wird. |
| Vorrang | eingebauter Standard, dann `config.toml` (`tui.toml` für die Schlüssel, die sie besitzt), dann die Variable `GITPOULPI_*`, dann eine Kommandozeilenoption. Der höchste gewinnt. Ein falscher Wert (eine falsch geschriebene Auswahl in der Datei, eine fehlerhafte Variable) ist ein Fehler, nie still ignoriert. |
| Variablen | Schlüssel großschreiben und Punkte in Unterstriche verwandeln: `general.auto_prune` wird zu `GITPOULPI_GENERAL_AUTO_PRUNE`. Nur für Schlüssel, die GitPoulpi tatsächlich liest (nicht die auf den Seiten [`config.toml`](config-toml.md) und [`tui.toml`](tui-toml.md) als *nicht genutzt* markierten, auch keine Listen wie `ui.log_columns_hidden`). |
| Optionen | `--backend git2\|system` legt das Haupt-Git-Backend (`git_backend.main`) eines Daemons fest, den dieser Befehl startet, unabhängig davon, was in den Dateien steht. |
| Tokens und Schlüssel | Nie in dieser Datei. Hosting-Tokens und KI-API-Schlüssel gehen an den Credential-Helper Ihres Systems (Git Credential Manager, libsecret / `pass`, Keychain); die Datei enthält nur eine Referenz (`token_ref`). Ohne Helper schlägt das Speichern eines Tokens mit einer Meldung fehl, und das Token hält nur für die Sitzung. |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` hält die Datei schlank (nur Schlüssel, die jemand gesetzt hat) und behält
Schlüssel, nach denen nicht gefragt wurde, verwirft aber Kommentare. Es lehnt Listen und
ganze Tabellen ab, außer `keybindings.*` (mehrere Tastenfolgen durch Leerzeichen
getrennt; leer hebt die Zuordnung auf). Bearbeiten Sie `[[profiles]]`, `[[integrations]]`
und `[[ai.profiles]]` in den Einstellungen oder von Hand.

## Einstellungen pro Repository: `.gitpoulpi/repo-state.toml`

Im Repository aufbewahrt; der Ordner ignoriert sich selbst (eine `.gitignore` mit `*`),
sodass er nie als Änderung erscheint. Von der TUI und der CLI geschrieben; Sie bearbeiten
ihn selten.

| Schlüssel | Was es ist | Gesetzt mit |
|---|---|---|
| `[preferences] encoding` | Überschreibt hier `git.default_encoding` | Einstellungen > Git & Codierung |
| `[preferences] lfs_enabled` | Überschreibt hier `git.lfs_enabled` | Einstellungen > Git & Codierung |
| `[preferences.git_backend]` | `main` und `[preferences.git_backend.operations]`: die eigenen Git-Backend-Wahlen dieses Repositorys, in der Form von [`[git_backend]`](config-toml.md#git_backend-welche-implementierung-die-git-arbeit-erledigt); sie haben Vorrang vor den globalen | Einstellungen > Git & Codierung (**Git-Backend**, das Haupt-Backend) |
| `[preferences] profile` | Die ID aus `[[profiles]]`, die hier Commits signiert; fehlend bedeutet `general.active_profile` | das Profil-Kombinationsfeld der Symbolleiste, **Repository: Profil wechseln...** |
| `[preferences] autocrlf`, `eol` | *Noch nicht genutzt* | Einstellungen > Git & Codierung |
| `[preferences] push_after_commit` | Den Branch nach jedem Commit an seinen Upstream pushen (aus, wenn nicht vorhanden) | Einstellungen > Repository-spezifische Einstellungen > Commit |
| `[preferences] skip_hooks_by_default` | „Hooks überspringen“ des Commit-Formulars ist vorab angehakt (aus, wenn nicht vorhanden) | Einstellungen > Repository-spezifische Einstellungen > Commit |
| `[preferences] squash_merge` | Der Merge eines lokalen Branches macht einen Squash: stagt, kein Merge-Commit (aus, wenn nicht vorhanden) | Einstellungen > Repository-spezifische Einstellungen > Merge-Optionen |
| `[preferences] template_apply`, `template_strip_comments` | Ein leeres Commit-Formular mit der Vorlage vorbelegen; `#`-Kommentarzeilen beim Commit entfernen (beide aus, wenn nicht vorhanden) | Einstellungen > Repository-spezifische Einstellungen > Nachrichtenvorlage |
| `[preferences] conflict_detection` | Proaktive Konflikterkennung für dieses Repository; fehlend folgt `general.conflict_detection` | Einstellungen > Repository-spezifische Einstellungen > Konfliktvermeidung |
| `[preferences] conflict_base_branches` | Die eigenen Muster des Repositorys für Basis-Branches, eines pro Zeile (weiter als **Eigene Liste** verwendet) | Einstellungen > Repository-spezifische Einstellungen > Konfliktvermeidung |
| `[preferences] conflict_base_source` | Woher die Basis-Branches kommen: `default` (die globale Standardliste), `list` (`conflict_base_list`) oder `own` (`conflict_base_branches`). Fehlend: die eigenen Muster, wenn es welche gibt, sonst der Standard | Einstellungen > Repository-spezifische Einstellungen > Konfliktvermeidung |
| `[preferences] conflict_base_list` | Die `[conflict_prevention.lists.<name>]`, der dieses Repository folgt, wenn die Quelle `list` ist; eine gelöschte Liste fällt auf den Standard zurück | Einstellungen > Repository-spezifische Einstellungen > Konfliktvermeidung |
| `commit-template.txt` (eine Datei neben `repo-state.toml`) | Die Commit-Vorlage; `commit.template` von Git zeigt darauf | Einstellungen > Repository-spezifische Einstellungen > Nachrichtenvorlage |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: die KI-Anweisungen dieses Repositorys | Einstellungen > Repository-spezifische Einstellungen > KI |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` für eine Aktion hier | Einstellungen > Repository-spezifische Einstellungen > KI |
| `default_remote` | Das Remote, das Push/Pull/Fetch per Klick nutzen | Remote-Menü, `gitpoulpi remote default <name>` |
| `hosting_integration` | Das hier festgelegte Profil aus `[[integrations]]` | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Das Anbieter-Projekt, das die PR- / Issue-Listen lesen, als `{ integration, project, filter }`. `filter` ist optional: eine anbietereigene Zusatzklausel (ein Jira-JQL-Fragment, eine Azure-WIQL-Bedingung, Trello-Listennamen), per UND an die Listenabfrage gehängt; GitHub und GitLab ignorieren sie. | Abschnitte der Seitenleiste, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Überschreibt hier `git.merge_fast_forward`: `never`, `allowed` oder `only` | Einstellungen > Repository-spezifische Einstellungen > Merge-Optionen |
| `[preferences] default_push_targets` | Die Remotes, an die ein neuer Branch zusätzlich pusht, in den Branch kopiert, sobald er zum ersten Mal einen Upstream bekommt | Einstellungen > Repository-spezifische Einstellungen > Git & Codierung; siehe [Mehrere Remotes](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Die eigenen Werte dieses Repositorys für die Schlüssel von `[ai.review]` und `[ai.hosting_reply]`; fehlende Schlüssel erben die globalen | Einstellungen > Repository-spezifische Einstellungen > KI |
| `hosting_post_as`, `hosting_identity` | Der Name, unter dem Nachrichten an den Host hier gesendet werden (überschreibt `general.hosting_post_as`), und der Login, der von der ersten mit einem Bot-Token gesendeten Nachricht gelernt wird, wenn keiner gesetzt ist | Einstellungen > Repository-spezifische Einstellungen > SSH & Zugangsdaten; siehe [Unterhaltungen](conversations.md#senden-als) |
| `assignment_blocked` | In den Issues und Pull Requests dieses Repositorys lässt sich aus GitPoulpi nichts zuweisen | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Die Labels, die bei einem Host ohne Workflow die Spalten des Issue-Boards sind, in Board-Reihenfolge | die Schaltfläche **Spalten** des Boards |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Was Sie von jeder Unterhaltung zuletzt gelesen haben (der Rest ist ungelesen), ob Systemereignisse angezeigt werden, und die Kommentare, die diese Installation gesendet hat (die ein Bot bearbeiten oder löschen darf) | von der Unterhaltungsansicht geschrieben |
| `reviews` | Der lokale Zustand des Reviews in der App je Anfrage: ausstehende Kommentare, angesehene Dateien | von der Review-Ansicht geschrieben |
| `hidden_remotes` | Als Ganzes im Graph ausgeblendete Remotes (jeder Branch, auch die später abgerufenen) | das ⊙ und das Menü des Remotes, `gitpoulpi refs hide --remote` |
| `ref_visibility` | Ausgeblendete / solo gestellte Refs | Refs-Seitenleiste, `gitpoulpi refs hide\|show\|solo` |
| `folds`, `collapsed_*_ref_folders` | Eingeklappte Abschnitte der Seitenleiste sowie Branch- und Tag-Ordner. `[folds]` enthält auch `status_folders` (eingeklappte Ordner der Dateibäume Unstaged / Staged) und `commit_folders` (eingeklappte Ordner des Baums der geänderten Dateien eines Commits, für jeden Commit derselbe), jeweils auf 500 Pfade begrenzt, die ältesten fallen zuerst weg | die Seitenleiste, die Dateibäume |
| `pending_auto_stash` | Ein Stash, den GitPoulpi erstellt und nicht zurückgespielt hat | vom Daemon geschrieben; siehe [Auto-Stash](log-and-history.md#auto-stash) |

## Weitere Umgebungsvariablen

| Variable | Wirkung |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Der Konfigurationsordner (siehe oben). |
| `GITPOULPI_TOKEN_<ID>` | Ein Hosting-Token für das Profil `<ID>`, vor dem gespeicherten (CI, einmalige Nutzung). |
| `GITPOULPI_GIT` | Die auszuführende `git`-Datei (Standard: `git` im `PATH`; unter Windows das echte `mingw64\bin\git.exe` hinter dem Shim `cmd\git.exe` von Git for Windows, was pro Aufruf einen Prozess spart). |
| `GITPOULPI_LANG=fr` | Die Sprache der Oberfläche, vor `ui.language` (jeder Wert von `ui.language`; `qps` ist ein Pseudo-Locale für Übersetzer). Ein unbekannter oder leerer Wert wird ignoriert. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Überhaupt keine Bilder, was auch immer die Konfiguration sagt. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Hinweise zur Bildauflösung (Zellgröße in Pixeln; Oversampling, Standard 2, `1` spart CPU). |
| `GITPOULPI_NO_BROWSER=1` | Nie einen Webbrowser starten (die URL wird trotzdem angezeigt). |
| `GITPOULPI_TIMING=1` | Anfragezeiten nach `gitpoulpi-timing.log` im temporären Ordner schreiben (Leistungsberichte). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Nicht auf Enter warten, nachdem die TUI bei einem Fehler beendet wurde. |
