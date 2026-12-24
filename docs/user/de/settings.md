[English](../settings.md) · [Čeština](../cs/settings.md) · **Deutsch** · [Español](../es/settings.md) · [Français](../fr/settings.md) · [Italiano](../it/settings.md) · [日本語](../ja/settings.md) · [한국어](../ko/settings.md) · [Nederlands](../nl/settings.md) · [Polski](../pl/settings.md) · [Português (Brasil)](../pt-BR/settings.md) · [Português (Portugal)](../pt-PT/settings.md) · [Русский](../ru/settings.md) · [Svenska](../sv/settings.md) · [Türkçe](../tr/settings.md) · [Українська](../uk/settings.md) · [简体中文](../zh-CN/settings.md)

# Einstellungen

Öffnen Sie die Einstellungen mit `Ctrl+,`, `Ctrl+N` dann `,`, dem Zahnrad in der
Titelleiste (links neben dem `×`) oder `Ctrl+P` > *Einstellungen*. Der
Einstellungsbildschirm ersetzt das Fenster, solange er offen ist. Schließen Sie ihn mit
dem `✕` oben rechts, `Esc` oder `q`. Er fragt nur dann vorher, wenn beim Schließen
etwas verloren ginge (siehe [Einstellungen schließen](#einstellungen-schließen)).

Änderungen werden sofort gespeichert: Oberflächeneinstellungen (Design, Layout, Spalten,
Anzeige von Diff und Bildern, Tastenkürzel ...) in `tui.toml`, alles andere in `config.toml`,
beide in Ihrem Konfigurationsordner ([warum zwei Dateien](config-reference.md#zwei-dateien-configtoml-und-tuitoml)). Jeden Schlüssel, seinen Standardwert und seine Umgebungsvariable beschreibt die Seite seiner Datei: [`config.toml`](config-toml.md) oder [`tui.toml`](tui-toml.md). Diese Seite beschreibt den
Einstellungsbildschirm.

**Desktop.** [GitPoulpi Desktop](desktop.md) öffnet denselben Bildschirm und schreibt seine Oberflächeneinstellungen in [`desktop.toml`](desktop-toml.md) statt in `tui.toml`, sodass jede Oberfläche ihr eigenes Design, ihre Sprache, ihr Layout und ihre Tastenbelegung behält. Eine mit *(nur Terminal-UI)* gekennzeichnete Zeile wird dort nicht angezeigt; eine mit *(nur Desktop)* gekennzeichnete Zeile gibt es nur dort.

![Der Einstellungsbildschirm: links ein Suchfeld und die Seitenliste, rechts die Seite Allgemein](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings.png)

## Den Einstellungsbildschirm benutzen

| Um | Tun Sie |
|---|---|
| Zwischen Seitenliste und Optionen zu wechseln | `Tab` / `Shift+Tab` oder klicken. |
| Sich zu bewegen | `j` / `k` oder die Pfeiltasten. |
| Eine Option zu ändern | `Enter` oder `Space`, oder klicken Sie auf ihren Wert. Siehe unten. |
| Zu schließen | Klicken Sie auf `✕` oder drücken Sie `Esc` oder `q`. Solange ein Feld, eine Dropdownliste oder eine Bestätigung offen ist, schließt `Esc` nur diese. |

Was `Enter` oder `Space` tut, hängt von der Zeile ab:

- Ein Kontrollkästchen schaltet um.
- Eine Dropdownliste öffnet sich. Die Pfeiltasten wählen, `Enter` übernimmt.
- Ein Text- oder Zahlenfeld beginnt die Bearbeitung. Die Pfeiltasten, `Home`,
  `End`, `Backspace` und `Delete` funktionieren, und ein Klick setzt den Cursor.
  `Enter`, `Tab`, `Up`, `Down` oder ein Klick woanders speichert den Wert. `Esc`
  bricht ab. Ein abgelehnter Wert bleibt rot im Feld, und die Statuszeile nennt den
  Grund.
- Eine Zeile mit Schaltflächen (**Erstellen**, **Entfernen**, **Testen** ...) zeigt nur
  die Schaltflächen, die gerade zutreffen. `Left` / `Right` wählen eine, `Enter`
  drückt sie, oder klicken Sie darauf. Eine Schaltfläche, die etwas löscht, fragt vorher
  nach.

Auf jeder Seite beginnen die Werte in einer Spalte, sodass die Bezeichnungen links und
die Felder rechts untereinander stehen. Ein Text oder eine Zahl ist ein getöntes Band,
eine Auswahl ein Band mit `▾` am Ende, ein Kontrollkästchen ist `[x]`. Eine lange
Bezeichnung wird umbrochen statt abgeschnitten, und in einem schmalen Fenster rutscht
der Wert unter seine Bezeichnung.

Eine ausgegraute Zeile sagt, warum sie inaktiv ist. Zum Beispiel ist **Stärke der
Zeilentönung** ausgegraut, solange **Hintergrund der Graph-Spuren**auf**Aus**
steht.

### Listen

Seiten, die mehrere Einträge derselben Art bearbeiten (Profile, KI, Workflow, Öffnen
in, Bilder), zeigen sie als **Liste links und die Felder des ausgewählten Eintrags
rechts**. In einem schmalen Fenster steht die Liste über den Feldern. Die Liste sieht
überall gleich aus:

- Das Zeichen einer Zeile zeigt ihren Zustand: `●` das aktive Profil, `★` der
  Standardeintrag, `⚠` ein Eintrag, der nicht fertig ist (ein Profil ohne E-Mail), mit
  dem Grund dort, wo sonst die Details stehen.
- Unter der Liste: **+ Hinzufügen**, **Duplizieren**, **Entfernen**, `↑` und `↓`. Eine
  Schaltfläche, die gerade nicht passt (`↑` auf der ersten Zeile), ist abgedunkelt.
  **+ Hinzufügen ▾** öffnet eine Dropdownliste, wenn die Seite Voreinstellungen oder
  Arten anbietet.
- **Entfernen** fragt vorher nach, außer bei einem Eintrag, den Sie gerade erst
  hinzugefügt und nicht bearbeitet haben.
- Ziehen Sie eine Zeile, um sie zu verschieben; ein Balken zeigt, wo sie landet, und
  `Esc` bricht das Ziehen ab. Ein Doppelklick wechselt in die Felder des Eintrags.

| Taste | Wirkung |
|---|---|
| `Up` / `Down`, `Home` / `End`, `PageUp` / `PageDown` | Einen Eintrag auswählen. |
| `Insert` | Einen Eintrag hinzufügen (öffnet die Dropdownliste, wenn es eine gibt). |
| `Ctrl+D` | Den Eintrag duplizieren. |
| `Delete` | Den Eintrag nach einer Bestätigung entfernen. |
| `Alt+Up` / `Alt+Down` | Den Eintrag nach oben oder unten verschieben. |
| `Enter` oder `Right` | Zu den Feldern des Eintrags wechseln. |
| `Left` | Zurück zur Seitenliste. |
| `Alt+Left` / `Alt+Right` | Zwischen dem Tab Allgemein und dem Listen-Tab wechseln (überall auf der Seite). |

Jede dieser Seiten hat unter ihrem Titel zwei **Unter-Tabs**, damit eine Einstellung der Seite nie mit einer Eigenschaft des gewählten Eintrags verwechselt wird: **Allgemein**, die Einstellungen der Seite selbst (das aktive Profil, der Standardeintrag, die Anweisungen, die jede KI-Aktion erhält, die Workflow-Vorlage ...), und ein nach den Einträgen benannter Tab (**Profile**, **Profile (Verbindungen)**, **Einträge**, **Editoren**, **Regeln**), der die Liste und die Felder des gewählten Eintrags enthält. Eine Seite öffnet auf **Allgemein**; die Einstellungen merken sich bis zum Beenden den Tab, auf dem Sie jede Seite verlassen haben, ebenso die Scrollposition und die ausgewählte Zeile jeder Seite (und jedes Tabs). Klicken Sie auf einen Tab oder drücken Sie `Alt+Left` / `Alt+Right`. Die Suche, die `Einstellungen:`-Zeilen (`Settings:`) der Befehlspalette und die Links, die „in den Einstellungen festlegen“ sagen, öffnen den Tab, auf dem die Einstellung liegt.
[Tastatur & Maus](#tastatur--maus) hat dieselben zwei Tabs (**Allgemein**, **Tastenbelegung**).

Die Tasten lassen sich unter **Tastatur & Maus** neu belegen (Kontext *preferences*,
siehe [Tastenkürzel](keybindings.md)).

### Mehrzeilige Editoren

Einstellungen mit mehreren Zeilen (etwa die Pfade des Sparse Checkouts, die Beschreibung der Nachrichtenvorlage, die Basis-Branches der Konfliktvorbeugung und die Workflow-Hooks) öffnen sich mit `Enter` oder einem Klick in einem kleinen Editor; `Ctrl+S` übernimmt den Text, `Esc` verwirft ihn. Die Maus funktioniert dort wie in jedem Textfeld:

- Ein Klick setzt den Cursor an die angeklickte Stelle.
- Ziehen markiert Text; das Mausrad scrollt.
- Ein Doppelklick markiert das Wort unter dem Zeiger.
- `Shift` + Klick erweitert die Markierung vom Cursor bis zum Zeiger.

Die Tastatur bietet dasselbe: `Shift` mit den Pfeiltasten markiert, `Ctrl` mit den Pfeiltasten springt wortweise, `Ctrl+A` markiert alles, `Ctrl+C` und `Ctrl+X` kopieren und schneiden aus.

### Einstellungen schließen

`✕`, `Esc` und `q` tun dasselbe. Die Einstellungen übernehmen jede Änderung sofort,
meist schließen sie also einfach. Sie fragen **Einstellungen schließen?** nur, wenn
etwas verloren ginge:

- die Seite **Workflow** hat ungespeicherte Änderungen;
- die Vorlage für Commit-Nachrichten hat ungespeicherte Änderungen;
- einem Profil fehlt die Autoren-E-Mail (die Commits, die es erzeugt, lassen sich
  Ihnen nicht zuordnen).

Das Fenster bietet **Dorthin** (öffnet diese Seite), **Verwerfen und schließen** oder
**Trotzdem schließen** sowie **Abbrechen**. Die kleinen Editoren innerhalb der
Einstellungen (ein Text mit KI-Anweisungen, ein Workflow-Hook, die Pfade des Sparse
Checkouts) haben ein eigenes `✕` und fragen **Änderungen verwerfen?** nur, wenn ihr Text
bearbeitet wurde.

### Popups über den Einstellungen

Die Titelzeile zeigt den Oktopus und den Namen der Anwendung, wie das Hauptfenster. Ein Klick auf
den Oktopus öffnet „Über GitPoulpi“.

Einige fensterweite Popups öffnen sich über den Einstellungen und geben sie so zurück, wie sie waren
(die Seite, die Scrollposition und nicht gespeicherte Änderungen an Workflow oder Vorlage bleiben):

- die Befehlspalette (`Ctrl+P`),
- die Designauswahl (`Ctrl+N t`, **App: Design ändern...**), die jedes Design gleich auf den
  Einstellungen selbst als Vorschau zeigt; `Esc` stellt das vorherige Design wieder her,
- die Auswahl von Sprache und Graphfarben (`Ctrl+N`, dann dieselben Buchstaben wie im Hauptfenster),
- die Suche im Workspace (`Ctrl+Alt+F`),
- „Über GitPoulpi“ (`Ctrl+N a`, der Oktopus oder **Hilfe: Über GitPoulpi**) und die Hilfe (`?`).

Jedes schließt mit `Esc`, mit seinem eigenen `✕` oder mit einem Klick daneben. Befehle, die auf das
wirken, was die Einstellungen verdecken (ein Tab, ein Branch, ein Diff...), stehen in der Palette,
sind aber ausgegraut mit „zuerst die Einstellungen schließen“, und die `Ctrl+N`-Kürzel dafür zeigen
diese Zeile am unteren Rand der Einstellungen: die Einstellungen schließen, dann den Befehl ausführen.

`Ctrl+N` zeigt ein Badge auf jedem Bedienelement der Seite: dem Suchfeld, der Seitenliste (ein Badge, auf der aktuellen Seite), den Unter-Tabs, der Liste und ihren Schaltflächen, jedem Feld auf dem Bildschirm und dem Schließen-Kreuz. Drücken Sie das Zeichen eines Badges, und es geschieht dasselbe wie bei einem Klick auf dieses Element: Ein Textfeld wird zum Bearbeiten geöffnet, ein Kontrollkästchen wird umgeschaltet, eine Dropdownliste öffnet sich, eine Schaltfläche wird ausgeführt. `Esc` bricht ab. Ein aus dem Sichtbereich gescrolltes Feld hat kein Badge. Solange Sie in ein Feld tippen oder eine Dropdownliste, ein Editor oder die Suche offen ist, gehört `Ctrl+N` diesem Element. Siehe [Badges](keybindings.md#badges).

### Das Suchfeld

Das Feld oben in der Seitenliste durchsucht Name und Beschreibung jeder Option auf
jeder Seite. Klicken Sie hinein oder drücken Sie `/` oder `Ctrl+F` und tippen Sie.
Eine Trefferliste klappt auf. Jeder Treffer zeigt die Option und ihre Seite. `Up` /
`Down` wählen, `Enter` springt zur Option, `Esc` schließt die Liste.

![Suche nach „diff“ in den Einstellungen: die passenden Optionen der Seiten KI und Diff & Editor](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-search.png)

## Einstellungen über die Befehlspalette

Die meisten Einstellungen lassen sich ändern, ohne diesen Bildschirm zu öffnen: Geben Sie in der Befehlspalette (`Ctrl+P`) `Einstellungen:` (oder `Settings:`) ein. Die Zeilen werden aus den Feldern der Seiten erzeugt, eine neue Einstellung erscheint also an beiden Orten.

- Ein Kontrollkästchen heißt **Einstellungen: ... umschalten**. Es schaltet sofort um, und die Zeile zeigt `[x]` oder `[ ]`.
- Eine Auswahlliste heißt **Einstellungen: ...**. `Enter` beschränkt die Palette auf ihre Werte, der aktuelle ist als `aktuell` markiert; `Enter` auf einem Wert wählt ihn.
- Eine Zahl oder ein Text öffnet eine Eingabe mit dem aktuellen Wert. Ein Wert, den die Seite ablehnen würde (keine Zahl, außerhalb des Bereichs), wird genauso abgelehnt, und die Eingabe bleibt offen.
- Eine Einstellung, die ihre Seite braucht (eine Liste, eine Auswahl mit zur Laufzeit ermittelten Optionen), öffnet die Einstellungen dort.

![Die Befehlspalette gefiltert nach Settings: mit einer Zeile je Einstellung und ihrem aktuellen Wert rechts](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/palette-settings.png)

Ein Wert wird in seiner Datei (`tui.toml` oder `config.toml`) gespeichert und genau wie auf der Seite angewendet. Die englischen Wörter des Schlüssels (`remember tabs`) finden die Zeile in jeder Sprache.

## Die Seiten

Die Seitenliste hat zwei Gruppen:

- **Einstellungen**: globale Einstellungen.
- **Repository-spezifische Einstellungen**: Einstellungen für das Repository des
  aktiven Tabs. Sie erscheinen nur, solange ein Repository geöffnet ist.

### Allgemein

![Die Dropdownliste Sprache der Seite Allgemein: Auto und die siebzehn Sprachen, mit einem Suchfeld](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-language.png)

| Option | Was sie tut |
|---|---|
| **Sprache** | Die Sprache der Oberfläche: **Auto** (Ihre Systemsprache, sonst Englisch), English, Français, Español, Português (Brasil), Português (Portugal), Italiano, Deutsch, 简体中文, 日本語, 한국어, Русский, Українська, Polski, Čeština, Nederlands, Svenska, Türkçe. Sie gilt sofort, ohne Neustart. Die Monatsnamen und Daten des Logs folgen ihr. Die Umgebungsvariable `GITPOULPI_LANG` (zum Beispiel `GITPOULPI_LANG=fr`) überstimmt diese Wahl. Die Ausgabe von CLI und MCP bleibt Englisch. |
| **Git-Begriffe übersetzen** | Standardmäßig aus: Commit, Push, Pull, Stash, Tag und die übrigen Git-Begriffe bleiben in jeder Sprache Englisch. An: Das Git-Vokabular der Sprache wird verwendet (Französisch: *Tirer*, *Pousser*, *Remiser*, *Étiquette*). Gilt sofort. |
| **Englische Git-Wörter** | Nur für Japanisch, Koreanisch und Chinesisch: zeigt *stage*, *unstage*, *staged* als englische Wörter statt ihrer Umschrift. Ohne Wirkung, solange **Git-Begriffe übersetzen** an ist. |
| **Tabs merken** | Öffnet beim Start die Tabs der letzten Sitzung wieder. Aus: Ein Start in einem Repository öffnet nur dieses Repository, ein Start außerhalb beginnt auf Home ohne Repository-Tab. Braucht einen Neustart. |
| **Radar aktivieren** | Standardmäßig an ([`general.radar_enabled`](config-toml.md#general)). Aus blendet den Radar-Tab, seine Palettenbefehle und `Alt+R` aus; im Hintergrund wird nichts dafür geladen. Wirkt sofort. Siehe [Radar](radar.md#den-tab-schließen-oder-das-radar-ausschalten). In einem Build ohne Radar nicht sichtbar. |
| **Start-Tab in einem Repository** | Der Tab, auf dem ein Start öffnet, wenn der Ordner, in dem er beginnt, in einem Repository liegt ([`general.startup_tab_in_repo`](config-toml.md#general)): **Aktuelles Repository** (Standard, der Tab dieses Repositorys, bei Bedarf neu geöffnet), **Letzter Tab** (der beim letzten Beenden aktive Tab), **Home**, **Radar**. Ein mit `--repo` angegebenes Repository öffnet immer seinen eigenen Tab. **Letzter Tab** ist Home, wenn **Tabs merken** aus ist oder nichts gemerkt wurde; **Radar** ist Home, wenn das Radar aus ist oder im Build fehlt. Wird einmal beim Start gelesen; erfordert einen Neustart. |
| **Start-Tab außerhalb eines Repositorys** | Der Tab, auf dem ein Start öffnet, wenn der Ordner, in dem er beginnt, kein Repository ist (etwa ein Benutzerordner) ([`general.startup_tab_outside_repo`](config-toml.md#general)): **Home** (Standard), **Letzter Tab**, **Radar**. **Letzter Tab** ist Home, wenn **Tabs merken** aus ist oder nichts gemerkt wurde; **Radar** ist Home, wenn das Radar aus ist oder im Build fehlt. Wird einmal beim Start gelesen; erfordert einen Neustart. |
| **Start-Tab über den Starter** | Der Tab, auf dem ein Start öffnet, wenn GitPoulpi über die Desktop- oder Startmenü-Verknüpfung gestartet wird, die es angelegt hat (sie übergibt `--launcher`), egal in welchem Ordner ([`general.startup_tab_launcher`](config-toml.md#general)): **Letzter Tab** (Standard), **Home**, **Radar**. Hat Vorrang vor den beiden Einstellungen darüber. **Letzter Tab** ist Home, wenn **Tabs merken** aus ist oder nichts gemerkt wurde; **Radar** ist Home, wenn das Radar aus ist oder im Build fehlt. Verknüpfungen einer älteren Version erhalten den Schalter beim nächsten Start. Wird einmal beim Start gelesen; erfordert einen Neustart. Unter Windows wird auch eine an die Taskleiste angeheftete Kopie beim nächsten Start neu geschrieben, und ein Start ohne umgebende Shell (Doppelklick, die angeheftete exe selbst) gilt als Start über den Starter. |
| **Worktree-Tabs gruppieren** | Standardmäßig an ([`general.group_worktree_tabs`](config-toml.md#general)). Die Tabs der verknüpften Worktrees eines Repositorys stehen direkt hinter dem Tab des Repositorys, und ein weggezogener Worktree-Tab springt dorthin zurück. Aus lässt Tabs, wo Sie sie hinlegen. Einschalten gruppiert die offenen Tabs neu. |
| **Klon-Dialog beginnt bei** | Die Quelle, bei der der Klon-Dialog beginnt ([`repos.clone_start_source`](config-toml.md#repos-session)): **Zuletzt verwendet** (Standard, die Quelle, die beim letzten Schließen angezeigt wurde, durch Klonen oder Abbrechen), **Per URL klonen** oder eine Ihrer verbundenen Integrationen. Eine nicht mehr verfügbare Quelle fällt auf Per URL klonen zurück. Ein vom Radar aus gestarteter Klon behält seine eigene Quelle. |
| **Standard-Klonordner** | Wo der Klon-Dialog beginnt. Leer: `%USERPROFILE%\source\repos` unter Windows, sonst `~/src`. |
| **Standardordner für Durchsuchen** | Wo Durchsuchen sich öffnet. Leer: der zuletzt verwendete Ordner, sonst Ihr Home-Ordner. |
| **Speicherort der Repository-Daten** | Wo GitPoulpi seine Daten je Repository ablegt ([`session.per_repo_state_dir`](config-toml.md#repos-session)): **In .git (Ordner gitpoulpi)** (Standard: In Ihrem Arbeitsverzeichnis erscheint nichts, alle Worktrees teilen sie), **Im Arbeitsverzeichnis (Ordner .gitpoulpi)** (ein Ordner `.gitpoulpi`; nötig, um eine gemeinsame `workflow.toml` einzuchecken) oder **In meinem Benutzerdatenordner (außerhalb des Repositorys)**. Ein von einer älteren Version hinterlassener Ordner `.gitpoulpi` wird beim ersten Bedarf an den neuen Ort verschoben und entfernt, sobald er leer ist; eine Datei, die Git verfolgt (eine eingecheckte `workflow.toml`), wird nie verschoben oder gelöscht und bleibt lesbar. |
| **Standard-Branch-Name** | Der erste Branch eines mit Init angelegten Repositorys. Leer: git entscheidet. Er benennt keinen bestehenden Branch um. |
| **Ref-Änderungen sofort anzeigen** | Standardmäßig aus ([`general.optimistic_display`](config-toml.md#general), wirkt sofort). Eingeschaltet zeigen Löschen, Umbenennen, Anlegen oder Fast-Forward eines Branches sowie Anlegen, Verschieben oder Löschen von Tags ihr Ergebnis, bevor die Aktion fertig ist: Die Pille verschwindet, wandert oder erscheint sofort, kursiv als ausstehend gezeichnet, bis das echte Ergebnis eintrifft. Schlägt die Aktion fehl, kehren das Log und der Refs-Bereich zum echten Zustand zurück, und die Statuszeile meldet, dass die vorab gezeigte Änderung zurückgenommen wurde. Solange eine Ref aussteht, wird eine weitere Aktion darauf (ein Checkout, ein Merge, ein Push dieses Tags...) nicht gesendet: Die Statuszeile sagt, auf welche Aktion sie wartet. |
| **Protokollstufe**, **Protokolldateien aufbewahren**, **Maximale Größe einer Protokolldatei** | Das Anwendungsprotokoll hinter dem Aktivitätsprotokoll: die ausführlichste aufgezeichnete Stufe ([`log.level`](config-toml.md#log-das-anwendungsprotokoll)), wie lange Dateien aufbewahrt werden (eine ganze Zahl und eine Einheit, Tage, Wochen, Monate oder Jahre, in einer Zeile: ein Klick auf die Zahl erlaubt das Tippen, Auf und Ab ändern sie schrittweise, Tab wechselt zur Einheit und Enter öffnet deren Liste; höchstens 1 bis 10 Jahre, Standard 1 Woche, [`log.retention_days`](config-toml.md#log-das-anwendungsprotokoll) und [`log.retention_unit`](config-toml.md#log-das-anwendungsprotokoll)) und die Größe, bei der die Datei eines Tages rotiert wird (eine Zahl und MiB oder GiB, 1 MiB bis 1 GiB, [`log.max_file_mb`](config-toml.md#log-das-anwendungsprotokoll) und [`log.max_file_unit`](config-toml.md#log-das-anwendungsprotokoll)). |
| **Dauer der Vorgänge anzeigen**, **Erweiterte Protokollierung** | Der Tab Git-Vorgänge des Aktivitätsprotokolls: die Dauer jedes Vorgangs ([`log.timings`](config-toml.md#log-das-anwendungsprotokoll), standardmäßig an) und auch die Hintergrundarbeit, Aktualisierung und Auto-Fetch ([`log.extended`](config-toml.md#log-das-anwendungsprotokoll), standardmäßig aus). Siehe [Wenn etwas fehlschlägt](troubleshooting.md#das-aktivitätsprotokoll). |
| **Git-Zeiten im Aktivitätsprotokoll anzeigen** | Jeder Git-Aufruf des Fensters, mit dem Backend, das ihn ausgeführt hat (libgit2, System-Git oder Git in WSL), jeder Git-Prozess mit seinen Argumenten, dem Vorgang, zu dem er gehört, und seiner Dauer, sowie die Zeit von der Antwort einer Aktion bis zum Neuzeichnen ([`log.git_timings`](config-toml.md#log-das-anwendungsprotokoll), standardmäßig aus, wirkt sofort). Damit lassen sich Backends oder Einstellungen auf einem Rechner vergleichen. Siehe [Wenn etwas fehlschlägt](troubleshooting.md#das-aktivitätsprotokoll). |
| **Rückgängig aktiviert**, **Tiefe des Rückgängig-Verlaufs**, **Änderungen außerhalb von GitPoulpi aufzeichnen** | Die Gruppe **Rückgängig-Verlauf**. Schaltet Rückgängig ein oder aus und legt fest, wie viele Vorgänge es aufbewahrt (Standard 100, `0` bedeutet unbegrenzt). Rückgängig auszuschalten löscht den Rückgängig-Verlauf, nach einer Bestätigung. Die letzte Option erfasst außerdem, was eine Shell oder ein Agent an Branches, Tags, Stashes und HEAD tut. Siehe [Rückgängig und Wiederholen](undo-redo.md). |

Der Palettenbefehl **App: Sprache wechseln...** (`Ctrl+N l`) öffnet dieselbe
Sprachliste. Dort wird die hervorgehobene Sprache live in der Vorschau gezeigt;
`Enter` behält sie und `Esc` stellt die vorherige wieder her.

### Starter

Die Seite **Starter** (`gitpoulpi ui show settings launcher`) legt eine Verknüpfung an, die GitPoulpi
über den Starter des Betriebssystems startet, in dem Terminal Ihrer Wahl.

**Diese Installation** (erste Gruppe der Seite). Jedes GitPoulpi auf einem Rechner (ein Dev-Checkout, ein Paket, eine portable Kopie) hat einen eigenen Starternamen, eine eigene Farbe, eigene Aliasse und einen eigenen Dateimanager-Eintrag, gespeichert in einer eigenen Tabelle `[installation.settings.<id>]` der `config.toml`; eine Änderung hier berührt nie eine andere Installation. Nichts davon wird im Journal erfasst (es ist Systemintegration; **Entfernen** ist der Weg zurück).

| Zeile | Was sie tut |
|---|---|
| **Installation** | Nur lesbar: Art, Ordner und Umgebung dieser Installation. Auf einer schmalen Seite wird der Ordner in der Mitte mit einer Ellipse gekürzt; die Hilfezeile unter der Zeile hat den vollen Text. |
| **Startername** | Der Name der Verknüpfungen und des Dateimanager-Eintrags dieser Installation. Wird abgelehnt, wenn eine andere, noch vorhandene Installation diesen Namen trägt. Eine Namensänderung benennt die bereits vorhandenen Verknüpfungen dieser Installation um (Startmenü, Desktop, den App-Starter-Eintrag) und beschriftet ihren Dateimanager-Eintrag an Ort und Stelle neu; keiner wird neu angelegt. Die primäre Installation heißt immer `GitPoulpi`. In [GitPoulpi Desktop](desktop.md#der-starter-eintrag) benennt diese Zeile stattdessen die eigenen Starter des Desktop-Programms (leer: `GitPoulpi Desktop`). |
| **Version im Starternamen anzeigen** | Hängt `<Hauptversion>.<Nebenversion>` an den Namen an (`GitPoulpi 1.2`); standardmäßig aus, weil die Verknüpfungen bei jedem Update umbenannt werden. |
| **Oktopus-Farbe** | Die Farbe des Oktopus dieser Installation und ihrer Verknüpfungen (dieselbe Auswahl wie im Fenster „Über GitPoulpi“). In [GitPoulpi Desktop](desktop.md#der-starter-eintrag) ist diese Zeile die eigene Farbe des Desktop-Programms (`desktop_logo_color`); die beiden Farben ändern einander nie. |
| **Primäre Installation werden** | Die primäre Installation trägt den schlichten Namen `GitPoulpi`, die alten Verknüpfungen und die `ui.*`-Schlüssel, die ältere Versionen lesen; standardmäßig ist keine primär. Fragt vorher nach, wenn bereits eine andere es ist. Die bisherige primäre Installation behält ihre Starter unter ihrem eigenen Namen (Windows und Linux). Ein Rollenwechsel (primär werden oder die Rolle abgeben) benennt die Verknüpfungen dieser Installation an Ort und Stelle um, sodass es nie einen Moment ohne Verknüpfung gibt, und verschiebt ihren Dateimanager-Eintrag auf den neuen Namen. |
| **Umgebung** | Installationen derselben Umgebung teilen Fenster, Daemons und Rückgängig-Verlauf; Standard ist die eigene der Installation. Eine Änderung erfordert einen Neustart der geöffneten Fenster dieser Installation. |
| **Untermenü im Dateimanager** | Fasst den Dateimanager-Eintrag unter einem Untermenü mit diesem Namen zusammen; Installationen mit demselben Namen teilen sich eines. Unter macOS nicht verfügbar; Nemo und Thunar zeigen den Eintrag immer auf der obersten Ebene. |
| **Andere: \<Name\>** | Die anderen Installationen auf diesem Rechner. Eine, deren Ordner nicht mehr existiert, hat eine Schaltfläche **Vergessen** (fragt vorher nach), die ihren Eintrag sowie die Starter, Aliasse und Dateimanager-Einträge entfernt, die sie hinterlassen hat. |
| **Alte Starter** | Solange niemand primär ist, werden Starter, die ein älterer Build unter dem schlichten Namen angelegt hat, mit **Primäre Installation werden** und **Alte Starter entfernen** (fragt vorher nach) aufgelistet. Ein einmaliger Hinweis in der Statuszeile verweist hierher. |

Die Palette hat **Starter: Primäre Installation werden**, **Starter: Alte Starter entfernen** und **Starter: Verschwundene Installationen vergessen**, und jede Zeile ist ein `Settings:`-Eintrag. Die Zeilen für Befehlsaliasse weiter unten gehören dieser Installation (für einen Dev-Checkout werden `gpd` / `gpda` vorgeschlagen); ein Alias, den eine andere Installation angelegt hat, zeigt **Genutzt von \<Name\>** und lässt sich hier nicht erstellen.

| Zeile | Was sie tut |
|---|---|
| **Terminal für Verknüpfungen** *(nur Terminal-UI)* | [`ui.launch_terminal`](tui-toml.md#ui-in-tuitoml): **Automatisch**, **Systemstandard** oder eines der auf diesem Rechner gefundenen Terminals (dieselbe Erkennung wie bei **Öffnen in**). Automatisch: Windows Terminal unter Windows (sonst WezTerm, Alacritty, die einfache Konsole), `xdg-terminal-exec` unter Linux (Omarchy; sonst das erste gefundene Terminal), Terminal unter macOS, außer iTerm2, Ghostty, WezTerm oder kitty ist installiert. |
| **Per Doppelklick in diesem Terminal neu öffnen** *(nur Terminal-UI)* | Nur Windows ([`ui.relaunch_in_terminal`](tui-toml.md#ui-in-tuitoml)). Ein Doppelklick auf die exe öffnet die Standardkonsole, die Bilder schlecht darstellt: GitPoulpi öffnet sich im gewählten Terminal neu, und das erste Fenster schließt sich. Entfällt, wenn GitPoulpi aus einem Terminal gestartet wurde. |
| **Geöffnetes Fenster beim Klick anzeigen** | [`ui.reuse_window`](tui-toml.md#ui-in-tuitoml) (standardmäßig an). Ein Klick auf eine GitPoulpi-Verknüpfung (`gitpoulpi launch`) zeigt das Fenster eines bereits geöffneten GitPoulpi, statt ein weiteres zu starten. Ein neues Terminal startet nur, wenn keines geöffnet ist, die Einstellung aus ist oder das Fenster nicht in den Vordergrund kommen kann. Das geht unter Windows, in WezTerm und unter Hyprland; auf anderen Linux-Desktops startet der Klick weiterhin ein neues Fenster. Unter macOS ohne Wirkung (das Dock übernimmt das bereits). Halten Sie **Shift** beim Klick gedrückt (Windows) oder nutzen Sie die Starter-Aktion **Neues Fenster** (Linux), um absichtlich ein weiteres Fenster zu öffnen; `gitpoulpi launch --new-window` erledigt das aus einem Skript. |
| **Befehlsalias** | [`ui.command_alias`](config-toml.md#ui-in-configtoml): ein Dropdown mit **Keiner** und `gp`, oder tippen Sie einen beliebigen Namen (Buchstaben, Ziffern, `-`, `_`, `.`; keine Leerzeichen oder Pfadtrennzeichen). Die Schaltfläche **Erstellen** in der Zeile lässt diesen Namen GitPoulpi starten (sie wird zu **Entfernen**, sobald der Alias existiert, und entfernt jeden von GitPoulpi angelegten Alias). Eine Warnung unter der Zeile erscheint, wenn der Name in Ihrem PATH bereits etwas anderes ausführt, und unter Windows, wenn PowerShell einen eingebauten Alias dieses Namens hat (`gp` ist dort `Get-ItemProperty` und hat Vorrang vor jeder Datei). Ein Shell-Alias oder eine Shell-Funktion ist von hier aus nicht zu sehen: oh-my-zsh definiert `gp` selbst, und es hat Vorrang vor unserem. Jede Installation hat ihren eigenen Namen; nur die primäre geht vom gemeinsamen `ui.command_alias` aus, und nie mit einem Namen, den schon eine andere Installation nutzt. |
| **Alias neuer Tab** | [`ui.command_alias_add`](config-toml.md#ui-in-configtoml): ein zweiter Befehl, zum Beispiel `gpa`, der den aktuellen Ordner als neuen Tab im bereits laufenden GitPoulpi öffnet (`gitpoulpi --add`), statt ein weiteres zu starten; läuft keines, startet er GitPoulpi wie gewohnt, und bei mehreren fragt er, welchem beizutreten ist. Ein Dropdown mit **Keiner**, `gpa` und dem Aliasnamen mit angehängtem `a`, oder tippen Sie einen beliebigen Namen (dieselben Regeln wie oben). Die eine Schaltfläche **Erstellen** legt beide Befehle an, **Entfernen** entfernt jeden von GitPoulpi angelegten Befehl; jeder hat seine eigene Statuszeile. Unter Linux und macOS ist es ein zweizeiliges Skript, unter Windows eine `.cmd`. Siehe die [CLI-Referenz](cli-reference.md#einen-ordner-zum-offenen-fenster-hinzufügen). |
| **GitPoulpi zum PATH hinzufügen** | Setzt den Ordner, aus dem GitPoulpi läuft, und den Alias-Ordner für neue Terminals in Ihren PATH. Die Schaltfläche der Zeile heißt **Hinzufügen** oder **Entfernen**, und **Entfernen** nimmt genau das wieder heraus, was hinzugefügt wurde. Ordner, die schon im PATH stehen, bleiben unberührt (die Zeile sagt dann **bereits im PATH**). |
| **Linux: App-Starter** | Schreibt `~/.local/share/applications/gitpoulpi.desktop` (beachtet `XDG_DATA_HOME`) und das Symbol in `~/.local/share/icons/hicolor/256x256/apps`. Unter Omarchy ist der Eintrag derjenige, den `omarchy-tui-install` anlegt (`xdg-terminal-exec --app-id=TUI.tile -e <exe>`); für andere Terminals der passende Befehl (`kitty --class gitpoulpi`, `wezterm start --class gitpoulpi --`, `alacritty --class gitpoulpi -e`, `foot --app-id=gitpoulpi`, ...). Jeder Eintrag führt seinen Befehl über `gitpoulpi launch --` aus, das ein bereits geöffnetes GitPoulpi anzeigt (siehe **Geöffnetes Fenster beim Klick anzeigen**). |
| **Linux: Desktop** | Derselbe Eintrag in Ihrem Desktop-Ordner, falls Sie einen haben. |
| **Windows: Startmenü** | `GitPoulpi.lnk` in `%APPDATA%\Microsoft\Windows\Start Menu\Programs`. Eine an die Taskleiste angeheftete Kopie folgt Symbol- und Farbänderungen selbst; bleibt ihr Symbol einmal alt, lösen Sie sie und heften Sie sie erneut an (Rechtsklick auf den Startmenü-Eintrag, dann **An Taskleiste anheften**). |
| **Windows: Desktop** | `GitPoulpi.lnk` auf Ihrem Desktop. |
| **macOS: Ordner Programme** | `~/Applications/GitPoulpi.app`, ein kleines Bundle, das das Terminal mit GitPoulpi öffnet. |

Jede Zeile zeigt ihren Zustand: **nicht erstellt**, **erstellt**, **veraltet, wird aktualisiert...**
(die Exe wurde verschoben oder ein anderes Terminal ist gewählt; GitPoulpi schreibt sie innerhalb einer Sekunde selbst neu, Sie sehen das also selten) oder
**eine Datei, die nicht von GitPoulpi stammt, ist vorhanden** (eine Datei dieses Namens existiert und
wurde nicht von GitPoulpi angelegt: es rührt sie nie an). **Entfernen** löscht nur Dateien,
die GitPoulpi angelegt hat (sie tragen die Markierung `X-GitPoulpi=1`). Das Symbol ist der Oktopus in Ihrer
Logofarbe (Über GitPoulpi > Farbe); unter Linux hat jede Farbe ihren eigenen Symbolnamen, ein Starter, der Symbole zwischenspeichert, zeigt also die neue Farbe. Ist eine Verknüpfung einmal erstellt, bleibt sie von selbst aktuell: Ändern Sie die Farbe oder zieht das Terminal oder die Exe um, schreibt GitPoulpi die Verknüpfungen neu, die es angelegt hat (nie eine, die es nicht angelegt hat, und es legt nie eine neu an), beim Start und während es läuft. Es gibt keine Schaltfläche Aktualisieren; nur **Erstellen** (für eine Verknüpfung, die es noch nicht gibt) und **Entfernen**.

**Gruppierung in Taskleiste und Dock.** GitPoulpi läuft in einem Terminalfenster, daher zeigt die Taskleiste es normalerweise unter dem Symbol des Terminals, ohne „läuft“-Punkt unter dem angehefteten GitPoulpi-Symbol. Windows: Die Verknüpfungen tragen die AppUserModelID `GitPoulpi.GitPoulpi`, und ein von ihnen gestartetes GitPoulpi gibt seinem Terminalfenster dieselbe ID und sein Symbol (es findet das Fenster über das Terminalprogramm, in dem es läuft, sonst indem es ihm kurz einen eindeutigen Titel gibt, und behält `GitPoulpi` als Fenstertitel; die Schritte stehen im Aktivitätsprotokoll als `window grouping: ...`), sodass das Fenster unter dem angehefteten GitPoulpi-Symbol erscheint. Halten Sie **Shift** beim Klick auf das angeheftete Symbol, um ein neues Fenster zu öffnen, statt das geöffnete anzuzeigen. Ein Terminalfenster mit mehreren Tabs wird als Ganzes behandelt: Alle seine Tabs werden unter dem GitPoulpi-Symbol gruppiert, solange GitPoulpi darin läuft. Früher angelegte Verknüpfungen und Taskleisten-Anheftungen werden von derselben Synchronisierung neu geschrieben; zeigt eine Anheftung noch das Terminal-Symbol, lösen Sie sie und heften Sie sie erneut an. Der Name der Symboldatei trägt einen Hash des Bildes (`gitpoulpi-<hash>.ico` im GitPoulpi-Ordner der lokalen App-Daten), sodass eine neue Logofarbe auch die angeheftete Schaltfläche erreicht; ältere Dateien werden gelöscht, sobald keine Verknüpfung sie mehr verwendet. Linux: kitty, foot, Alacritty, WezTerm und Ghostty werden mit der Fensterklasse `gitpoulpi` gestartet, und der `.desktop`-Eintrag nennt sie (`StartupWMClass`), sodass ein Dock das Fenster unter dem Symbol des Starters gruppiert; andere Terminals behalten ihr eigenes Symbol. macOS: Nichts zu tun, das Dock gruppiert nach App.

![Einstellungen > Starter: das Terminal für Verknüpfungen, Starter-Build, Befehls- und Tab-Alias, Alias-Status und die PATH-Prüfung](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-launcher.png)

#### Befehlsalias und PATH je nach System

| System | Alias | PATH |
|---|---|---|
| Linux, macOS | Ein symbolischer Link `~/.local/bin/<Name>` auf `gitpoulpi`. Ein Link kann keine Markierung tragen, daher gilt er als unser, wenn sein Ziel eine Datei namens `gitpoulpi` ist (oder `gitpoulpi-tui`, das alte Ziel, das automatisch auf `gitpoulpi` umgeschrieben wird); eine normale Datei oder ein Link auf etwas anderes ist **nicht unser** und wird nie ersetzt oder entfernt. | Ein Block zwischen `# >>> GitPoulpi PATH (X-GitPoulpi=1) >>>` und `# <<< GitPoulpi PATH <<<` in `~/.bashrc` und `~/.zshrc` (je nachdem, welche existieren; ohne beide `~/.zshrc` unter macOS, sonst `~/.bashrc`) und `~/.config/fish/conf.d/gitpoulpi-path.fish`, wenn fish eingerichtet ist. Entfernen löscht den Block (oder die fish-Datei) und sonst nichts. |
| Windows | `%LOCALAPPDATA%\Programs\GitPoulpi\bin\<Name>.cmd`, eine kurze Shim-Datei mit `REM X-GitPoulpi=1` (sie exportiert außerdem `GITPOULPI_CMDCMDLINE`, woran ein Start aus der Adressleiste erkannt wird). | Der Benutzer-PATH in `HKCU\Environment`, über PowerShell geschrieben, danach ein `WM_SETTINGCHANGE`-Broadcast, damit neue Programme ihn sehen. Der Wert `GitPoulpiPathAdded` hält fest, was hinzugefügt wurde, und Entfernen nimmt nur das heraus. |

Neue Terminals sehen die PATH-Änderung, bereits geöffnete nicht. Keine der beiden Aktionen wird im Rückgängig-Verlauf erfasst: Es gibt dafür kein Rückgängig, der Weg zurück ist **Entfernen**.

Die Palette hat dieselben Aktionen (**Starter: Verknüpfung erstellen**, **Starter:
Desktop-Verknüpfung erstellen**, **Starter: Verknüpfungen entfernen**, **Starter: Befehlsalias erstellen**,
**Starter: Befehlsalias entfernen**, **Starter: Zum PATH hinzufügen**, **Starter: Aus dem PATH entfernen**), und
`gitpoulpi desktop shortcut status|install|remove [--where launcher|desktop|startmenu]`
erledigt es aus einem Skript.

#### Eingabe in der Adressleiste des Datei-Explorers (Windows)

Geben Sie den Alias (`gp`) oder `gitpoulpi` in die Adressleiste eines Datei-Explorer-Fensters ein und drücken Sie Enter: GitPoulpi öffnet sich im unter **Terminal für Verknüpfungen** gewählten Terminal im Ordner, den das Fenster zeigt, ohne den **Letzten Tab** zu öffnen. Ist **Geöffnetes Fenster beim Klick anzeigen** an und GitPoulpi schon offen, wird der Ordner stattdessen ein neuer Tab dieses Fensters.

- **`gp` (der Befehlsalias).** Sobald der Alias existiert, registriert sein Erstellen auch `gp.exe` unter `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths` mit Ziel `gitpoulpi-launch.exe`, und Entfernen löscht diesen Schlüssel (nur wenn er von uns ist). Liegt der Ordner mit dem Alias im PATH (**GitPoulpi zum PATH hinzufügen**), führt Windows zuerst die `.cmd`-Shim-Datei aus, und ein Konsolenfenster kann kurz aufblitzen, bevor GitPoulpi erscheint. Eine von einer älteren Version geschriebene Shim-Datei wird automatisch neu geschrieben, wenn die Einstellungen den Alias lesen.
- **`gitpoulpi`.** Funktioniert, wenn das **Menü des Dateimanagers** installiert ist: Installieren registriert auch `gitpoulpi.exe` unter App Paths. Ohne das wird `gitpoulpi` nur gefunden, wenn der Ordner von GitPoulpi im PATH liegt, und dann kann die Konsole wie oben aufblitzen.

Der Explorer behält den PATH, den er beim Anmelden bei Windows hatte: Ein später zum PATH hinzugefügter Ordner wird dort erst nach Ab- und erneutem Anmelden gefunden. Bis dahin werden nur die App-Paths-Einträge gefunden, und ein Name, den Windows nicht findet, wird als Webadresse in Ihrem Browser geöffnet.

Linux und macOS haben nichts Vergleichbares: Die Adressleisten ihrer Dateimanager führen keine Programme aus. Nutzen Sie den Eintrag im **Menü des Dateimanagers** oder den Befehlsalias in einem Terminal.

#### Menü des Dateimanagers (In GitPoulpi öffnen)

Unter den Verknüpfungen fügen die Zeilen **Menü des Dateimanagers** den Eintrag **In GitPoulpi öffnen** zum Rechtsklickmenü von Ordnern hinzu. Pro Dateimanager gibt es eine Statuszeile (unter Linux je eine für jeden hier gefundenen Dateimanager und für jeden, der den Eintrag noch enthält; eine Zeile **Gefunden** listet, was gefunden wurde), dann die Schaltflächen **Installieren** und **Entfernen**. **Installieren** schreibt den Eintrag für jeden gefundenen Dateimanager; **Entfernen** fragt zuerst und nimmt dann genau heraus, was Installieren geschrieben hat, egal ob dieser Dateimanager noch installiert ist.

Der Eintrag führt `gitpoulpi launch --folder <Ordner>` aus (unter Windows das konsolenlose `gitpoulpi-launch.exe --folder`), und dieser Befehl entscheidet beim Klick: Ist **Geöffnetes Fenster beim Klick anzeigen** an und ein GitPoulpi-Fenster offen, wird ein Ordner innerhalb eines Repositorys ein neuer Tab des zuletzt benutzten Fensters, das nach vorn kommt; sonst startet das unter **Terminal für Verknüpfungen** gewählte Terminal GitPoulpi in diesem Ordner. Ein Terminalwechsel macht einen Eintrag daher nie veraltet; ein verschobenes exe oder eine neue Logofarbe schon, und GitPoulpi schreibt seine eigenen Einträge automatisch neu (legt aber nie einen an), wie bei den Verknüpfungen. Der Eintrag braucht den Start-Helfer neben GitPoulpi (`gitpoulpi`, unter Windows `gitpoulpi-launch.exe`); fehlt er, sagt die Zeile das, und die Schaltflächen bleiben aus.

| System | Was Installieren schreibt |
|---|---|
| Windows | Schlüssel pro Benutzer, ohne Administratorrechte: `HKCU\Software\Classes\Directory\shell\GitPoulpi`, `Directory\Background\shell\GitPoulpi` und `Drive\shell\GitPoulpi`, jeweils mit einem Unterschlüssel `command`, sodass der Eintrag auf einem Ordner, auf dem Hintergrund eines geöffneten Ordners und auf einem Laufwerk erscheint. Jeder Schlüssel trägt einen Wert `X-GitPoulpi`; ein Schlüssel ohne ihn ist **nicht unser** und wird nie angefasst. Außerdem wird `gitpoulpi.exe` unter `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths` registriert, mit Ziel `gitpoulpi-launch.exe`. Unter Windows 11 steht der Eintrag nur im klassischen Menü: **Weitere Optionen anzeigen**, `Shift+F10` oder `Shift+Rechtsklick` (das neue Menü der obersten Ebene listet nur gepackte Apps). Entfernen löscht unsere Schlüssel, danach die von Installieren angelegten übergeordneten Schlüssel, nur wenn sie leer geblieben sind. |
| Linux | Nur für die im PATH gefundenen Dateimanager. GNOME Dateien und Caja: ein nach dem Eintrag benanntes Skript in `~/.local/share/nautilus/scripts` oder `~/.config/caja/scripts` (im Untermenü **Skripte**). Dolphin: `~/.local/share/kio/servicemenus/gitpoulpi-open.desktop`, ausführbar (KDE Frameworks 6 ignoriert ein Benutzer-Service-Menü, das es nicht ist; KDE Frameworks 5 vor 5.85 wird nicht unterstützt). Nemo: zwei Aktionen in `~/.local/share/nemo/actions` (ein ausgewählter Ordner, der Hintergrund). Thunar: eine Aktion, in `~/.config/Thunar/uca.xml` eingefügt; Ihre eigenen Aktionen bleiben, und Entfernen gibt die Datei Byte für Byte zurück (oder löscht sie, wenn Installieren sie angelegt hat). PCManFM und PCManFM-Qt: `~/.local/share/file-manager/actions/gitpoulpi-open.desktop`. Das Symbol kommt nach `~/.local/share/icons/hicolor/256x256/apps/gitpoulpi-folder.png` und verschwindet mit dem letzten Eintrag. `XDG_DATA_HOME` und `XDG_CONFIG_HOME` werden beachtet. Der Eintrag erscheint auf einem ausgewählten Ordner und, wo der Dateimanager es bietet, auf dem Ordnerhintergrund. |
| macOS | Eine Schnellaktion, `~/Library/Services/Open in GitPoulpi.workflow`: Rechtsklick auf einen Ordner im Finder, dann **Schnellaktionen**. Nur ausgewählte Ordner (für den Ordnerhintergrund hat der Finder kein Menü). Beim ersten Klick fragt macOS, ob der Workflow-Dienst Ihr Terminal steuern darf (eine Automatisierungsabfrage, zum Beispiel „WorkflowServiceRunner.xpc möchte den Zugriff zur Steuerung von ... erlauben“): Erlauben Sie es. Fehlt der Eintrag, schalten Sie ihn unter Systemeinstellungen > Tastatur > Tastaturkurzbefehle > Dienste ein. |

Jede Datei und jeder Schlüssel, die GitPoulpi schreibt, trägt die Markierung `X-GitPoulpi=1` (in einem Skript eine Zeile `# X-GitPoulpi=1`), und Entfernen löscht nur markierte. Diese Aktionen ändern Ihr System, kein Repository: Rückgängig deckt sie nicht ab, der Weg zurück ist **Entfernen**. Die Adressleisten der Dateimanager führen unter Linux und macOS keine Programme aus, dort gibt es also nichts einzutippen; ein Terminal hat den Befehlsalias.

Die Palette hat **Starter: Menü „In GitPoulpi öffnen“ installieren** und **Starter: Menü „In GitPoulpi öffnen“ entfernen**, und `gitpoulpi desktop folder-menu status|install|remove` erledigt es aus einem Skript.

### Synchronisierung

Wie GitPoulpi ein Repository mit seinen Remotes abgleicht und was es währenddessen
mit Ihren lokalen Änderungen tut.

![Die Seite Synchronisierung: das Intervall für Auto-Fetch als Zahl und Einheit (Minuten) in einer Zeile, darunter die weiteren Optionen](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-quantity.png)

| Option | Was sie tut |
|---|---|
| **Intervall für Auto-Fetch** | Fetcht in diesem Abstand jedes Remote im Hintergrund, eine Zahl und eine Einheit (Minuten oder Stunden) in einer Zeile. Standard 5 Minuten, Höchstwert 60 Minuten (1 Stunde), `0` schaltet es ab. [`general.auto_fetch_interval_minutes`](config-toml.md#general) bleibt in Minuten; [`general.auto_fetch_interval_unit`](config-toml.md#general) hält nur fest, wie es angezeigt wird. Braucht einen Neustart. |
| **Fetch beim Öffnen eines Tabs** | Führt Fetch All im Hintergrund aus, wenn ein Repository-Tab geöffnet wird. Standardmäßig an. Ein Repository, das in den letzten 60 Sekunden gefetcht wurde, wird nicht erneut gefetcht. |
| **Auto-Prune** | Fetches entfernen auch Remote-Tracking-Branches, die auf dem Remote nicht mehr existieren. Standardmäßig an, sodass ein auf dem Server gelöschter Branch (zum Beispiel auf GitLab) nach dem nächsten Fetch aus dem Abschnitt REMOTE verschwindet. Nicht rückgängig zu machen: Ein bereinigter Branch kommt beim nächsten Fetch zurück, wenn er auf dem Remote wieder auftaucht. |
| **Auto-Prune Tags** | Fetches löschen auch lokale Tags, die auf dem Remote gelöscht wurden. Betroffen sind nur Tags, die auf dem Remote lagen: Ein Tag, den Sie nie gepusht haben, bleibt erhalten. Standardmäßig aus, wie bei Git. Benötigt Git 2.41 oder neuer. CLI: `gitpoulpi fetch --prune-tags`; Konfigurationsschlüssel [`general.auto_prune_tags`](config-toml.md#general). Siehe [Branches, Tags und die Refs-Seitenleiste](log-and-history.md#branches-tags-und-die-refs-seitenleiste). |
| **Submodule aktuell halten** | Aktualisiert nach einem Checkout oder Pull die Submodule auf die Commits, die das Repository festhält. Siehe [Submodule](submodules.md). |
| **„.orig“-Dateien nach dem Merge löschen** | Löscht nach einem abgeschlossenen Merge die Sicherungsdateien `*.orig`. Standardmäßig aus. |
| **Auto-Stash lokaler Änderungen, die einen Vorgang blockieren** | Was zu tun ist, wenn lokale Änderungen einen Vorgang blockieren, etwa einen Checkout, Pull, Merge oder Rebase: **fragen** (ein Dialog bietet an, die Änderungen zu stashen, den Vorgang auszuführen und den Stash zurückzuspielen), **immer** (ohne Nachfrage) oder **nie** (ablehnen). |
| **Unversionierte Dateien in den Auto-Stash aufnehmen** | Der automatische Stash nimmt auch unversionierte Dateien mit. |

Ebenfalls auf dieser Seite, unter **Updates**:

| Option | Was sie tut |
|---|---|
| **Nach Updates suchen** | Ein Dropdown ([`updates.mode`](config-toml.md#updates-die-suche-nach-einem-neueren-release)): **Hinweisen** (Standard) prüft einmal täglich im Hintergrund und zeigt `vX.Y.Z verfügbar` in der Titelleiste; **Automatisch** lädt das Update zusätzlich im Hintergrund herunter, wenn GitPoulpi aus einem Release-Archiv installiert wurde (wann neu gestartet wird, entscheiden Sie weiterhin); **Aus** stellt nie eine Anfrage. Wirkt sofort. Siehe [Updates](updates.md). |
| **Update-Kanal** | Ein Dropdown ([`updates.channel`](config-toml.md#updates-die-suche-nach-einem-neueren-release)): **Stabil** (Standard) oder **Vorabversion** (auch Release Candidates). Wirkt sofort. |
| **Installiert über** | Schreibgeschützt. Wie GitPoulpi auf diesen Computer gekommen ist (ein Release-Archiv, das Installationsprogramm für diesen Benutzer oder alle Benutzer, Chocolatey, Scoop, Homebrew, apt, ein MSI-Paket, ein Docker-Image, cargo oder ein Entwicklungs-Build). Das bestimmt, wie Updates angewendet werden, siehe [Updates](updates.md). |

Eine Zeile, die Ihr Administrator in der computerweiten Update-Richtlinie gesetzt hat, zeigt **Vom Administrator festgelegt** und lässt sich hier nicht ändern.

Ebenfalls auf dieser Seite, unter **Sichere Verbindungen**:

| Option | Was sie tut |
|---|---|
| **Post-Quanten-Schlüsselaustausch** | Bietet auf den eigenen sicheren Verbindungen von GitPoulpi den hybriden Post-Quanten-Schlüsselaustausch X25519MLKEM768 an: Hosting und Issue-Tracker, KI-Anbieter, Avatare, Schriften und Update-Downloads. Standardmäßig an. Schalten Sie ihn aus, wenn ein Proxy oder ein alter Server die Verbindung ablehnt. Der Datenverkehr von git selbst (auch SSH) ist nicht betroffen. Eine Änderung gilt ab der nächsten Verbindung. ([`general.post_quantum_tls`](config-toml.md#general)) |


Ebenfalls auf dieser Seite, unter **Verlauf umschreiben**, die Zeitlimits externer Skripte (siehe [Verlauf umschreiben](history-rewrite.md)):

| Option | Was sie tut |
|---|---|
| **Zeitlimit für Skriptantworten** | Wie lange ein externes Skript Zeit hat, einen Commit zu beantworten, eine Zahl und eine Einheit (Millisekunden oder Sekunden) in einer Zeile. Standard 5 Sekunden, 1 Millisekunde bis 10 Minuten ([`rewrite.script_timeout_ms`](config-toml.md#rewrite-verlauf-umschreiben), [`rewrite.script_timeout_unit`](config-toml.md#rewrite-verlauf-umschreiben)). Bei einer Zeitüberschreitung wird der ganze Prozess beendet, und das Umschreiben schlägt fehl, ohne dass etwas verschoben wird. |
| **Zeitlimit je Skriptdurchlauf** | Wie lange ein ganzer Durchlauf eines externen Skripts insgesamt dauern darf, eine Zahl und eine Einheit (Sekunden, Minuten oder Stunden). Standard 1 Stunde, bis zu 24 Stunden ([`rewrite.script_total_timeout_s`](config-toml.md#rewrite-verlauf-umschreiben), [`rewrite.script_total_timeout_unit`](config-toml.md#rewrite-verlauf-umschreiben)). |

### Profile

![Die Seite Profile](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-profiles.png)

Commit-Identitätsprofile: der Name und die E-Mail für Commits, die aus GitPoulpi
heraus entstehen. Der Tab **Allgemein** enthält die Dropdownliste **Aktives Profil**; der
Tab **Profile** ist eine [Liste](#listen) (hinzufügen, duplizieren, entfernen,
umsortieren) mit den Feldern des ausgewählten Profils. Jedes Profil hat eine **Profil-ID**, einen **Profilnamen**, einen
**Autorennamen** und eine **Autoren-E-Mail**. Ein Profil ohne E-Mail zeigt `⚠` in der
Liste. Ohne aktives Profil oder bei einem Profil mit leerem Namen oder leerer E-Mail
gelten die eigenen `user.name` und `user.email` des Repositorys.

Bei zwei oder mehr Profilen zeigt die Symbolleiste an ihrem rechten Ende ein
Profil-Kombinationsfeld. Es legt das Profil nur für das aktive Repository fest. Nach
Ihrer Wahl bietet ein Dialog an, die Identität auch in die Konfiguration dieses
Repositorys zu schreiben. Der Palettenbefehl ist **Repository: Profil wechseln...**.

Diese Profile sind weder die Hosting-Profile der Seite Integrationen noch die
KI-Profile der Seite KI.

### SSH & Zugangsdaten

![Die Seite SSH & Zugangsdaten](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-ssh.png)

SSH nutzt das `ssh` Ihres Systems, sodass Ihr ssh-agent und Ihre ssh-Konfiguration
weiter funktionieren. GitPoulpi liest nie Schlüsselmaterial.

| Option | Was sie tut |
|---|---|
| **Pfad des privaten Schlüssels** | Wenn gesetzt, führen Fetch, Pull, Push und Klonen git mit `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes` aus, sodass ssh nur diesen Schlüssel anbietet. Leer: Der Agent und Ihre ssh-Konfiguration gelten unverändert. |
| **Pfad des öffentlichen Schlüssels** | Wird nur genutzt, wenn der Pfad des privaten Schlüssels leer ist: ssh wählt den passenden Schlüssel, den der ssh-agent hält (oder einen Hardware-Schlüssel). |
| **Schlüsseltyp** | Der Typ, den **Schlüsselpaar erzeugen** anlegt: `ed25519`, `rsa` (4096 Bit) oder `ecdsa` (NIST P-256). |
| **HTTPS-Zugangsdaten** | Wie Fetch, Pull, Push und Klonen sich per HTTPS authentifizieren: **credential_helper** (der eigene Helper von git, Standard), **prompt** (Helper ignorieren; git fragt in einem Terminal) oder **none** (keine Zugangsdaten, nur öffentliche Remotes). |
| **Alle Benutzernamen und Passwörter vergessen** | Entfernt jedes Token, das GitPoulpi in Ihrem Credential-Helper gespeichert hat. Es fragt vorher nach. |
| **Schlüsselpaar erzeugen** | Legt ein Schlüsselpaar des **Schlüsseltyps** in `~/.ssh/gitpoulpi_<typ>` an, ohne Passphrase, und trägt seine beiden Pfade ein. Es überschreibt nie eine Datei. |

Die Schlüsselpfade gelten für die nächste Übertragung. Ein Präfix `~/` bedeutet Ihren
Home-Ordner.

Eine anderswo getroffene Einstellung gewinnt immer gegen diese Pfade. Die
Reihenfolge, höchste zuerst:

0. Ein Schlüssel, der für ein Repository auf dessen eigener Seite
   [SSH & Zugangsdaten](#repository-spezifisch-ssh--zugangsdaten) gewählt wurde (die Gruppe Repository-spezifisch).
1. `GIT_SSH_COMMAND` oder `GIT_SSH` in der Umgebung, in der GitPoulpi läuft.
2. `core.sshCommand` in der Git-Konfiguration des Repositorys oder Ihrer globalen
   Git-Konfiguration. Der frühere Eintrag *SSH-Schlüssel...* des Tab-Menüs schrieb das für
   ein Repository.
3. Die beiden Schlüsselpfade dieser Seite.
4. Die eigenen Standardwerte von ssh und der Agent.

Ein Schlüssel kann auch zu einem Hosting-Konto gehören; siehe
[Hosting und Issue-Tracker](hosting-integration.md#ssh-schlüssel-pro-profil).

### Integrationen

![Die Seite Integrationen: links die Anbieter und die Schaltfläche Verbinden für GitHub](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-integrations.png)

Verbindet Ihre Konten. Die Gruppe **Hosting** hat GitHub, GitHub Enterprise, GitLab,
selbst gehostetes GitLab, Azure DevOps, Azure DevOps Server, Bitbucket, Bitbucket Data Center, Gitea, Forgejo und Gerrit. Die Gruppe **Issue-Tracker** hat Jira Cloud, Jira Data Center, Trello, Linear, YouTrack, Redmine und Local Markdown. Jeder Anbieter hat **Verbinden**, ein Token-Feld, die Berechtigungen, die das
Token braucht, und einen Link zur Token-Seite des Hosts. Diese Seite hat eine eigene
Anleitung: [Hosting und Issue-Tracker](hosting-integration.md).

Zwei Optionen stehen über den Anbietern. Drücken Sie `Up` auf dem ersten Anbieter,
um sie zu erreichen.

| Option | Was sie tut |
|---|---|
| **Aktualisierung von Pull Requests und Issues** | Wie oft sich die Listen der Seitenleiste und der Chip der Symbolleiste aktualisieren, eine Zahl und eine Einheit (Minuten oder Stunden). Standard 5 Minuten, bis zu 2 Stunden, `0` schaltet den Timer ab ([`general.hosting_refresh_minutes`](config-toml.md#general), [`general.hosting_refresh_unit`](config-toml.md#general)). |
| **Senden als** | Der Name, unter dem Nachrichten an einen Host gesendet werden, wenn das Token des Repositorys das eines Bots ist (ein GitHub-App-Token), zum Beispiel `my-app[bot]`; auch genutzt, um Ihre eigenen Kommentare zu erkennen. Leer: wird beim Host erfragt, sonst aus der ersten gesendeten Nachricht gelernt. Ein Repository kann es unter Einstellungen > Repository-spezifische Einstellungen > SSH & Zugangsdaten > Hosting überschreiben ([`general.hosting_post_as`](config-toml.md#general)). |
| **Begriff für Review-Anfragen** | Das Wort für gehostete Reviews: **Auto (je nach Host)**, **Pull Request** oder **Merge Request**. |
| **Pull-Request-Chip ausblenden, wenn erledigt (geschlossen oder gemergt)** | Standardmäßig an ([`ui.hide_finished_pr_chip`](tui-toml.md#ui-in-tuitoml); bei GitLab steht dort „Merge Request“). Der Chip in der Symbolleiste zeigt die jüngste Anfrage des ausgecheckten Branches; ist sie geschlossen oder gemergt, wird er ausgeblendet, und stattdessen erscheint der blasse Chip **+ PR** (eine neue Anfrage starten), als hätte der Branch keine. Aus: Der Chip zeigt immer die jüngste Anfrage, egal in welchem Zustand. Wirkt sofort. |

### KI

![Die Seite KI: KI aktivieren, globale Anweisungen und die Blöcke pro Aktion](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-ai.png)

Im Tab **Allgemein**: der Schalter, der die KI einschaltet, das Standardprofil, die
Anweisungen, die jede Aktion erhält, und ein Profil und Anweisungen für jede Aktion.
Der Tab **Profile (Verbindungen)** ist eine [Liste](#listen) der KI-Profile mit einer
eingebetteten Tabelle für die Umgebungsvariablen eines Profils. Der Block *Code-Review* des Tabs Allgemein
enthält außerdem die Standardwerte des [Review-Kontexts](ai.md#review-kontext): **Agent im Repository ausführen**
(*Profileinstellung*, *Ja*, *Nein*), **CLAUDE.md einbeziehen**, **AGENTS.md einbeziehen** und **Zusätzliche Datei** (ein Pfad oder ein
Link; leer fügt keine hinzu, mit einer Schaltfläche **Durchsuchen...** darunter, die eine Dateiauswahl öffnet; `Enter` auf der Schaltfläche ist ihre Tastaturform). Diese Seite hat eine eigene Anleitung: [KI-Unterstützung](ai.md).

Der Block **Antworten auf einem Host** enthält, was Kommentare, Antworten und Issue-Beschreibungen entwirft: sein Profil und seine Anweisungen, den **Basis-Prompt** (leer verwendet den eingebauten) und eine Gruppe **Repository-Zugriff**: **Die KI standardmäßig das Repository lesen lassen** (aus: Die Auswahl in jedem Textfeld beginnt nicht angekreuzt), **Agentensitzung zwischen Antworten behalten** und **Repository-Kontext behalten für (Minuten)**. Die Byte-Limits **Größte Unterhaltung für eine Antwort (Bytes)**, **Größte Repository-Datei für eine Antwort (Bytes)**, **Größte Repository-Übersicht für eine Antwort (Bytes)**, **Meiste Suchtreffer je Begriff für eine Antwort** und **Meiste Suchbegriffe für eine Antwort** stehen bei den anderen Eingabe-Limits. Siehe [Schreibhilfe auf einem Host](ai.md#schreibhilfe-auf-einem-host).

Unter den Blöcken je Aktion die Gruppe **Datenschutz**:

| Option | Was sie tut |
|---|---|
| **Geheimnisse vor dem Senden schwärzen** | An (Standard): In einer Anfrage gefundene Tokens, private Schlüssel und Passwörter werden durch `[REDACTED:<rule>]` ersetzt, bevor sie hinausgeht. Aus: Eine rote Zeile sagt, dass Geheimnisse unverändert gesendet werden. |
| **Sensible Dateien auslassen** | An (Standard): Die Änderungen von `.env`-Dateien, privaten Schlüsseln und Zertifikaten (`[privacy] sensitive_patterns`) gehören nie zu einer Anfrage. Aus: Eine rote Zeile sagt, dass sie gesendet werden, wenn sie zu einer gehören. |
| **Gesendetes anzeigen vor...** | Ein Schalter je Aktion (Commit-Nachricht, Erklären, Stash-Nachricht, Pull-Request-Beschreibung, Commit-Composer, Konfliktlösung, Code-Review, Commit aufteilen): Die Anfrage im Dialog **Prüfen, was gesendet wird** zeigen, bevor sie hinausgeht. Das Kästchen *Nicht mehr anzeigen* des Dialogs schaltet einen aus. Die Aktionen zum Umschreiben des Verlaufs zeigen ihren eigenen Dialog. |
| **Alle wieder anzeigen** | Erscheint, solange ein Schalter aus ist; schaltet jeden wieder ein. |

Siehe [KI > Datenschutz](ai.md#datenschutz).

### Agenten & MCP

Was KI-Agenten in diesem Fenster dürfen, ob der MCP-Server laufen darf und wie
sein HTTP-Endpunkt geschützt ist. Die MCP-Zeilen erscheinen nur in Builds, die
den Server enthalten; siehe [MCP und Agenten](mcp-and-agents.md).

| Option | Was sie tut |
|---|---|
| **MCP-Server** | An (Standard): Ein Agent kann den Server starten (`gitpoulpi mcp serve`). Aus: Er verweigert den Start. Gespeichert als [`mcp.enabled`](config-toml.md#mcp-was-ki-agenten-dürfen). Eine Änderung gilt, sobald ein Agent den Server das nächste Mal startet; ein bereits laufender Server behält seine Einstellungen. |
| **Port des MCP-Servers** | Der Port, auf dem `--http` lauscht, wenn keine Adresse angegeben wird, 1 bis 65535 (Standard 8808). Gespeichert im Port von [`mcp.bind`](config-toml.md#mcp-was-ki-agenten-dürfen); dessen Host-Teil bleibt erhalten (`127.0.0.1`, wenn leer). Gilt, sobald ein Agent den Server das nächste Mal startet. Eine Installation mit eigenem MCP-Bind bearbeitet diesen. |
| **Freien Port vorschlagen** | Sucht einen freien Port auf derselben Host-Adresse und speichert ihn als MCP-Bind dieser Installation ([`mcp.bind`](config-toml.md#mcp-was-ki-agenten-dürfen) für die primäre Installation ohne Überschreibung). Es gibt einen MCP-HTTP-Server pro Port: Eine zweite Installation auf einem bereits belegten Port verweigert den Start; wählen Sie damit einen anderen. Auch in der Palette als *MCP: Freien Port vorschlagen*. |
| **KI-Agenten die Ansicht steuern lassen** | Lässt Agenten Ihnen in diesem Fenster einen Commit, eine Datei oder einen Hinweis zeigen (`ui show`). Aus: Kein Agent erreicht das Fenster. |
| **KI-Agenten Änderungen zur Bestätigung vorschlagen lassen** | Lässt Agenten vorausgefüllte Dialoge für Reword, Commit, Branch oder Tag öffnen, die Sie bestätigen. Standardmäßig aus. Siehe [MCP und Agenten](mcp-and-agents.md#berechtigungen). |
| **Fenster für Agenten öffnen**, **Startbefehl (custom)** *(nur Terminal-UI)* | Ob ein Agent ein GitPoulpi-Fenster öffnen darf, wenn keines offen ist, und mit welchem Terminal oder Multiplexer. Standardmäßig aus. |
| **HTTP-Authentifizierung** | An (Standard): Der MCP-HTTP-Endpunkt beantwortet nur eine Anfrage mit dem Zugriffstoken. Aus zeigt eine rote Warnung: Jedes Programm, das den Endpunkt erreicht, kann jedes Tool ausführen, das die MCP-Einstellungen erlauben, und `--allow-remote` wird abgelehnt. Gespeichert als [`mcp.http_auth`](config-toml.md#mcp-was-ki-agenten-dürfen). |
| **Zugriffstoken** | Das Token, maskiert. Der maskierte Wert ist eine Schaltfläche: `Enter` (oder ein Klick) zeigt ihn vollständig in der Zeile darunter und verbirgt ihn wieder. **Kopieren** legt es in die Zwischenablage, ohne es in der Statuszeile auszugeben, **Erneuern** ersetzt es nach einer Bestätigung (Clients mit dem alten Token werden sofort abgewiesen, kein Neustart des Servers nötig), **Erzeugen** legt das erste an. `Links` / `Rechts` wechseln zwischen den Schaltflächen, und `Enter` drückt eine. Dasselbe Token liefert `gitpoulpi mcp token`. |
| **TLS** | **Aus** (Standard), **Selbstsigniert** (der Server erzeugt einmal ein Zertifikat und zeigt seinen Fingerabdruck) oder **Dateien** (Ihr Zertifikat und Schlüssel). Der Server beendet TLS selbst. Gespeichert als [`mcp.tls`](config-toml.md#mcp-was-ki-agenten-dürfen); gilt beim nächsten Start des Servers. |
| **Zertifikatspfad**, **Schlüsselpfad** | Die PEM-Dateien, die mit **Dateien** verwendet werden ([`mcp.tls_cert`](config-toml.md#mcp-was-ki-agenten-dürfen), [`mcp.tls_key`](config-toml.md#mcp-was-ki-agenten-dürfen)). |
| **Zertifikat-Fingerabdruck** | Schreibgeschützt: der SHA-256-Fingerabdruck des Zertifikats, das der Endpunkt ausliefert, zur Prüfung durch Clients. |
| **Hinter Tunnel oder Reverse-Proxy** | Ihre Erklärung, dass ein Tunnel oder Proxy vor dem Endpunkt den Datenverkehr verschlüsselt, was `--allow-remote` ohne TLS ermöglicht. Der Server kann es nicht prüfen und zeigt daher bei eingeschaltetem Zustand eine rote Warnung. Gespeichert als [`mcp.behind_proxy`](config-toml.md#mcp-was-ki-agenten-dürfen). Siehe [MCP und Agenten](mcp-and-agents.md#den-endpunkt-von-einem-anderen-rechner-erreichen). |

### Darstellung

![Die Seite Darstellung, nach unten gescrollt: Avatarquellen und Ersatz, Eingabefarbe, Farbtiefe, Textcursor und der Anfang der Graph-Farben (die Datumsformate folgen weiter unten)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-ui.png)

![Die Dropdownliste Design geöffnet auf Darstellung mit hervorgehobenem Hell: Der ganze Einstellungsbildschirm ist bereits in diesem Design gemalt](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-appearance-theme.png)

| Option | Was sie tut |
|---|---|
| **Design** | **System (folgt dem Terminal)**, ein eingebautes Design oder eine Ihrer eigenen Design-Dateien. Das hervorgehobene Design wird live in der Vorschau gezeigt: `Enter` behält es, `Esc` stellt das vorherige wieder her. Der Streifen **Farben** unter der Zeile zeigt die geltenden Farben. Siehe [Designs](themes.md). |
| **Autoren-Avatare** | **aus** (Standard, kein Netz), **graph** (im Commit-Punkt), **author** (in der Spalte Autor) oder **Graph und Autor** (an beiden Stellen). Im Desktop-Fenster ist der Standard **graph** ([`ui.avatars`](desktop-toml.md#ui-in-desktoptoml) in `desktop.toml`). Wenn an, wird ein Hash jeder Autoren-E-Mail an Gravatar und an Ihren Hosting-Anbieter gesendet. |
| **Avatar-Quellen**, **Avatar-Ersatz** | Wo Bilder gesucht werden und in welcher Reihenfolge. Für Autoren ohne Bild: **identicon** (ein erzeugtes Muster) oder **Initialen**. |
| **Avatar im Autoren-Tooltip anzeigen** | Standardmäßig aus: Fährt man im Log über einen Autor, erscheinen Name und E-Mail. Eingeschaltet: auch das Bild des Autors (auf einem Terminal ohne Bilder der Avatar-Ersatz). Erfordert eingeschaltete **Autoren-Avatare**. |
| **Eingabefarbe**, **Benutzerdefinierte Eingabefarbe** | Der Hintergrund von Textfeldern: **Design folgen** (Standard), eine feste dunkle Farbe oder Ihr eigenes `#rrggbb`. |
| **Textcursor** *(nur Terminal-UI)* | [`ui.text_cursor`](tui-toml.md#ui-in-tuitoml): **terminal** (Standard) setzt den eigenen Cursor des Terminals an die Einfügemarke des fokussierten Textfelds, als Balken (die Cursor-Einstellungen Ihres Terminals gelten, und das Kandidatenfenster einer Eingabemethode öffnet sich an der Einfügemarke); **drawn** zeichnet die eigene Einfügemarke von GitPoulpi und hält den Terminalcursor verborgen. Wirkt sofort. Palette: `Einstellungen: Textcursor...`. |
| **Farbtiefe** *(nur Terminal-UI)* | **auto** (Standard), **truecolor**, **256** oder **16**. Siehe [Designs](themes.md). |
| **Farbschema des Graphen** | **Design folgen** (Standard: die eigenen Spurfarben des Designs) oder eine beliebige Spurpalette, auch Ihre eigenen Design-Dateien (nach den Voreinstellungen). Jede Palette zeigt einige ihrer Farben; ein konfigurierter Name, den es nicht mehr gibt, wird als *nicht gefunden* markiert, und der Graph verwendet die Spuren des Designs. Es gilt beim Schließen der Einstellungen. Der Palettenbefehl **App: Farbschema des Graphen wechseln...** (`Ctrl+N Shift+T`) zeigt jede Palette live in der Vorschau. |
| **Hintergrund der Graph-Spuren** | **Aus** (transparent) oder **Zeilentönung**: ein schwaches Band in der Spurfarbe hinter der Graph-Spalte, mit einem dünnen Balken an ihrem Rand. |
| **Stärke der Zeilentönung** | Wie blass das Band der Zeilentönung ist: **Stark**, **Mittel** (Standard) oder **Dezent**. Der Randbalken behält seine volle Farbe. |
| **Position der Symbolleiste** | [`ui.toolbar_position`](tui-toml.md#ui-in-tuitoml): Wo die Symbolleiste sitzt: Oben, Unten (Standard), Links oder Rechts. Links und Rechts machen daraus eine Spalte neben den Bereichen; ein Fenster unter 80 Spalten zeichnet sie unten. Wirkt sofort. |
| **Position und Größe von Dialogen merken** | [`ui.dialog_geometry`](tui-toml.md#ui-in-tuitoml): **Für diese Sitzung** (Standard), **Auf Festplatte gespeichert** oder **Nie**: ob ein Dialog, den Sie verschoben oder in der Größe geändert haben, seinen Platz behält. Eine Einstellung für jeden Dialog; jeder merkt sich seine eigene Position und Größe. Wirkt sofort. |
| **Ausrichtung der Schaltflächen der Symbolleiste** | [`ui.toolbar_align`](tui-toml.md#ui-in-tuitoml): Wo die Schaltflächen entlang der Leiste sitzen: Anfang (Standard), Mitte oder Ende. Anfang ist links in einer Zeile und oben in einer Spalte; Ende ist rechts und unten. Wirkt sofort. |
| **Pull-Request-Schaltfläche ans Ende heften** | [`ui.toolbar_pr_pinned`](tui-toml.md#ui-in-tuitoml): Ein (Standard): Die Pull-Request-Schaltfläche sitzt am äußersten Ende der Symbolleiste (rechts, in einer Spalte unten), egal wie ausgerichtet wird. Aus: Sie fließt mit den anderen Schaltflächen und wird mit ihnen ausgerichtet. Wirkt sofort. |
| **Position der Statuszeile** | [`ui.statusbar_position`](tui-toml.md#ui-in-tuitoml): Wo die Statuszeile (Branch, Zähler, Meldungen, Tastenhinweise) sitzt: Oben, über den Repository-Tabs, oder Unten (Standard). Der Tab Start behält seine eigene Statuszeile unten. Wirkt sofort. |
| **Position der Tab-Leiste** | [`ui.tabs_position`](tui-toml.md#ui-in-tuitoml): Wo die Repository-Tabs sitzen: Oben (Standard), Unten oder Links, eine Liste mit einem Tab pro Zeile am linken Fensterrand. Ein Fenster unter 80 Spalten zeichnet sie oben. Neben einer Symbolleiste als Spalte bleiben die Tabs ganz außen. Wirkt sofort. |
| **Menüleiste** *(nur Desktop)* | [`ui.menu_bar`](desktop-toml.md#menüleiste-und-zoom) in `desktop.toml`: **Immer sichtbar**, **Beim Drücken von Alt** (Standard: ausgeblendet, bis Sie `Alt` oder `F10` drücken) oder **Nie** (nie angezeigt: die Befehlspalette erreicht weiterhin jeden Befehl). Wirkt sofort. Siehe [GitPoulpi Desktop](desktop.md). |
| **Zoom (%)** *(nur Desktop)* | [`ui.zoom_percent`](desktop-toml.md#menüleiste-und-zoom) in `desktop.toml`: der Zoom des ganzen Fensters, 50 bis 300 (Standard 100). `Ctrl+Plus`, `Ctrl+Minus` und `Ctrl+0` ändern ihn ebenfalls. Wirkt sofort. |
| **Schriften** *(nur Desktop)* | Eine Familie, eine Größe und eine Stärke für jeden Teil des Fensters: Oberfläche, Log, Seitenleiste, Details und Code ([`ui.font_<area>_*`](desktop-toml.md#schriften) in `desktop.toml`). Wirkt sofort. |
| **Gebietsschema für Datum/Uhrzeit** | **System** (Standard): Monats- und Wochentagsnamen in der Sprache der Oberfläche. **english**: immer englische Namen. |
| **Datumsformat**, **Datums-/Zeitformat**, **Ausführliches Datumsformat** | Die Datumsmuster der Datumsspalte von Dateiverlauf und Blame, der Spalte Datum des Logs und der Commit-Details. Jedes zeigt eine Live-Vorschau. Die Platzhalter stehen in der [Konfigurationsreferenz](tui-toml.md#ui-in-tuitoml). |

![Die Dropdownliste Farbschema des Graphen: Design folgen, dann jede Spurpalette mit einigen ihrer Farben](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-log-graph-lanes.png)

Das Design und die Graphfarben (das Design, das Farbschema des Graphen, die Einfärbung und der Hintergrund der Spuren, die Stärke der Zeilentönung) gehören zu jeder Installation: Teilen mehrere Installationen einen Konfigurationsordner, ändert eine Änderung in der einen nie die anderen. Nur die primäre Installation schreibt außerdem die gemeinsamen `ui.*`-Schlüssel, in `tui.toml`; die anderen behalten ihre eigenen in ihrem eigenen Eintrag der `config.toml`.

### Tastatur & Maus

![Die Seite Tastatur & Maus: jede Aktion nach Kontext mit ihren Tasten, ein Suchfeld und Filter](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-keyboard.png)

**Einstellungen > Tastatur & Maus** hat zwei Tabs (Klick oder `Alt+Left` / `Alt+Right`).
**Allgemein** enthält das Tastaturprotokoll und die Mauseinstellungen; **Tastenbelegung**
listet jedes Tastenkürzel nach Kontext, mit einem Suchfeld (`/`) und Filtern. In einer Zeile:

| Taste | Aktion |
|---|---|
| `Enter` oder Doppelklick | Erfasst eine neue Taste. Konflikte und Terminal-Warnungen erscheinen, während Sie drücken. |
| `a` | Fügt eine alternative Taste hinzu. |
| `u` | Hebt die Zuordnung der Aktion auf. |
| `r` | Setzt die Zeile auf ihren Standard zurück. |
| `R` | Setzt jedes Tastenkürzel zurück, nach einer Bestätigung. |
| `c` oder ein Klick auf das `!` der Zeile | Zeigt die Aktion mit allen Aktionen, mit denen ihre Taste kollidiert; `Esc` zeigt wieder alle. Eine Taste, die mit einer anderen Aktion kollidiert, ist rot, eine Warnung nur zur Taste (das Terminal kann sie nicht senden) orange. |

Nutzen Sie sie, um Kollisionen mit tmux, AutoHotkey, herdr oder Ihrem Terminal zu
lösen. Dieselben Einstellungen stehen in der Tabelle `[keybindings]` der
`tui.toml`; siehe die [Konfigurationsreferenz](tui-toml.md#keybindings) und
[Tastenkürzel](keybindings.md).

![Die Seite Tastatur & Maus nach c auf Quit: die Taste q ist bei Quit und bei Stage or Unstage the Selected Row rot, den beiden kollidierenden Aktionen](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-keyboard-conflicts.png)

Drei Optionen stehen auf dem Tab **Allgemein**. Es sind alles Terminal-Einstellungen, daher hat das Desktop-Fenster keine davon und öffnet diese Seite auf ihrem Tab **Tastenbelegung**, der in die Tabelle [`[keybindings]`](desktop-toml.md#keybindings) der `desktop.toml` speichert.

| Option | Was sie tut |
|---|---|
| **Kitty-Tastaturprotokoll** *(nur Terminal-UI)* | **auto** fragt das Terminal nach dem Kitty-Tastaturprotokoll, sodass `Ctrl+,`, `Ctrl+Enter` und `Ctrl+Shift+N` ankommen. **off** fragt nie; nutzen Sie es, wenn ein Terminal sich schlecht verhält. Braucht einen Neustart. |
| **Maus aktiviert** *(nur Terminal-UI)* | Aus überlässt Maus und Textauswahl Ihrem Terminal. Braucht einen Neustart. |
| **Zeilen pro Mausrad-Raste** *(nur Terminal-UI)* | Wie viele Zeilen eine Mausrad-Raste im Log bewegt. Braucht einen Neustart. |

### Sequenzen

**Einstellungen > Sequenzen** bearbeitet Ihre benannten [Sequenzen](sequences.md): Listen von
Palettenbefehlen, die nacheinander laufen, jede eine Palettenzeile und an eine Taste
bindbar. Es ist eine [Listenseite](#listen) mit einer Ansicht: **+ Hinzufügen** bietet eine
leere Sequenz und die Vorlagen (**Sicherung**, **Zusammenstellen und Push**,
**Worktree und Agent**), die Zeilen sind der **Name**, die **ID**, eine
**Beschreibung**, der **Geltungsbereich** (diese Installation, alle Installationen auf diesem
Computer oder nur dieses Repository), eine Schaltfläche **Tastenkürzel**, die das
Erfassungs-Popup von **Tastatur & Maus** öffnet, **Schritte bearbeiten** und **Jetzt ausführen**.
**Schritte bearbeiten** schaltet die Liste auf die Schritte der Sequenz um, jeder mit einer
**Pause** (**Standard**, **Immer**, **Nie**) und seinen Optionen; **+ Hinzufügen**
dort öffnet eine filterbare Liste der Befehle, die ein Schritt sein kann. Jede Änderung
gilt sofort. Siehe [Sequenzen](sequences.md).

### Verlauf & Graph

Wie der Commit-Graph gezeichnet wird und wie viele Commits das Log lädt. Die
Graph-Farben stehen auf der Seite **Darstellung**.

| Option | Was sie tut |
|---|---|
| **Graph-Darstellung** *(nur Terminal-UI)* | **auto** zeichnet ein Bild, wo das Terminal es unterstützt, und sonst Zeichen. **image** erzwingt das Bild, **text** erzwingt Zeichen. Braucht einen Neustart. |
| **Bildprotokoll** *(nur Terminal-UI)* | Wie Bilder zum Terminal gelangen: **auto**, **kitty**, **iterm2**, **sixel** oder **none**. Braucht einen Neustart. |
| **Stashes im Graph anzeigen** | Eine Zeile pro Stash im Log. Aus: Stashes erscheinen nur in der Seitenleiste. |
| **Platzhalter für Branch am überfahrenen Commit zeigen** | Standardmäßig an ([`ui.graph_ghost_ref`](tui-toml.md#ui-in-tuitoml)). In der Ref-Spalte zeigt der überfahrene Commit, der keine eigene Ref hat, eine blasse Pille mit dem Namen des Branches, zu dem er gehört (sonst der Remote-Branch), aus dem Verlauf abgeleitet, wo die Spalte Platz hat. Ein nach einem Merge gelöschter Branch erscheint weiterhin, durchgestrichen, unter dem Namen im Betreff des Merge-Commits (`Merge branch 'x'`, `Merge pull request #N from owner/x`, ...); Squash-Merges, Rebases und Fast-Forwards hinterlassen keine solche Spur. Tags werden nie als Platzhalter gezeigt. Fährt man über die Pille, erscheint ihre Art. Ein Klick bewirkt nichts Besonderes; der Palettenbefehl `Git: Branch am ausgewählten Commit erstellen...` legt einen Branch an. |
| **Spaltenlayout** | [`ui.log_columns_layout`](tui-toml.md#ui-in-tuitoml), sofort auf das Log angewendet. **An Bereich anpassen** (Standard): Jede Spalte passt genau in den Bereich, und nur die Nachricht ist flexibel. **Seitlich scrollen**: Die Spalten behalten ihre Breiten, die Nachricht auch, und die Tabelle scrollt seitlich, wenn sie breiter als der Bereich ist (`Shift+Links` / `Shift+Rechts`, das horizontale Mausrad, eine Leiste am unteren Rand). Derselbe Schalter ist in der Spaltenauswahl des Logs und in der Palette. |
| **Spaltengröße ändern** *(nur Terminal-UI)* | [`ui.column_resize`](tui-toml.md#ui-in-tuitoml), sofort angewendet auf das Log, das Radar und die Commit-Spalte der Diff-, Datei- und Blame-Ansichten. **line** (der Standard): Jede Spaltengrenze ist eine einzellige Lücke mit einer kleinen Markierung in der Kopfzeile, solange der Zeiger auf der Grenze steht, wird eine dünne Akzentlinie über die ganze Tabelle gezeichnet, und ein Ziehen irgendwo daran ändert die Größe. **header**: keine Markierung, das erste Zeichen der Kopfzelle nach der Grenze leuchtet auf und ist die einzige Stelle zum Ziehen. Die Tasten zum Einstellen (`Shift+C` im Log, `C` im Radar, `Tab` in der Commit-Spalte) tun in beiden dasselbe. Auch das Desktop-Fenster ändert diese Spalten per Ziehen, immer mit dem Griff **line**: nur die Wahl des Griffs gibt es allein im Terminal. |
| **Verbinder von Ref zu Commit** | Eine dünne Linie von einem Ref-Etikett zu seinem Commit-Punkt. |
| **WIP-Änderungszähler in der Nachricht zeigen, wenn die Spalte Änderungen ausgeblendet ist** | Zeigt die Änderungszähler (`✎ 3  + 2  − 1`) in der Nachricht der WIP-Zeile. Ist die Spalte Änder. sichtbar, stehen die Zähler dort. |
| **Branch-Ordnerbaum** | Gruppiert Branches und Tags an `/` in Ordnern in der Seitenleiste. `y` im Refs-Bereich schaltet es um. |
| **Ordner zuerst in der Baumansicht** | Standardmäßig an ([`ui.tree_folders_first`](tui-toml.md#ui-in-tuitoml)). Die Baumansicht der Dateibereiche (Änderungen, Details, Vergleich) listet die Unterordner eines Ordners vor seinen Dateien auf. Aus behält die einfache alphabetische Pfadreihenfolge. Die flache Liste ist nicht betroffen. |
| **Abschnitte der Seitenleiste** | Wessen Auswahl die ein- und ausgeblendeten Abschnitte der Seitenleiste sind: **pro Repository** (Standard; jedes Repository behält seine eigene Auswahl, die globale ist der Ausgangspunkt) oder **global** (eine Auswahl für alle Repositorys). Beim Hin- und Herschalten bleiben beide Auswahlen erhalten. Siehe [Maus und Gesten](mouse-and-gestures.md). ([`ui.sidebar_sections_scope`](tui-toml.md#ui-in-tuitoml)) |
| **Klick auf eine Ref zeigt sie im Graph** | Ein einfacher Klick auf eine Ref im Refs-Bereich scrollt das Log dorthin, wohin sie zeigt, und lässt die Zeile kurz aufblinken (die Commit-Auswahl und das rechte Panel bleiben unverändert). Aus: Ein Klick wählt nur die Zeile der Seitenleiste aus. **Im Graph anzeigen** funktioniert in beiden Fällen. |
| **Composer-Vorschläge** | Ob der KI-Commit-Composer mit den Dateien jedes Vorschlags **ausgeklappt** oder **eingeklappt** öffnet. |
| **Anfängliche Commits im Graph** | Wie viele Commits das Log beim Öffnen eines Repositorys lädt. Standard 5000, Minimum 500. Höhere Werte verlangsamen große Repositories. |
| **Commits im Graph verzögert laden** | An: Weitere Commits werden im Hintergrund geladen, wenn Sie zum ältesten geladenen Commit scrollen. Aus: Das Log endet bei den anfänglichen Commits. |
| **Commits pro Ladeschritt** | Wie viele Commits ein Ladevorgang im Hintergrund holt. |
| **Maximale Commits im Graph** | Das verzögerte Laden endet bei dieser Zahl. `0` heißt keine Grenze. Jeder Commit braucht etwa 300 Byte Speicher. |
| **Gesamtzahl der Commits zählen mit** | Wie die Statuszeile die Gesamtzahl für `geladen / gesamt` ermittelt ([`log.commit_count`](config-toml.md#log-das-anwendungsprotokoll), ein Dropdown, wirkt sofort): **System-Git** startet einen Prozess `git rev-list --count` (Standard, normalerweise am schnellsten); **libgit2** zählt in GitPoulpi selbst und startet keinen Prozess, für Rechner, auf denen das Starten eines Prozesses langsam ist; **Aus** zählt nie und zeigt nur die geladenen Commits. |
| **Autoren über .mailmap anzeigen** | Das Log, Blame und der Dateiverlauf zeigen jeden Autor so, wie ihn die `.mailmap` des Repositorys nennt ([`log.use_mailmap`](config-toml.md#log-das-anwendungsprotokoll), ein Schalter, standardmäßig an, wirkt sofort). Die gespeicherten Commits ändern sich nie. Aus zeigt die Namen, wie sie committet wurden. Siehe `history-rewrite.md`, *Der Tab Identitäten*. |
| **Zeilenabstand** *(nur Desktop)* | [`ui.log_row_spacing`](desktop-toml.md#log-darstellung) in `desktop.toml`: der Abstand zwischen zwei Log-Zeilen, **Kompakt** (Standard), **Bequem** oder **Großzügig**. Wirkt sofort. |
| **Größe der Graph-Kreise** *(nur Desktop)* | [`ui.log_node_size`](desktop-toml.md#log-darstellung): die Größe der Graph-Kreise und der Avatare darin, **Klein**, **Normal** (Standard) oder **Groß**. Wirkt sofort. |
| **Darstellung der Merge-Commits** *(nur Desktop)* | [`ui.log_node_style`](desktop-toml.md#log-darstellung): wie der Graph einen Merge-Commit zeichnet, **Punkt mit Ring**, **Gefüllter Punkt** (Standard) oder **Avatar**. Wirkt sofort. |
| **Darstellung der Commits** *(nur Desktop)* | [`ui.log_commit_style`](desktop-toml.md#log-darstellung): wie der Graph einen Commit ohne Avatar zeichnet, **Ring** (Standard), **Gefüllter Punkt** oder **Punkt mit Ring**. Wirkt sofort. |

### Diff & Editor

![Die Seite Diff & Editor](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-editor.png)

| Option | Was sie tut |
|---|---|
| **Tab-Breite** | Spalten pro Tabstopp, 1 bis 8 (Standard 4). |
| **Zeilenende** | Was der Editor beim Speichern schreibt: **Auto (das der Datei behalten)**, **LF** oder **CRLF**. |
| **Syntaxhervorhebung** | Sprachfarben im Editor. |
| **Zeilennummern** | Die Zeilennummernspalte von Editor und Diff. |
| **Der Auswahl im Editor folgen** | Solange der Editor offen ist, öffnet die Auswahl einer anderen Datei im rechten Bereich diese ebenfalls im Editor, nachdem gefragt wurde, ob ungespeicherte Änderungen gespeichert werden sollen. Eine Datei, die sich nicht bearbeiten lässt, öffnet sich stattdessen in ihrer gewohnten Ansicht. Nur für die Änderungen der Arbeitskopie: Eine Datei, die aus einem Commit gewählt wird, verlässt den Editor für den Diff dieses Commits. Standardmäßig an ([`editor.follow_selection`](config-toml.md#editor)). |
| **Zeilenumbruch** | Bricht lange Diff-Zeilen um. |
| **Geänderte Wörter hervorheben** | Hebt in einer geänderten Zeile die Wörter, die sich von der gepaarten entfernten oder hinzugefügten Zeile unterscheiden, mit einem stärkeren Hintergrund hervor, in der Diff-Ansicht (Inline und Split), im Diff des Reviews und in den Dateien des Commits. Standardmäßig an ([`ui.diff_intraline`](tui-toml.md#ui-in-tuitoml)); auch **Diff: Hervorhebung geänderter Wörter umschalten** in der Palette. Siehe [Geänderte Wörter](interface-tour.md#geänderte-wörter-in-einem-diff). |
| **Standardlayout**, **Nur Hunks**, **Reine Leerraum-Änderungen anzeigen**, **Minimap** | Der Anfangszustand der Diff-Ansicht. Die Leiste der Diff-Ansicht ändert und speichert sie. |
| **Blame-Annotationen**, **Breite der Blame-Annotationen** *(Breite: nur Terminal-UI)* | Auf welcher Seite der Blame-Ansicht die Annotationsspalte steht (Avatar, Autor, Alter, Zusammenfassung): **right** (Standard) oder **left**, und ihre Breite in Zellen (24 bis 90). Den Rand der Spalte in der Blame-Ansicht zu ziehen oder die Tasten `>` / `<` zu drücken speichert die Breite hier ([`ui.blame_side`](tui-toml.md#ui-in-tuitoml), [`ui.blame_width`](tui-toml.md#ui-in-tuitoml)). Siehe [Blame](log-and-history.md#blame). |
| **Merge-Editor: nebeneinander ab (Spalten)** *(nur Terminal-UI)* | Ab dieser Breite zeigt der Merge-Editor A und B nebeneinander. Standard 100, Minimum 40, `0` heißt immer. Darunter sind A und B Tabs. Siehe [Merge-Konflikte lösen](merge-conflicts.md). |
| **Externer Editor** | Der Befehl für den Eintrag *Im Editor öffnen* einer Datei. `{file}` ist der Pfad. Leer: VS Code, falls installiert, sonst der Standard des Systems. |
| **Externes Diff-Tool** | Der Befehl für *Im externen Diff-Tool öffnen*. `{local}` und `{remote}` sind die beiden Versionen. Leer: `git difftool`. |
| **Externes Merge-Tool** | Der Befehl für *Im Merge-Tool öffnen* auf einer Konfliktkarte. `{base}`, `{local}`, `{remote}` und `{merged}` sind die Dateien. Leer: `git mergetool`. |
| **Dateimanager** | Der Befehl für *Im Ordner anzeigen*. `{path}` ist die Datei, `{dir}` ihr Ordner. |

### Öffnen in

![Die Seite Öffnen in, Tab Einträge: die Liste der Einträge, der bearbeitete Eintrag mit Bezeichnung und Befehl und die Schaltfläche + Hinzufügen](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-open-in.png)

Bearbeitet die Liste der Schaltfläche **Öffnen in** in der Titelleiste. Der Tab
**Allgemein** enthält die Schaltflächen **Beenden & cd** für Ordner, den **Standardeintrag**
und **Erkannte Standardwerte wiederherstellen**. Der Tab **Einträge** ist eine
[Liste](#listen) (je eine Bezeichnung und ein Befehl): **+ Hinzufügen ▾** bietet die Voreinstellungen und **Eigenen** an, und der Standardeintrag ist mit `★`
markiert. Zu den Feldern des ausgewählten Eintrags gehören **Kann einen Worktree öffnen** (standardmäßig angehakt:
der Eintrag wird im Menü „Öffnen in“ einer Worktree-Zeile angeboten, siehe
[Worktrees](worktrees.md)) und eine Schaltfläche **Testen**.
Siehe [Öffnen in](open-in.md).

Die erste Zeile, **Dem Ordner des aktiven Tabs folgen** *(nur Terminal-UI)*, hat zwei Werte:

- **Schaltflächen** (Standard): Die Tab-Leiste zeigt **Beenden & cd hierher**, wenn
  der aktive Tab nicht der Ordner ist, in dem GitPoulpi gestartet wurde.
- **auto**: keine Schaltfläche. Jedes Beenden wechselt den Ordner Ihrer Shell auf den
  aktiven Tab, und das Öffnen eines neuen Tabs führt den Standardeintrag von Öffnen
  in aus.

Siehe [Dem Ordner des aktiven Tabs folgen](following-the-tab-folder.md).

### Bilder

Wie Bilddateien angezeigt werden und welches Programm **Bearbeiten in** nutzt. Siehe
[Bilder](image-view.md). Der Tab **Allgemein** enthält die Anzeigeoptionen unten, den
**Standardeintrag** und **Erkannte Standardwerte wiederherstellen**; der Tab **Editoren**
ist die Liste der Bildeditoren. Ein Build ohne Bildvorschau hat keine Anzeigeoptionen.

| Option | Was sie tut |
|---|---|
| **Bilder in der Vorschau zeigen** | Zeigt eine Bilddatei in der Diff-Ansicht und der Dateiansicht als Bild. Aus: der einfache Binärhinweis. Standardmäßig an. |
| **Ohne Bildprotokoll** *(nur Terminal-UI)* | Auf einem Terminal ohne Inline-Bildprotokoll: **Halbblock-Farben** (Standard) oder **Nur Infokarte**. |
| **Max. Vorschaugröße** | Größere Bilder werden nicht dekodiert; stattdessen erscheint die Infokarte. Eine Zahl und MiB oder GiB, Standard 32 MiB, bis zu 1 GiB ([`ui.image_view_max_mib`](tui-toml.md#bilder), [`ui.image_view_max_unit`](tui-toml.md#bilder)). |
| **Pixelig zoomen ab** | `1x`, `2x` (Standard) oder `nie`: Ab diesem Zoom zeigt das Bild eckige Pixel statt eines geglätteten Bildes. |
| **Zoom und Scrollen vorher/nachher koppeln** | Die beiden Bereiche eines Bild-Diffs teilen sich einen Zoom und eine Scroll-Position. Standardmäßig an. |

Der Tab **Editoren** ist eine [Liste](#listen) wie die Liste [Öffnen in](open-in.md):
je Editor eine **Bezeichnung**, ein **Befehl**, die
Variablen-Chips `${file}` `${dir}` `${name}` `${repo}` und **Mit Beispielbild testen**;
**+ Hinzufügen ▾** bietet Voreinstellungen und **Eigenen** an, und **Erkannte
Standardwerte wiederherstellen** setzt die Liste zurück. Bis Sie sie bearbeiten,
enthält die Liste die auf diesem Rechner installierten Editoren und die Standard-App
des Systems. Jede Änderung gilt sofort.

### Git-Backend

Welche Implementierung die Git-Arbeit erledigt (`gitpoulpi ui show settings git-backend`;
`[git_backend]` in `config.toml`). Jede Änderung gilt für den nächsten Vorgang:
Es muss kein Daemon neu gestartet werden.

| Option | Was sie bewirkt |
|---|---|
| **Haupt-Backend** | **libgit2** (Standard) arbeitet in GitPoulpi und startet für die meisten Lesevorgänge keinen Prozess; was es nicht genau wie Git kann, gibt es weiterhin an System-Git ab. **System-Git** führt das auf Ihrem Computer installierte Programm `git` aus. **Git in WSL** (nur Windows) führt git in einer WSL-Linux-Distribution aus (WSL 1 oder WSL 2), über ein einziges `wsl.exe` für alle seine Befehle; es wird angeboten, sobald WSL und eine Distribution gefunden sind; git darin muss 2.34 oder neuer sein, was der erste dort ausgeführte git-Befehl prüft. **Auf Standard zurücksetzen** kehrt zu libgit2 zurück (und löscht das ältere [`general.default_backend`](config-toml.md#general)). |
| **WSL-Distribution** | Nur Windows. Die Distribution, in der Git in WSL läuft, so benannt, wie `wsl --list` sie nennt; leer: die Standarddistribution von WSL ([`git_backend.wsl_distro`](config-toml.md#git_backend-welche-implementierung-die-git-arbeit-erledigt)). Darunter steht, was die letzte Prüfung ergeben hat (die Distribution und ihre git-Version oder der Grund, warum Git in WSL nicht laufen kann: WSL nicht installiert oder wartet auf einen Neustart, keine Distribution, git fehlt oder ist zu alt). Die Prüfung läuft, wenn diese Seite angezeigt wird, und listet nur die Distributionen auf (`wsl --list`), was WSL nicht startet: Solange in der Distribution noch kein git-Befehl lief, wird ihr git als noch nicht geprüft angezeigt. Eine Warnung erscheint, wenn Vorgänge, die den Index lesen, zwischen Git in WSL und einem Windows-Backend aufgeteilt sind: Jedes liest alle Dateien neu ein, die das andere aktualisiert hat. Siehe [Git in WSL](config-toml.md#git-in-wsl) für Pfade, Zeilenenden, Anmeldedaten, SSH, Hooks und LFS. |
| **Gesamtzahl der Commits** | Nur zur Anzeige: wie die Statuszeile die Commits zählt, gewählt unter [Verlauf & Graph](#verlauf--graph) (**Gesamtzahl der Commits zählen mit**). |
| **Vorgänge, die beide Backends können** | Eine Zeile pro Familie: Repositorys öffnen und anlegen, Status, Log und Graph, Diff, Blame, Dateiinhalte und Bäume, Branch-, Tag- und Remote-Listen, Konfliktlisten und -vorhersage, Stagen und Unstagen, Commit, Branches, Tags, Reset, Reword und Amend, Repository-Einstellungen und Remote-URLs, Rückgängig-Snapshots. Jede steht auf **Haupt-Backend erben** (Standard), **libgit2** oder **System-Git**; die Wahl von **Haupt-Backend erben** setzt die Zeile zurück. Der Hinweis unter einer Zeile sagt, wann libgit2 die Arbeit trotzdem an System-Git abgibt, weil es sie falsch machen würde (ein LFS-Repository, Commit-Hooks, das Abschließen eines Merge, ein Dateifilter, Staging von Hunks, Mixed- und Hard-Reset...): Das gilt unabhängig von Ihrer Wahl. Unter Windows bietet jede auch **Git in WSL** an. **Alle Vorgänge zurücksetzen** stellt jede Zeile wieder auf Haupt-Backend erben. |
| **Vorgänge, die nur ein Git-Programm kann** | Eine Zeile pro Familie, jeweils eine Auswahlliste: **Haupt-Backend erben** (Standard), **System-Git** oder **Git in WSL** (nur Windows); libgit2 antwortet für sie nie. **Haupt-Backend erben** nimmt das Haupt-Backend, wenn es ein Git-Programm ist (System-Git oder Git in WSL), sonst System-Git. Die Familien: Netzwerk (Fetch, Pull, Push, Klonen), Checkout, Merge, Rebase, Cherry-Pick und Revert, Stash, Worktrees, Submodule, Umschreiben der Historie und Aufteilen von Commits, Git LFS, Patches und teilweises Verwerfen, Dateiverlauf, Patch-ID-Äquivalenz, Hinzufügen/Umbenennen/Entfernen von Remotes, Konfliktlösung, Sparse Checkout, ignorierte Dateien/Attribute/Zeilenenden, unterbrochene Vorgänge und Wiederherstellung. |

Ein Repository kann auf seiner Seite
[Git & Codierung](#repository-spezifisch-git--codierung) sein eigenes Haupt-Backend wählen. `gitpoulpi config set
git_backend.main system-git` und `gitpoulpi config set
git_backend.operations.status libgit2` tun dasselbe auf der Befehlszeile (und
für einen Agenten über das MCP-Werkzeug `config_set`).

### Konfliktvermeidung

Der globale Teil der proaktiven Konflikterkennung (`gitpoulpi ui show settings conflict-prevention-global`); die Seite eines Repositorys ist
[Repository-spezifisch: Konfliktvermeidung](#repository-spezifisch-konfliktvermeidung). Der Palettenbefehl **Konflikte: Basis-Branch-Listen bearbeiten...** öffnet diese Seite.

| Option | Was sie tut |
|---|---|
| **Proaktive Konflikterkennung aktivieren** | Standardmäßig an ([`general.conflict_detection`](config-toml.md#general)). Warnt im Log, wenn ein Merge des aktuellen Branches in den Branch, von dem er abzweigte, Konflikte verursachen würde, bevor Sie es versuchen. Ein Repository kann sie auf seiner eigenen Seite **Konfliktvermeidung** für sich ausschalten. Siehe [Merge-Konflikte lösen](merge-conflicts.md#konfliktvermeidung). Wirkt beim Schließen der Einstellungen. |
| **Standard-Basis-Branches** | Unter dem Schalter. Die Liste von Basis-Branch-Mustern, die Repositories verwenden, wenn sie keine eigenen haben: **Integriert (`**`)**, also jeder Branch, oder eine Ihrer benannten Listen ([`conflict_prevention.default_list`](config-toml.md#conflict_prevention-basis-branch-listen)). Sie gilt für die geöffneten Repositories, wenn die Einstellungen geschlossen werden. **Auf integrierten Standard zurücksetzen** kehrt zu `**` zurück. |
| **Basis-Branch-Listen** | Ebenfalls auf dieser Seite: Ihre benannten Listen von Basis-Branch-Mustern (`[conflict_prevention.lists.<name>]`), je ein Block mit seinem **Namen** (beim Umbenennen bleibt sie der Standard, falls sie es war; ein Repository, das dem alten Namen folgte, verwendet die Standardliste, bis Sie sie erneut wählen), seinen **Mustern** (eines pro Zeile, `Enter` oder ein Klick öffnet den Editor, `Ctrl+S` übernimmt sie), **Zum Standard machen** und **Liste löschen** (fragt zuerst und sagt, dass Repositories, die ihr folgen, stattdessen die Standardliste verwenden). Geben Sie unter **Neue Liste** einen Namen ein und drücken Sie `Enter`, um eine anzulegen; sie beginnt mit `**`. Das Bearbeiten einer Liste ändert jedes Repository, das ihr folgt. |

![Einstellungen > Konfliktvermeidung: der globale Schalter und die Standard-Basis-Branches](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-conflict-prevention.png)

### Repository-spezifisch: Git & Codierung

![Die Seite Git & Codierung für dieses Repository](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-git.png)

| Option | Was sie tut |
|---|---|
| **Git-Backend** | Das eigene Haupt-Git-Backend dieses Repositorys: **(geerbt)** (das Haupt-Backend von [Git-Backend](#git-backend)), **libgit2**, **System-Git** oder **Git in WSL** (nur Windows). Es hat auch Vorrang vor den auf der Seite Git-Backend gewählten Vorgängen; was nur ein Git-Programm kann, läuft immer über System-Git oder Git in WSL, nie über libgit2, und was libgit2 falsch machen würde, nutzt weiterhin System-Git. Gilt für den nächsten Vorgang (`[preferences.git_backend]` in `repo-state.toml`). |
| **Pull-Schaltfläche** | Was die Pull-Schaltfläche tut: Merge (Fast-Forward, wenn möglich), nur Fast-Forward oder Rebase. Global. Die `▾`-Einträge ändern sie nicht. |
| **Push-Schaltfläche** | **direkt** pusht sofort; **ask** zeigt zuerst das Remote-Menü. Global. |
| **Jedes Remote vor einem Push prüfen** | Standardmäßig an ([`git.push_group_preflight`](config-toml.md#git-credentials-ssh)). Vor einem Push eines Branches mit zusätzlichen Push-Zielen wird zuerst jedes Remote angesehen (eine kurze Abfrage, plus ein Download von diesem Remote nur, wenn es abweicht), damit ein Problem beim dritten Remote sichtbar wird, bevor der erste Push startet. Aus: nacheinander an jedes Remote pushen und berichten, was passiert ist. Global. |
| **Commit-Graph-Datei aktuell halten** | Standardmäßig an ([`git.commit_graph_maintenance`](config-toml.md#git-credentials-ssh)). GitPoulpi schreibt die Commit-Graph-Datei von Git (`objects/info/commit-graph`) jedes geöffneten Repositorys, wenn sie fehlt oder hinter den Branches zurückliegt (nach neuen Commits, nach einem Fetch): im Hintergrund, einige Sekunden nachdem es das Repository gelesen hat, mit niedriger Priorität, ein Repository nach dem anderen, nie während ein anderes Programm sie schreibt. Der Graph, die Commit-Gesamtzahl und der Verlauf einer Datei lesen dann diese Datei statt jedes Commits, was in einem großen Repository zählt (siehe [Leistungsbudgets](../../developer/perf-budgets.md), „Repository tuning“). Ein Repository mit `core.commitGraph = false` bleibt unberührt. Aus: GitPoulpi schreibt die Datei nie (das `gc` von Git kann es weiterhin). Global. |
| **Merge: Fast-Forward** | Was ein von Ihnen gestarteter Merge tut, wenn sich der Branch einfach vorspulen ließe: **never** (Standard) erzeugt immer einen Merge-Commit, **allowed** spult vor, wenn möglich (Gits eigener Standard), **only** spult vor oder lehnt ab. Global ([`git.merge_fast_forward`](config-toml.md#git-credentials-ssh)); ein Repository überschreibt es auf seiner Seite [Merge-Optionen](#repository-spezifisch-merge-optionen). |
| **Standardcodierung** | Die Codierung, mit der Text angezeigt wird, der **kein gültiges UTF-8 ist**: Dateiinhalte, Blame, Diffs und Commit-Nachrichten. Die Seite hat eine globale Zeile und eine Zeile für dieses Repository; die des Repositorys gewinnt. Gültiges UTF-8 wird nie neu dekodiert, und Staging kodiert nie etwas um. |
| **core.autocrlf**, **core.eol** | Die eigenen Git-Einstellungen dieses Repositorys. Die Zeile schreibt `core.autocrlf` oder `core.eol` in die Git-Konfiguration des Repositorys. **(geerbt)** entfernt den Wert des Repositorys, sodass Ihre globale Git-Konfiguration gilt. `Ctrl+Z` stellt den vorherigen Wert wieder her. Das CLI-Gegenstück ist `gitpoulpi repo-config`. |
| **Dateisystem-Monitor (core.fsmonitor)** | Eine eigene Git-Einstellung dieses Repositorys. Eingeschaltet schreibt sie `core.fsmonitor = true` in die Git-Konfiguration des Repositorys: Git startet seinen eingebauten Dateisystem-Monitor, einen kleinen Hintergrundprozess, der ihm sagt, welche Dateien sich geändert haben, sodass git status nicht das ganze Arbeitsverzeichnis durchsucht. Aus entfernt den Schlüssel (Ihre globale Git-Konfiguration gilt wieder); GitPoulpi schreibt ihn nie ohne diesen Schalter. Wenn GitPoulpi einen Worktree entfernt, beendet es zuerst dessen Monitor. Braucht ein Git mit eingebautem Monitor (2.36 oder neuer unter Windows und macOS; Linux-Builds, die ihn enthalten, `git version --build-options` listet `feature: fsmonitor--daemon`); bei einem anderen Git sagt die Zeile, dass er nicht verfügbar ist. libgit2 liest weder diesen Schlüssel noch den Cache für nicht verfolgte Dateien: Sie beschleunigen den Status dort, wo System-Git ihn ausführt ([Git-Backend](#git-backend), **Status**). `Ctrl+Z` stellt den vorherigen Wert wieder her. |
| **Cache für nicht verfolgte Dateien (core.untrackedCache)** | Eine eigene Git-Einstellung dieses Repositorys. Eingeschaltet schreibt sie `core.untrackedCache = true`: Ein Status merkt sich, welche Ordner keine neuen Dateien enthielten, und durchsucht sie nicht erneut. Funktioniert mit oder ohne den Monitor. Aus entfernt den Schlüssel. `Ctrl+Z` stellt den vorherigen Wert wieder her. Wenn das Repository 10 000 Dateien oder mehr verfolgt und eine der beiden Einstellungen aus ist, weist ein einzeiliger Hinweis darüber darauf hin, außer unter Windows, wo beide nachweislich einen einfachen Status langsamer machten. Die Entsprechung auf der Befehlszeile ist `gitpoulpi repo-config set core.fsmonitor true` (`unset` zum Entfernen). |
| **Weitere Remotes für den Push neuer Branches** | Nur dieses Repository: unter dieser Überschrift ein Kontrollkästchen je Remote des Repositorys. Ein angehaktes Remote wird zum zusätzlichen Push-Ziel jedes neuen Branches, neben seinem Upstream, in dem Moment, in dem der Branch zum ersten Mal einen Upstream bekommt (ein erster Push, der ihn setzt, oder ein aus einem Remote-Branch erstellter Branch). Die Auswahl wird in die eigenen `gitpoulpi-push-to`-Schlüssel des Branches kopiert, sodass bereits vorhandene Branches unverändert bleiben: Bearbeiten Sie diese über das Abzeichen **Remotes** in ihrer Refs-Zeile (oder `u` auf der Zeile). Gespeichert in den Daten des Repositorys (`default_push_targets` in `repo-state.toml`). |
| **Git LFS** | Zeigt Git LFS in der Oberfläche. Siehe [Git LFS](lfs.md). |
| **LFS-Filter vor Pull und Push installieren** | Führt vor einem Pull oder Push `git lfs install --local` aus, wenn das Repository LFS nutzt und seine Filter fehlen. |
| **Programm git-lfs** | Das erkannte Programm `git-lfs` (nur lesend). |
| **LFS für dieses Repository initialisieren** | Führt jetzt `git lfs install --local` aus. |

### Repository-spezifisch: SSH & Zugangsdaten

`gitpoulpi ui show settings ssh-credentials`. Wie sich *dieses Repository* anmeldet, gespeichert im privaten Ordner von
GitPoulpi: Es wird nichts in das Repository oder in die Konfiguration von git geschrieben, und es ist nicht
rückgängig zu machen (wie jede Einstellung). Es gilt nur für Fetch, Pull, Push, Submodule und LFS dieses Repositorys. Das
CLI-Gegenstück ist `gitpoulpi repo-auth` (siehe die [CLI-Referenz](cli-reference.md)). Die Seite erreichen Sie auch über
die Befehlspalette: **Repository: SSH & Zugangsdaten...**. Gesendet wird nichts, bis Sie **Speichern** drücken; die Seite
fragt den Daemon, blockiert also nie.

| Zeile | Was sie bewirkt |
|---|---|
| **HTTPS: Anmelden mit** | **System** (die eigenen Helper von git, der Standard), **GitPoulpi-Konto** (das Token einer Integration; Konten, deren Host eines der Remotes dieses Repositorys ist, stehen zuerst, und die Zeile darunter sagt, was die letzte Token-Prüfung ergab: fehlende und überzählige Scopes), **Credential-Helper** oder **Token-Befehl**. |
| **Git-Benutzername** | Wird als Benutzername von HTTPS-Remotes gesendet. Mit **System** lässt er einen Credential-Manager eines von mehreren gespeicherten Konten wählen. |
| **Von diesem Repository gesetzte Credential-Helper ignorieren** | Nur bei **System**. Die Helper, die das Repository für sich selbst setzt (seine `.git/config`, eingebundene Dateien), stehen darunter mit der Datei, aus der jeder kommt; die System- und globalen Helper funktionieren weiter. |
| **Helper**, **Befehl**, **Hosts**, **Cache (Minuten)** | Ein Befehl, den das Repository zur Anmeldung ausführt. Ein *Helper* ist ein git-Credential-Helper; ein *Token-Befehl* gibt ein Token aus (die Argumentliste wird an Leerzeichen getrennt, ein Argument mit Leerzeichen kommt in Anführungszeichen, und sie steht unter **Wird ausgeführt als**; es läuft keine Shell, der Befehl läuft im Repository-Ordner). **Hosts** beschränkt ihn auf diese Hosts (leer: der Host des Haupt-Remotes); **Cache** ist, wie lange ein Token wiederverwendet wird (standardmäßig 50 Minuten). **Aktuellen Helper dieses Repositorys verwenden** kopiert den Helper, den das Repository setzt, in das Feld. |
| **Für die Hosting-API verwenden (Issues, Pull Requests)** | Mit einem Token-Befehl: Derselbe Befehl liefert auch das Token für die Issue- und Pull-Request-Aufrufe dieses Repositorys, anstelle Ihres persönlichen Tokens (ein Installations-Token einer GitHub App, sodass Kommentare als die App erscheinen). Das An- oder Ausschalten fragt nach einer Bestätigung. Siehe „Als GitHub-App-Bot handeln“ in der Anleitung [Hosting-Integrationen](hosting-integration.md). |
| **Zuweisung** | **Erlaubt** (Standard) oder **Gesperrt**, sofort gespeichert. Gesperrt lässt sich in den Issues und Pull Requests dieses Repositorys nichts zuweisen, weder in der App noch per CLI oder durch einen Agenten; bestehende Zugewiesene bleiben sichtbar. |
| **Senden als** | Überschreibt für dieses Repository den globalen Namen **Senden als** ([`general.hosting_post_as`](config-toml.md#general)); leer gilt die globale Einstellung. |
| **SSH: Anmelden mit** | **System** (die eigene Einrichtung von ssh, der Agent und die Standardschlüssel), **Schlüsseldatei** oder **Kontoschlüssel** (der Schlüssel einer Integration). |
| **Datei mit privatem Schlüssel** | Wählen Sie einen der Schlüssel in `~/.ssh` oder geben Sie einen Pfad ein. Nur dieser Schlüssel wird angeboten, jedem SSH-Remote des Repositorys, Submodule eingeschlossen. Können andere Konten die Schlüsseldatei lesen (ein Rechtebit für Gruppe oder Andere unter Linux und macOS, ein Eintrag für Jeder, Benutzer oder Authentifizierte Benutzer unter Windows), warnt eine Meldung, dass OpenSSH einen solchen Schlüssel ablehnt („bad permissions“), und **Auf mein Konto beschränken** behebt das (`chmod 600`, unter Windows eine DACL nur für Ihr Konto und SYSTEM). |
| **Known-Hosts-Datei**, **Strenge Prüfung des Hostschlüssels** | Eine optionale Datei mit vertrauenswürdigen Hostschlüsseln, und das Ablehnen eines Hosts, der nicht darin steht. |
| **ssh-Programm** | Das Programm, das ausgeführt wird (schreibgeschützt). |
| **In der git-Konfiguration festgelegt** | Nur wenn dieses Repository ein eigenes `core.sshCommand` setzt (die alte Festlegung „SSH-Schlüssel für dieses Repository“, die GitPoulpi früher schrieb). Der Befehl wird schreibgeschützt angezeigt. **In GitPoulpi übernehmen** speichert die entsprechende Wahl **Schlüsseldatei** und entfernt dann die Festlegung aus der Konfiguration von git; es wird angeboten, wenn der Befehl eine einfache Festlegung `ssh -i <key>` ist, und nur solange die Seite keine ungespeicherten Änderungen hat und ihre SSH-Wahl noch **System** ist. Jeder andere Befehl wird stattdessen mit einem Hinweis gezeigt: Bearbeiten Sie ihn mit `git config`. Das Übernehmen ist nicht rückgängig zu machen, wie jede Einstellung hier, und das Entfernen der Festlegung steht auch nicht im Undo-Verlauf (nichts geht verloren: Der Schlüssel liegt im Profil). |
| **Remotes** | Schreibgeschützt: jedes Remote mit seinem Protokoll und der Identität, die es verwendet. Einstellungen, die das Profil überschreibt (`core.sshCommand`, `credential.helper`), stehen mit ihrer Datei da, und ein Profil, das nicht verwendet werden kann, sagt warum. |

Schaltflächen (jede mit einer Taste: `Tab`/`Left`/`Right` zwischen ihnen, `Enter` drückt):

- **Verbindung testen** prüft jedes Remote mit den gespeicherten Einstellungen, erst Fetch, dann Push (es werden keine Daten
  bewegt), und öffnet ein Ergebnisfenster: je Remote ok oder fehlgeschlagen, die Identität, die geantwortet hat (der
  Schlüssel, den der Server akzeptierte, oder das Konto, dessen Token akzeptiert wurde), die Dauer und eine einfache
  Erklärung eines Fehlers. Es läuft im Hintergrund, nach einem Moment mit einem Spinner. Das Fenster scrollt mit
  `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End`, dem Mausrad und seiner Scrollleiste und schließt mit `Esc` oder seinem Kreuz.
  Das Palettengegenstück ist **Repository: Verbindung testen**.
- **Speichern** sendet die Wahl. **Zurücksetzen** verwirft die ungespeicherten. Wer die Einstellungen mit ungespeicherten
  Änderungen schließt, wird zuerst gefragt.
- **Standard verwenden** fragt nach und vergisst dann das Profil: die Helper von git für HTTPS und die eigene Einrichtung von
  ssh für SSH. Das Palettengegenstück ist **Repository: Standard-Zugangsdaten verwenden**, das ebenfalls nachfragt.

Beim Speichern eines **Credential-Helpers** oder **Token-Befehls** fragt GitPoulpi zuerst **Diesen Befehl erlauben?**: Der
Befehl wird Wort für Wort gezeigt (Steuerzeichen werden ausgeschrieben, lange Zeilen umbrochen), mit seinem SHA-256 und zwei
Antworten, `1` **Speichern und erlauben** und `2` **Abbrechen**. Keine Antwort ist vorgewählt, bis Sie eine Pfeiltaste oder
eine Ziffer drücken, sodass ein versehentliches `Enter` nichts bewirkt; `Esc`, **Abbrechen** und das Kreuz des Fensters
brechen alle ab. `PgUp`/`PgDn`/`Home`/`End` und die Scrollleiste scrollen einen langen Befehl. Ist der Befehl schon gespeichert
und unverändert, fragt das Speichern der anderen Hälfte der Seite nicht erneut.

Ein Profil, das nicht verwendet werden kann (eine fehlende Schlüsseldatei, eine Quelle, die diese Version noch nicht
ausführt), lässt die Übertragung mit seinem Grund scheitern, statt auf die Identität des Rechners zurückzufallen.

Ist das Profil nicht ganz Standard, endet das **Push**-Menü mit einer Zeile, die sagt, als wer sich der Push anmeldet
(**Anmeldung als: github-corp (Token)** oder **SSH-Schlüssel: work_ed25519**); sie öffnet diese Seite. Dieselbe Zeile steht
in den Einträgen des Aktivitätsprotokolls zu Fetch, Pull und Push. Ein Fehler, den die Wahl auf dieser Seite verursacht hat
(ein Credential-Helper, der nicht lief, ein noch unbekannter SSH-Hostschlüssel, eine abgelehnte Anmeldung, ein fehlgeschlagener
Token-Befehl, ein Token, das nicht gesendet wurde, weil der Server nicht die Adresse des Kontos ist), zeigt an seinem Eintrag im
Aktivitätsprotokoll eine Schaltfläche **SSH & Zugangsdaten...** (`r` am Eintrag), neben **Integrationen öffnen**, wenn ein
Integrationskonto die Quelle sein kann. Die Zeile **SSH & Zugangsdaten...** des Tab-Menüs öffnet die Seite ebenfalls; sie
ersetzt das alte Menü **SSH-Schlüssel...** und seinen Paletteneintrag.

### Repository-spezifisch: Sparse Checkout

Dieselben Bedienelemente wie im Dialog Sparse Checkout (`Repository: Sparse Checkout...`), als Seite der Einstellungen
dieses Repositorys (`gitpoulpi ui show settings sparse-checkout`).

| Option | Was sie tut |
|---|---|
| **Status** | Ob dieses Arbeitsverzeichnis ein Sparse Checkout ist. |
| **Zu behaltende Verzeichnisse** | Ein Verzeichnis pro Zeile, relativ zum Wurzelverzeichnis des Repositorys. `Enter` (oder ein Klick) öffnet einen mehrzeiligen Editor: `Ctrl+S` übernimmt den Text, `Esc` verwirft ihn. Solange Sparse Checkout an ist, zeigt das Feld die aktuellen Verzeichnisse. Der Cone-Modus von Git kennt nur Verzeichnisse (keine Muster, keine einzelnen Dateien), die Dateien im Wurzelverzeichnis werden immer ausgecheckt, und eine leere Liste wird abgelehnt. |
| **Sparse Checkout starten** | Checkt nur die aufgeführten Verzeichnisse aus. Ist Sparse Checkout einmal an, heißt dieselbe Schaltfläche **Verzeichnisliste anwenden** und wendet die bearbeitete Liste an: Ein Verzeichnis, das aus der Liste gestrichen wurde, wird aus Ihrem Arbeitsverzeichnis entfernt. Ausgegraut, solange die Liste leer ist. |
| **Sparse Checkout beenden** | Zurück zum vollständigen Checkout: Jede Datei kommt wieder (nach einer Bestätigung). Ausgegraut, solange Sparse Checkout aus ist. |
| **Sparse Checkout auffrischen** | Wendet die aktuelle Liste noch einmal an (zum Beispiel nachdem ein Skript oder ein anderes Werkzeug Dateien außerhalb davon ausgecheckt hat). Gesendet werden die aktuellen Verzeichnisse, nicht der ungesendete Text des Feldes. Ausgegraut, solange Sparse Checkout aus ist. |

Die Schaltflächen laufen als gewöhnliche Hintergrundaktionen (die Seite zeigt „Sparse Checkout wird angewendet...“,
solange eine läuft). Wie der Dialog sind sie nicht im Rückgängig-Stapel: Es geht nichts verloren, und **Deaktivieren**
bringt jede Datei zurück.

### Repository-spezifisch: LFS

Der LFS-Zustand dieses Repositorys (`gitpoulpi ui show settings lfs`; nicht in einem Build ohne LFS).

- **Nicht initialisiert:** „Git LFS ist in `<Repository>` nicht eingerichtet“ und die Schaltfläche **LFS hier
  einrichten**, die `git lfs install --local` ausführt (die Filter und Hooks dieses Repositorys, nie Ihre globale
  Konfiguration; erfordert `git-lfs`). Leitet die `.gitattributes` des Repositorys schon Dateien über LFS, aber seine
  Hooks fehlen, sagt die Seite das.
- **Initialisiert:** „Git LFS ist in `<Repository>` eingerichtet“ und die in `.gitattributes` verfolgten Muster
  (`filter=lfs`).

LFS gilt als **initialisiert**, wenn dieses Repository eigene LFS-Hooks hat (den Hook `pre-push` oder `post-checkout`,
den `git lfs install --local` schreibt). Filter allein zählen nicht: `git lfs install` auf Benutzerebene setzt sie für
jedes Repository, sodass jedes Repository initialisiert aussähe.

Die Schaltfläche **`LFS ▾`** der Symbolleiste folgt demselben Zustand: Sie erscheint nur in einem Repository, in dem LFS
initialisiert ist oder `.gitattributes` es schon nutzt, und bleibt in einem gewöhnlichen Repository ausgeblendet (und
solange das erste Lesen des LFS-Zustands eines Repositorys noch nicht angekommen ist, kann sie also einen Moment nach dem
Öffnen des Repositorys erscheinen). Das Initialisieren auf dieser Seite lässt sie erscheinen. Die Palettenbefehle
`LFS:` bleiben überall verfügbar, auch **LFS: Für dieses Repository initialisieren**.

### Repository-spezifisch: Commit

Wie sich ein Commit in diesem Repository verhält (`gitpoulpi ui show settings commit`). Beide Schalter sind
standardmäßig **aus** und werden nur für dieses Repository gespeichert (`[preferences]` in
[`repo-state.toml`](config-reference.md#einstellungen-pro-repository-gitpoulpirepo-statetoml)).

| Einstellung | Was sie tut |
|---|---|
| **Push bei jedem Commit** | Pusht nach einem erfolgreichen Commit den ausgecheckten Branch an seinen Upstream, wie der übliche Push (eine verfolgte Übertragung, mit dem Lauftext „Commit wird erstellt, danach Push...“). Ein Branch ohne Upstream wird committet, aber nicht gepusht, und die Meldung sagt es: Der erste Push eines neuen Branches bleibt der Schaltfläche **Push** vorbehalten, die den Upstream setzt. Ein abgelehnter Push öffnet die übliche Karte „Push abgelehnt“; der Commit bleibt. |
| **Git-Hooks standardmäßig bei jedem Commit umgehen** | Das Kontrollkästchen **Hooks überspringen** des Commit-Formulars (neben **Vorherigen Commit ändern**; `Shift+H` im Status-Bereich oder **Commit: Hooks überspringen umschalten** in der Palette) ist vorab angehakt, sodass die Hooks `pre-commit` und `commit-msg` nicht laufen (`git commit --no-verify`). Es bleibt eine Entscheidung je Commit: Nach einem Commit kehrt es zu dieser Vorgabe zurück. |

Ohne die Vorgabe laufen die Commit-Hooks eines Repositorys bei jedem Commit, gleich welches Backend GitPoulpi nutzt (ein
Repository mit Commit-Hooks wird über das System-`git` committet, weil libgit2 keine ausführt). Ein Hook, der scheitert,
zeigt seine Ausgabe in seinem Eintrag im Aktivitätsprotokoll (die Statuszeile meldet, dass der Commit fehlgeschlagen ist), und nichts wird committet.

### Repository-spezifisch: Merge-Optionen

Zwei Einstellungen. **Fast-Forward** legt fest, was ein Merge tut, wenn sich der Branch einfach vorspulen ließe:

| Auswahl | Ein von Ihnen gestarteter Merge... |
|---|---|
| **(geerbt)** | folgt der globalen Einstellung **Merge: Fast-Forward** auf der Git-Seite (Standard **never**). |
| **never** | erzeugt immer einen Merge-Commit (`git merge --no-ff`), auch wenn der Branch nur voraus ist. Der erste Elternteil des Commits ist die alte Spitze, der zweite der gemergte Branch, und seine Nachricht ist die von Git (`Merge branch 'x' into y`). |
| **allowed** | spult per Fast-Forward vor, wenn es geht, und erzeugt sonst einen Merge-Commit (Gits Standard). |
| **only** | spult per Fast-Forward vor und lehnt mit *cannot fast-forward* ab, wenn die Branches auseinandergelaufen sind (`git merge --ff-only`). |

Sie gilt für jeden Merge, den Sie starten: das Menü des Branches, Drag-and-drop, `Merge` in der Palette und `gitpoulpi merge`
(dessen Flags `--ff`, `--no-ff` und `--ff-only` sie für einen Merge überschreiben). Die Menüs sagen, was der Merge tun wird:
*Merge von x in y (Merge-Commit)*, *(Fast-Forward)* oder *(nur Fast-Forward)*, und der getrennte Eintrag
*Fast-Forward von y auf x* (samt Palettenbefehl) bleibt bei jeder Auswahl eine Geste entfernt. Ein Merge-Commit ist ein
gewöhnlicher Rückgängig-Eintrag, wie ein Fast-Forward. Die Flow-Aktionen wählen ihre eigene Merge-Strategie und ignorieren diese Einstellung.

Ihre eigene Wahl gewinnt gegen die von Git: Ein Merge, den GitPoulpi unter **never** oder **only** startet, übergibt das Flag
ausdrücklich, sodass ein [`merge.ff`](config-toml.md#git-credentials-ssh) in der Git-Konfiguration des Repositorys überschrieben wird. Nur unter **allowed** gilt Gits `merge.ff`
noch, und wenn das Repository es setzt, zeigt die Seite es unter der Zeile. (Dafür wird nur die eigene `.git/config` des Repositorys gelesen, nicht Ihre globale Git-Konfiguration.)

**Squash** (standardmäßig aus). Ist er an, legt der Merge eines lokalen Branches (das Menü des Branches,
Drag-and-drop, `Merge` in der Palette) die Änderungen des Branches in den Index, ohne einen Merge-Commit zu erstellen
(`git merge --squash`): Der Commit bleibt Ihnen überlassen. Das Commit-Formular öffnet sich mit der Squash-Nachricht von
Git (`SQUASH_MSG`, Kommentarzeilen entfernt), einmal je Squash. Danach läuft nichts mehr (kein `MERGE_HEAD`), daher gilt
**Abbrechen** nicht: Zum Zurücknehmen verwerfen Sie die gestagten Änderungen. Ein Squash, der an Konflikten anhält,
lässt sie im Status-Bereich zurück wie jeder Merge mit Konflikten. Die gestagten Änderungen sind kein Rückgängig-Eintrag
(keine Ref hat sich bewegt, es gibt also nichts wiederherzustellen); `gitpoulpi merge <branch> --squash` der CLI tut
dasselbe, gleich welche Einstellung gilt. Ein Squash gewinnt gegen **Fast-Forward**.

### Repository-spezifisch: Nachrichtenvorlage

Eine Nachricht, mit der das Commit-Formular beginnt (`gitpoulpi ui show settings commit-template`).

- **Leeren Commit-Bereich mit der Vorlage vorbefüllen**: Ein *leeres* Commit-Formular wird mit der Vorlage vorbelegt, einmal
  je Commit (wer sie von Hand leert, dem wird das bis zum nächsten Commit überlassen).
- **Kommentarzeilen beim Commit weglassen**: Beim Erstellen des Commits werden Zeilen, die mit `#` (oder dem
  `core.commentChar` des Repositorys) beginnen, aus der Nachricht entfernt, wie es `git commit --cleanup=strip` täte.
  GitPoulpi committet mit `-m`, das Git nicht bereinigt, also erledigt es das selbst. Bei ausgeschaltetem Schalter bleibt
  eine `#`-Zeile im Commit.
- **Zusammenfassung** (die Beschriftung zählt die übrigen der 72 Spalten und wie viele darüber hinausgehen) und eine
  mehrzeilige **Beschreibung** (`Enter` oder ein Klick öffnet den Editor, `Ctrl+S` übernimmt sie).
- **Vorlage speichern** schreibt die Vorlage nach `commit-template.txt` im Datenordner des Repositorys (siehe
  [`session.per_repo_state_dir`](config-toml.md#repos-session)) und setzt `commit.template` dieses Repositorys auf diese Datei, sodass auch `git commit`
  auf der Befehlszeile und andere Werkzeuge sie nutzen. Verweist `commit.template` schon auf eine andere Datei, zeigt die
  Seite deren Pfad, bearbeitet *diese Datei* und lässt die Einstellung in Ruhe.

### Repository-spezifisch: Konfliktvermeidung

`gitpoulpi ui show settings conflict-prevention`. Die Seite der proaktiven Konflikterkennung dieses Repositorys (siehe
[Merge-Konflikte lösen](merge-conflicts.md#konfliktvermeidung)):

- **Auf Konflikte mit dem Basis-Branch prüfen**: standardmäßig an. Wer das Häkchen entfernt, schaltet die
  Erkennung nur für dieses Repository aus; der globale Schalter ist **Proaktive Konflikterkennung aktivieren** auf der
  globalen Seite **Konfliktvermeidung**. Beide müssen an sein.
- **Basis-Branches aus**: woher die Basis-Branches dieses Repositorys kommen. **Standard** folgt dem globalen Standard
  (das integrierte `**` oder die Liste unter **Standard-Basis-Branches** in Einstellungen > Konfliktvermeidung); **Liste: <Name>**
  folgt einer Ihrer benannten Listen, sodass das Bearbeiten der Liste auch dieses Repository ändert; **Eigene Liste** ist eine Liste
  nur für dieses Repository (die Wahl beginnt mit einer Kopie der geltenden Muster). Eine Repository-Datei, die vor dieser Auswahl
  geschrieben wurde und eigene Muster enthält, gilt als **Eigene Liste**.
- **Basis-Branches** (ein Muster pro Zeile): bei **Eigene Liste** öffnet `Enter` oder ein Klick den Editor und `Ctrl+S` übernimmt
  sie; bei **Standard** oder **Liste** werden die geltenden Muster nur lesbar angezeigt. Die Mustertabelle darunter ist die
  Referenz:

  | Muster | Trifft zu auf |
  |---|---|
  | `origin/main` | nur diesen Branch |
  | `origin/**` | jeden Branch des Remotes `origin` |
  | `origin/feature/**` | die Branches von `origin`, die mit `feature/` beginnen |
  | `!origin/abc` | schließt diesen Branch aus |

  Ein lokaler Branch steht mit seinem bloßen Namen (`main`), ein Remote-Tracking-Branch mit seinem Remote davor
  (`origin/main`). `*` und `?` bleiben innerhalb eines Pfadsegments, `**` überschreitet sie. Leerzeilen und
  `#`-Kommentare werden ignoriert; eine Liste nur aus Ausschlüssen bedeutet „jeder Branch außer diesen“. Die Wahl wird in
  `repo-state.toml` gespeichert und beim Schließen der Einstellungen neu gelesen.
- **Als Liste speichern...**: Geben Sie einen Namen ein und drücken Sie `Enter`; die geltenden Muster werden zu einer benannten
  Liste (derselben, die Einstellungen > Konfliktvermeidung bearbeitet), und dieses Repository folgt ihr.
- **Auf Standard zurücksetzen** (fragt zuerst): verwirft die Wahl, die Liste und die eigenen Muster dieses Repositorys; es folgt
  wieder dem Standard.
- **Basis-Branches des Workflows verwenden** (erscheint, wenn für das Repository ein [Branching-Workflow](branching-workflows.md)
  mit Basis-Branches eingerichtet ist): füllt **Eigene Liste** mit diesen Basen, je als lokaler Branch und als Branch eines
  beliebigen Remotes (`main` und `*/main`). Es kopiert sie einmal; spätere Änderungen des Workflows verfolgt es nicht.


### Repository-spezifisch: KI

![Die KI-Seite des Repositorys: Repository-Anweisungen, mit Zu global hinzufügen oder Global ersetzen, und ein Profil und Anweisungen für jede Aktion](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/settings-repo-ai.png)

Das KI-Profil dieses Repositorys und die Anweisungen für jede Aktion sowie die
*Repository-Anweisungen*, die für jede Aktion in diesem Repository gelten. Leere
Felder nutzen die globalen KI-Einstellungen. Siehe
[KI-Unterstützung](ai.md#anweisungen). Ihr Block *Code-Review* wiederholt die
vier Zeilen des Review-Kontexts: Jede Auswahl beginnt auf *Global verwenden (Wert)* und zeigt den globalen Wert, und eine leere
**Zusätzliche Datei** zeigt die globale ausgegraut (und hat dieselbe Schaltfläche **Durchsuchen...**; die Auswahl beginnt an der
Repository-Wurzel, und eine Datei im Repository wird relativ dazu gespeichert); der Schalter **Keine zusätzliche Datei** schaltet die
globale zusätzliche Datei für dieses Repository ab, während ein leeres Feld ihr weiter folgt; **Auf global zurücksetzen** (sichtbar, sobald das Repository eigene Werte hat)
setzt alle zurück. Sie liegen in der `repo-state.toml` dieses Repositorys.

### Repository-spezifisch: Workflow

`gitpoulpi ui show settings workflow`. Der Branching-Workflow dieses Repositorys (Vorlage, Branch-Erkennung, Basis-Branch) hat eine eigene Anleitung: [Branching-Workflows](branching-workflows.md#einstellungen--workflow). Der Tab **Allgemein**
enthält, was keine Regel ist (Vorlage, Erkennung, Hooks, Issue-Flow, wo gespeichert wird); der Tab **Regeln** ist eine
[Liste](#listen) in Gruppen (**Basis-Branches**, **Topic-Typen**, **Abschlussregeln**); **+ Hinzufügen ▾** wählt die Art,
und Einträge wandern innerhalb ihrer Gruppe. Anders als die übrigen Seiten führt sie einen Entwurf (die Leiste steht auf beiden Tabs): Eine unten angeheftete Leiste
zeigt **● Ungespeichert** (oder **Keine Änderungen**) mit **In die gemeinsame Datei speichern**, **Nur für mich** und **Änderungen
verwerfen**, und wer die Einstellungen mit ungespeichertem Entwurf schließt, wird vorher gefragt.

## Dateien, Umgebungsvariablen und die CLI

- Die Einstellungsdateien sind `config.toml` (gemeinsame Einstellungen) und `tui.toml`
  (die Oberflächeneinstellungen der Terminal-UI) im Konfigurationsordner Ihres
  Betriebssystems. `gitpoulpi config path` gibt ihre Orte aus; `gitpoulpi config get <key>`
  sagt, in welcher Datei ein Schlüssel steht.
- Der Zustand pro Repository liegt in `.gitpoulpi/repo-state.toml` im Repository.
- `gitpoulpi config get <key>` und `gitpoulpi config set <key> <value>` lesen und
  schreiben jede Einstellung.
- Umgebungsvariablen und Kommandozeilenoptionen überstimmen die Datei.

Die [Konfigurationsreferenz](config-reference.md) nennt die Einzelheiten.
