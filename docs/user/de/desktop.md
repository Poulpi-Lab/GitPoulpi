[English](../desktop.md) · [Čeština](../cs/desktop.md) · **Deutsch** · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop ist GitPoulpi in einem eigenen nativen Fenster. Es ist kein
eigenes Produkt: Es hat dieselben Funktionen, dieselben Namen, dieselbe
Befehlspalette und dieselben Tastenkürzel wie die Terminal-UI und spricht mit
demselben Hintergrundprozess pro Sitzung. Eine Änderung im Desktop-Fenster, in
der Terminal-UI, in der CLI oder durch einen KI-Agenten (MCP) erscheint daher
sofort in den anderen.

Alles andere in dieser Dokumentation gilt auch für das Desktop-Fenster. Diese
Seite nennt nur, was ihm eigen ist: wie Sie es bekommen, wo seine Einstellungen
liegen, welche Desktop-Konventionen es hinzufügt und welche wenigen
Terminal-Funktionen es weglässt. Wo sich eine Geste oder ein Bildschirm
wirklich unterscheidet, tragen die anderen Seiten einen kurzen Hinweis
**Desktop**, der hierher verweist.

## Was es der Terminal-UI hinzufügt

![Das Desktop-Fenster mit einem Repository: die Refs-Seitenleiste, der Commit-Graph und die Arbeitsänderungen mit dem Commit-Formular](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/desktop-main.png)

Das Fenster behält das Layout der Terminal-UI (Tabs, Symbolleiste,
Refs-Seitenleiste, Log, rechter Bereich, Statuszeile) und jeden Befehl und
ergänzt die Konventionen einer Desktop-Anwendung:

- **Eine Menüleiste**: Datei, Bearbeiten, Ansicht, Repository, Branch, Git,
  Hosting, Werkzeuge und Hilfe. Jeder Eintrag ist ein Befehl der Palette, mit
  seinem Tastenkürzel rechts; die Befehle einer Gruppe liegen in einem
  Untermenü, das sich daneben öffnet. Ein Eintrag, der gerade nicht ausführbar
  ist, ist abgeblendet, und wenn der Zeiger darauf ruht, nennt er den Grund.
  Standardmäßig ist die Leiste ausgeblendet, bis Sie `Alt` oder `F10` drücken;
  `Alt` + der unterstrichene Buchstabe öffnet ein Menü direkt. **Einstellungen >
  Darstellung > Menüleiste** hält sie immer sichtbar oder zeigt sie nie. Die
  Spalte der Tastenkürzel zeigt nur Tastenkombinationen: Ein Befehl, der nur an
  einer Stelle erreichbar ist (eine Taste des Verwaltungs-Tabs, ein
  Doppelklick), zeigt dort keine, und wenn der Zeiger darauf ruht, nennt er die
  Stelle.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` und `Ctrl+0` (auch auf dem Ziffernblock)
  skalieren den Text des ganzen Fensters; das Menü Ansicht und die Palette
  haben dieselben Zeilen. **Einstellungen > Darstellung > Zoom (%)** stellt ihn
  zwischen 50 und 300 ein.
- **Die Maus überall**, mit den Zeigerformen des Systems: eine Hand über
  Bedienelementen, ein I-Balken überall, wo Ziehen Text markiert,
  Größenänderungszeiger auf Trennlinien und Spaltenrändern. Nichts hängt von
  der Unterstützung eines Terminals ab.
- **Drag & Drop**: Refs auf Refs, Dateien zwischen den Listen Unstaged und
  Staged, Zeilen des Rebase-Plans und der Listen in den Einstellungen,
  Board-Karten zwischen Spalten. Was Sie ziehen, folgt dem Zeiger als blasse
  Kopie seiner selbst: dieselbe Ref-Pille, Zeile, derselbe Tab oder Spaltenkopf.
- **Verschiebbare und größenveränderbare Dialoge**: Ziehen Sie einen Dialog an
  seiner Titelleiste, ändern Sie die Größe der größeren an jedem ihrer vier
  Ränder und vier Ecken, und ein Doppelklick auf die Titelleiste bringt einen
  Dialog auf seine eigene Größe und an seinen eigenen Platz zurück. Die
  Tastatur-Entsprechung ist dieselbe wie in der Terminal-UI (`Ctrl+N`, dann
  `m`). Siehe
  [Dialoge verschieben und in der Größe ändern](mouse-and-gestures.md#dialoge-verschieben-und-in-der-größe-ändern).
- **Textauswahl** mit der Maus im Diff, in der Commit-Nachricht der
  Commit-Details und im Editor, mit `Ctrl+C` (oder `y` im Diff) in die
  System-Zwischenablage kopiert.
- **Fensterknöpfe in der Titelleiste**: Minimieren, Maximieren und Schließen,
  und ein Knopf **Palette** direkt links von Globale Suche, der die
  Befehlspalette öffnet (`Ctrl+P`); die Tab-Zeile behält ihre Tab-Liste `…`,
  hat aber keinen Knopf `⌘`.
- **Eigene Schriften**: Die Oberflächen- und die Monospace-Schrift sind in das
  Programm eingebaut, sodass für die Symbole weder eine Nerd Font noch eine
  Emoji-Schrift nötig ist. Fünf Teile des Fensters (Oberfläche, Log,
  Seitenleiste, Details, Code) können je eine eigene Familie, Größe und Stärke
  haben.
- **Vom Fenster gezeichnete Bilder**: Der Commit-Graph, die Autoren-Avatare
  und die Bildansicht brauchen kein Terminal-Grafikprotokoll.

![Die mit F10 eingeblendete Menüleiste mit geöffnetem Git-Menü: jeder Eintrag mit seinem Tastenkürzel, die Einträge, die gerade nicht ausführbar sind, abgeblendet](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/desktop-menu-bar.png)

Das tastaturorientierte Design bleibt: `?` listet jede Taste auf, `Ctrl+P`
findet jeden Befehl, `Ctrl+,` öffnet die Einstellungen.

![Die Befehlspalette, gefiltert auf „stage“](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/desktop-palette.png)

## GitPoulpi Desktop beziehen

Jedes Release liefert GitPoulpi Desktop neben dem Terminal-Produkt aus, mit
derselben Version: ein Release-Archiv je System (Windows x86_64, Linux x86_64,
macOS auf Apple silicon und Intel), ein Windows-Installationsprogramm und ein
MSI, `install.sh --product desktop` für Linux und macOS sowie das Paket
`gitpoulpi-desktop` für Chocolatey, Scoop, apt und Homebrew (ein Cask),
`GitPoulpi.GitPoulpiDesktop` für winget und `gitpoulpi-desktop-bin` im AUR. Die
Tabelle und die Schritte stehen unter
[Installation](installation.md#gitpoulpi-desktop). Jeder dieser Wege installiert
das Fenster mit einer eigenen Kopie des Programms `gitpoulpi`, neben (nie über)
einer Terminal-Installation, und aktualisiert es wie das Terminal-Produkt über
seinen eigenen Kanal (siehe [Updates](updates.md)).

Sie brauchen, was die Terminal-UI braucht (ein System-`git` 2.34 oder neuer,
siehe [Voraussetzungen](installation.md#voraussetzungen)), außer dem Terminal
und der Nerd Font.

### Von crates.io

Mit einer aktuellen stabilen Rust-Toolchain:

```
cargo install --locked gitpoulpi-desktop
```

Damit wird das Programm `gitpoulpi-desktop` in den `bin`-Ordner von Cargo
kompiliert. Es braucht nichts daneben: Das Fenster startet seinen
Hintergrundprozess selbst. Die Starter für die Terminal-UI in seinen
Einstellungen suchen `gitpoulpi` im selben Ordner; `cargo install --locked
gitpoulpi-cli` legt es dort ab. Unter Linux braucht der Build die
Entwicklungsdateien von xcb und xkbcommon (Debian und Ubuntu: `libxcb1-dev
libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
libfontconfig-dev`). Zum Aktualisieren führen Sie denselben Befehl erneut aus;
das Update-Fenster zeigt ihn an, sobald ein neues Release erscheint.

### Aus dem Quellcode bauen

Außerdem brauchen Sie eine aktuelle stabile Rust-Toolchain. Dann, in einem
Klon des Repositorys:

```
cd desktop
cargo build --release
```

Das Programm ist `desktop/target/release/gitpoulpi-desktop` (`.exe` unter
Windows). Im Wurzelverzeichnis des Klons macht `./build-desktop.sh` (Windows:
`build-desktop`) dasselbe und zeigt seine Größe an; `build-desktop-opti` und
`build-desktop-custom` erstellen den optimierten und den eigenen Build (siehe
[Eigene Builds](custom-builds.md#das-desktop-fenster)).
Der erste Build kompiliert das Toolkit der grafischen Oberfläche und dauert
einige Minuten. Der Desktop-Code hat einen eigenen Cargo-Workspace in
`desktop/` und gehört daher nicht zum Build des Wurzelordners. Ein aus dem
Quellcode gebautes Programm aktualisiert sich nicht selbst (siehe
[Updates](updates.md)).

## Erster Start

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (oder `--repo PATH`, die Schreibweise der Terminal-UI) ist ein
  Repository oder ein Ordner darin; ohne Angabe der aktuelle Ordner. Welcher
  Tab sich öffnet, folgt denselben Regeln wie in der Terminal-UI (die
  Einstellungen **Start-Tab** unter
  [Einstellungen > Allgemein](settings.md#allgemein)).
- Ein Fenster: Wird der Desktop erneut gestartet, während eines seiner Fenster
  offen ist (aus einem Terminal, über einen Befehlsalias oder eine
  Verknüpfung), öffnet er den Ordner als Tab dieses Fensters, zeigt den Tab,
  wenn der Ordner schon offen ist, holt das Fenster nach vorn und beendet sich.
  Ein Start über eine Verknüpfung oder aus einem Ordner außerhalb jedes
  Repositorys holt nur das Fenster nach vorn. **Vorhandenes Fenster
  wiederverwenden** (Einstellungen > Starter,
  [`ui.reuse_window`](desktop-toml.md#ui-in-desktoptoml), standardmäßig an)
  schaltet das ab: Jeder Start öffnet dann ein eigenes Fenster.
- `-a`, `--add [PATH]` öffnet PATH (Standard: der aktuelle Ordner) als Tab des
  offenen Fensters, auch wenn **Vorhandenes Fenster wiederverwenden** aus ist;
  ist kein Fenster offen, startet es eines mit diesem Ordner. `--no-raise`
  lässt das Fenster, wo es ist, `--new-window` öffnet einmalig ein eigenes
  Fenster.
- `-s`, `--session NAME` tritt einer anderen benannten Sitzung bei, wie
  `--session` bei der CLI (siehe die [CLI-Referenz](cli-reference.md)); mit
  einer der Optionen oben wird nur ein Fenster dieser Sitzung verwendet.
- `--theme`, `--lane-theme` und `--lang` überschreiben das Design, die
  Farbpalette des Graphen und die Sprache nur für diesen Lauf. `-h` zeigt die
  Optionen, `-V` die Version; eine unbekannte Option wird mit der Liste
  abgelehnt.
- `--shortcut install|remove [launcher|desktop|startmenu]` erstellt oder
  entfernt die Verknüpfung des Fensters, genau wie **Einstellungen > Starter**,
  und endet, ohne ein Fenster zu öffnen. Die Installationsprogramme nutzen es;
  `launcher` (der Standard) ist das Anwendungsmenü, das Startmenü oder
  Programme.
- Unter macOS zählt das Öffnen des Bundles `GitPoulpi Desktop.app` aus dem
  Finder oder dem Dock als Start über eine Verknüpfung (`--launcher`).

Unter Windows kommt das Fenster nach vorn. Unter Linux bittet es die
Desktop-Umgebung, es nach vorn zu holen; je nach Desktop kommt es nach vorn
oder wird nur als Aufmerksamkeit anfordernd markiert. Es werden nur
Desktop-Fenster verwendet: Eine offene Terminal-UI bekommt den Tab nie.

Das Desktop-Fenster braucht kein anderes GitPoulpi-Programm: Es startet den
Hintergrundprozess der Sitzung selbst, wenn keiner läuft. Desktop und
Terminal-UI sind zwei getrennte Programme mit jeweils eigenen
Hintergrundprozessen, sodass keines das andere findet, nach vorn holt oder
beendet, selbst wenn beide aus einer Installation oder einem Quellcode-Checkout
stammen. Eine `gitpoulpi`-CLI oder ein KI-Agent, der aus dem Desktop-Fenster
gestartet wird (ein Terminal oder ein Agent, den es öffnet), tritt der Sitzung
des Desktops bei, sodass das, was der Agent tut, im Fenster erscheint; anderswo
gestartet, arbeiten sie mit den Sitzungen der Terminal-UI.

## Der Starter-Eintrag

**Einstellungen > Starter** funktioniert wie in der Terminal-UI (siehe
[Einstellungen](settings.md#starter)), mit einem Unterschied: Die aus dem
Desktop-Fenster erstellten Verknüpfungen starten das Desktop-Fenster.
**Starter: Verknüpfung erstellen** und **Starter: Desktop-Verknüpfung
erstellen** schreiben den eigenen Eintrag des Desktop-Programms namens
`GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` für einen Build aus einem
Quellcode-Klon, mit einer Nummer dahinter, wenn eine andere Installation den
Namen schon trägt; die Zeile **Startername** unter **Einstellungen > Starter**
benennt ihn um) in den App-Starter oder das Startmenü und auf den Desktop. Der
Eintrag führt `gitpoulpi-desktop --launcher` direkt aus, ohne Terminal, daher
gilt **Start-Tab über den Starter** für ihn. Seine Dateien haben eigene Namen,
die Verknüpfungen der Terminal-UI werden also nie angetastet. Unter Linux trägt
der Eintrag die Fensterklasse (`gitpoulpi-desktop`), sodass ein Dock das
Fenster darunter gruppiert. Wie der Eintrag der Terminal-UI folgt er bei jedem
Start von selbst einem verschobenen Programm oder einer neuen Oktopus-Farbe.
Das Desktop-Programm hat seine eigene Oktopus-Farbe: Die Zeile
**Oktopus-Farbe** seiner Einstellungen und sein Fenster „Über GitPoulpi“ legen
sie fest (`desktop_logo_color`), und weder die Farbe der Terminal-UI noch die
des Desktop-Programms ändert je die andere.

Die Befehlsaliase, der PATH-Eintrag und das Dateimanager-Menü
**In GitPoulpi öffnen** gehören der Installation und starten die Terminal-UI,
genau wie aus den Einstellungen der Terminal-UI.

## Einstellungen: eine gemeinsame Datei, eine Datei pro Oberfläche

Das Desktop-Fenster öffnet denselben Einstellungsbildschirm wie die
Terminal-UI (dieselben Seiten, Namen, Suche und Palettenzeilen) und schreibt in
drei Dateien desselben Konfigurationsordners:

| Datei | Enthält | Geschrieben von |
|---|---|---|
| `config.toml` | Alles Gemeinsame: Repositorys, Konten und Integrationen, Git-Verhalten, KI, MCP, Updates, Installationen, externe Werkzeuge. | Beiden Oberflächen, der CLI. |
| `tui.toml` | Die Oberflächeneinstellungen der Terminal-UI und ihre `[keybindings]`. | Nur der Terminal-UI. |
| [`desktop.toml`](desktop-toml.md) | Die Oberflächeneinstellungen des Desktop-Fensters und seine `[keybindings]`. | Nur dem Desktop-Fenster. |

Eine Oberflächeneinstellung (Sprache, Design, Graphfarben, Layout, Spalten,
Diff- und Bildanzeige, Datumsangaben, Tastenbelegung...) hat daher **einen Wert
pro Oberfläche**: Wenn Sie das Design im Desktop-Fenster ändern, ändert sich das
der Terminal-UI nicht, und umgekehrt. Die Zuordnung jedes Schlüssels steht in
`KEY_HOME` in `crates/gitpoulpi-config/src/split.rs`.

- **Ein erster Start verwendet die eingebauten Standardwerte.** Die
  `desktop.toml` wird nicht aus der `tui.toml` kopiert: Ohne die Datei startet
  das Fenster mit der Sprache **Auto** und dem Design **System**
  (`DesktopUiConfig::default()` in
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, das jeden gemeinsamen
  Standardwert aus `UiConfig::default()` in
  `crates/gitpoulpi-config/src/schema/ui.rs` übernimmt). Ein Standardwert
  weicht von dem der Terminal-UI ab: **Autoren-Avatare**
  ([`ui.avatars`](desktop-toml.md#ui-in-desktoptoml)) ist **Graph** (in der
  Terminal-UI aus). Ein ausdrücklicher Wert in der Datei hat Vorrang.
- **Terminal (16 Farben) bleibt in der Terminal-UI.** Dieses Design
  (`terminal`) nutzt nur die eigenen 16 Farben des Terminals und ist in einem
  Fenster nicht lesbar: Das Desktop-Fenster listet es nicht auf, und
  `gitpoulpi config set desktop.ui.theme terminal` lehnt es ab. Eine
  `desktop.toml` oder ein `--theme`, die es noch nennen, erhalten das
  Standard-Design **System**; die Datei bleibt, wie sie ist.
- **Änderungen von anderer Stelle gelten innerhalb einer Sekunde**: aus einem
  Texteditor, der CLI oder einem anderen Fenster.
- **In der CLI** heißen die Desktop-Schlüssel `desktop.ui.<schlüssel>`:
  `gitpoulpi config set desktop.ui.theme nord` schreibt die `desktop.toml`, und
  `gitpoulpi config path` gibt ihren Pfad als `desktop_file` aus. Die Variable
  `GITPOULPI_DESKTOP_UI_<KEY>` überschreibt einen Schlüssel für einen Lauf, wie
  `GITPOULPI_UI_<KEY>` für die Terminal-UI.
- **Tastenbelegung**: **Einstellungen > Tastatur & Maus** bearbeitet die
  Tabelle [`[keybindings]`](desktop-toml.md#keybindings) der `desktop.toml`,
  mit derselben Syntax und denselben Regeln wie die der Terminal-UI (siehe
  [Tastenkürzel](keybindings.md#neu-belegen)).
- `GITPOULPI_CONFIG_DIR` richtet das Fenster auf einen anderen
  Konfigurationsordner, wie bei jedem GitPoulpi-Programm.

### Einstellungen, die nur das Desktop-Fenster hat

- **Menüleiste** (Einstellungen > Darstellung): Immer sichtbar, Beim Drücken von
  Alt (Standard: ausgeblendet bis `Alt` oder `F10`) oder Nie (die Befehlspalette
  erreicht weiterhin jeden Befehl). Schlüssel:
  [`ui.menu_bar`](desktop-toml.md#menüleiste-und-zoom).
- **Zoom (%)** (Einstellungen > Darstellung): der Zoom des ganzen Fensters,
  von 50 bis 300. Schlüssel:
  [`ui.zoom_percent`](desktop-toml.md#menüleiste-und-zoom).
- **Schriften** (Einstellungen > Darstellung): eine Familie, eine Größe und eine
  Stärke für jeden der Teile Oberfläche, Log, Seitenleiste, Details und Code.
  Schlüssel: [`ui.font_<area>_*`](desktop-toml.md#schriften).
- **Chinesischer, japanischer und koreanischer Text**: In diesen drei Sprachen
  zeichnet das Fenster die Zeichen und ihre Satzzeichen mit einer einzigen
  Schrift der richtigen Region, der ersten installierten unter den üblichen des
  Systems (zum Beispiel Microsoft YaHei, PingFang SC oder Noto Sans CJK SC für
  Chinesisch). Eine unter **Schriften** gewählte Schrift hat immer Vorrang. Für
  jede dieser Sprachen bietet GitPoulpi außerdem eine Schrift an, die sie
  zuverlässig darstellt: Noto Sans SC (8 MB), Noto Sans JP (5 MB) oder Noto
  Sans KR (5 MB), von `raw.githubusercontent.com` (Projekt Noto CJK, SIL Open
  Font License). Sie ist optional. Ein Streifen über dem Log bietet sie ein
  einziges Mal an, als Empfehlung, wenn keine passende Schrift installiert ist;
  ohne Ihren Klick wird nichts heruntergeladen, und **Nein danke** wird
  gemerkt. **Details...** öffnet die ganze Erklärung in den Einstellungen. Nach
  dem Herunterladen kommt sie vor den Schriften des Systems. Nur GitPoulpi
  verwendet sie: Sie wird nicht im System installiert. Unter Windows und macOS
  zeichnet sie auch die lateinischen Buchstaben der Oberfläche, Code behält die
  Schriften des Systems. Unter **Einstellungen > Darstellung > Schriften** und
  in den Zeilen `Schriften:` der Befehlspalette lässt sich die Schrift später
  herunterladen oder entfernen. Die Datei wird vor der Verwendung geprüft und
  liegt mit ihrer Lizenz in `~/.local/share/gitpoulpi/fonts` (Linux),
  `%APPDATA%\GitPoulpi\data\fonts` (Windows) oder `~/Library/Application
  Support/GitPoulpi/fonts` (macOS). Auf einem Computer ohne Netz legen Sie
  dieselbe Datei aus der [Version Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF)
  unter ihrem eigenen Namen (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf`
  oder `NotoSansKR-Regular.otf`) selbst dort ab und starten das Fenster neu.
- **Zeilenabstand** und **Größe der Graph-Kreise** (Einstellungen > Verlauf &
  Graph): der Raum zwischen zwei Log-Zeilen und die Größe der Kreise des
  Graphen. Schlüssel:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#log-darstellung).
- **Darstellung der Merge-Commits** (Einstellungen > Verlauf & Graph): wie der
  Graph einen Merge-Commit zeichnet: Punkt mit Ring (ein kleiner Punkt mit einem
  Ring darum), Gefüllter Punkt (Standard, ein Punkt in der Farbe seiner Linie,
  etwas größer als die kleinen Kreise) oder Avatar (das Bild des Autors wie bei
  den anderen Commits, nur wenn **Autoren-Avatare** auf graph oder Graph und Autor steht; sonst der
  gefüllte Punkt). Die anderen Commits folgen dem nicht: Ob sie das Bild ihres
  Autors zeigen, entscheidet allein **Autoren-Avatare**. Schlüssel:
  [`ui.log_node_style`](desktop-toml.md#log-darstellung).
- **Darstellung der Commits** (Einstellungen > Verlauf & Graph): wie der Graph
  einen Commit ohne Avatar zeichnet, also alle Commits außer den Merge-Commits,
  solange **Autoren-Avatare** weder auf graph noch auf Graph und Autor steht:
  Ring (Standard, ein kleiner hohler Ring), Gefüllter Punkt (ein kleiner Punkt
  in der Farbe seiner Linie, so breit wie der Ring) oder Punkt mit Ring (ein
  kleiner Punkt mit einem Ring darum). Steht **Autoren-Avatare** auf graph oder
  Graph und Autor, zeigen die Commits stattdessen das Bild ihres Autors;
  Merge-Commits richten sich nach **Darstellung der Merge-Commits**. Schlüssel:
  [`ui.log_commit_style`](desktop-toml.md#log-darstellung).

![Einstellungen > Darstellung im Desktop-Fenster, mit den Zeilen Menüleiste und Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/desktop-settings.png)

Das Fenster merkt sich außerdem in `[ui]` der `desktop.toml`, was Sie durch
Ziehen einstellen: die
[Fenstergröße und -position, ob es maximiert ist und ob die Refs-Seitenleiste und der rechte Bereich angezeigt werden und wie breit sie sind](desktop-toml.md#fenster-und-bereiche),
die
[Breiten der Log-Spalten und die Commit-Spalte neben einem Diff](desktop-toml.md#log-spalten-und-commit-spalte).
Die Breiten der Log-Spalten lassen sich auch
[pro Repository](desktop-toml.md#repospath) speichern. Ein Wert außerhalb des
zulässigen Bereichs wird in seinen Bereich zurückgeholt. Jeder Schlüssel, sein
Standardwert und sein Bereich: [Referenz der `desktop.toml`](desktop-toml.md).

### Einstellungen, die das Desktop-Fenster nicht zeigt

Diese Einstellungen gibt es nur wegen der Eigenheiten eines Terminals, daher
lassen die Desktop-Einstellungen sie weg (`offered_to()` in
`crates/gitpoulpi-app/src/settings/rows.rs`, aus `TERMINAL_ONLY_SETTINGS` in
`crates/gitpoulpi-app/src/surface.rs` und den nur in `tui.toml` vorkommenden
Schlüsseln von `KEY_HOME`). [Einstellungen](settings.md) kennzeichnet jede von
ihnen mit *(nur Terminal-UI)*.

| Seite | Einstellungen |
|---|---|
| Starter | Terminal für Verknüpfungen, Per Doppelklick in diesem Terminal neu öffnen |
| Agenten & MCP | Fenster für Agenten öffnen, Startbefehl (custom) |
| Darstellung | Textcursor, Farbtiefe |
| Verlauf & Graph | Graph-Darstellung, Bildprotokoll, Spaltengröße ändern |
| Diff & Editor | Breite der Blame-Annotationen, Merge-Editor: nebeneinander ab (Spalten) |
| Öffnen in | Dem Ordner des aktiven Tabs folgen |
| Bilder | Ohne Bildprotokoll |
| Tastatur & Maus | Kitty-Tastaturprotokoll, Maus aktiviert, Zeilen pro Mausrad-Raste |

**Spaltengröße ändern** legt nur fest, wie eine Spaltengrenze gegriffen wird.
Auch das Desktop-Fenster ändert die Spalten des Logs, des Radars und der
Commit-Spalte per Ziehen, immer mit dem Griff **line**.

Da jede Zeile des Tabs **Allgemein** von **Tastatur & Maus** eine
Terminal-Einstellung ist, zeigt das Desktop-Fenster diesen Tab nicht an: Die
Seite öffnet sich direkt auf ihrer **Tastenbelegung**. Das gilt für jeden Tab
der Einstellungen ohne Zeilen.

## Was in der Terminal-UI bleibt

Einige Befehle ergeben nur in einem Terminal Sinn und fehlen im
Desktop-Fenster, in seinen Menüs und in seiner Palette:

- **Einen Bereich seitlich scrollen** (`Alt+Left` / `Alt+Right` in der
  Refs-Seitenleiste, den Commit-Details, den geänderten Dateien und den
  Arbeitsänderungen, sowie **Ansicht: Bereich nach links/rechts scrollen**):
  Desktop-Bereiche kürzen lange Namen mit Auslassungspunkten und werden
  stattdessen durch Ziehen ihrer Trennlinie in der Größe verändert.
- **Tab: Beenden und cd hierher** und **Dem Ordner des aktiven Tabs folgen**:
  Sie lassen Ihre Shell im Ordner des Repositorys, wenn GitPoulpi beendet wird,
  und ein Desktop-Fenster hat keine Shell um sich herum. Siehe
  [Dem Ordner des aktiven Tabs folgen](following-the-tab-folder.md).
- Die oben aufgeführten Terminal-Einstellungen (Farbtiefe, Tastaturprotokoll,
  Maus-Reporting, Bildprotokolle und der Textersatz für Bilder, Form des
  Textcursors, das Terminal, das der Starter öffnet).

Alles andere, vom Stagen einzelner Zeilen über die Werkbank zum Umschreiben
des Verlaufs, den Merge-Editor, Reviews und das Radar bis zur KI-Hilfe, gibt
es in beiden.

Eine Ablehnung, die stattdessen Aktionen vorschlägt (siehe [Vorgeschlagene
Aktionen statt
Ablehnungen](log-and-history.md#vorgeschlagene-aktionen-statt-ablehnungen)),
öffnet ihr Menü an der Schaltfläche **Push**, wie in der Terminal-UI. *Hier
einen Branch erstellen...* und *Anderen Namen wählen...* fragen den Namen in
einem kleinen Dialog ab.

![Der Diff einer nicht gestagten Datei, mit den Schaltflächen Hunk stagen und Hunk verwerfen](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/de/desktop-diff.png)

## Abweichende Gesten

Die Mausregeln aus [Maus und Gesten](mouse-and-gestures.md) gelten, mit diesen
Unterschieden:

- **Auswahllisten in den Einstellungen wählen mit einem einzigen Klick**: Ein
  Klick auf einen Eintrag wählt ihn und schließt die Liste, auch in
  Auswahllisten mit Suchfeld.
- **Der Zeiger ändert immer seine Form**: Es ist keine Terminal-Unterstützung
  nötig (die Zeigerformen der Terminal-UI hängen vom Terminal ab, siehe
  [Form des Mauszeigers](mouse-and-gestures.md#form-des-mauszeigers)).
- **Kopieren geht direkt in die System-Zwischenablage**; die
  Zwischenablage-Sequenz des Terminals (OSC 52) und ihre Grenzen über SSH
  gelten nicht.
- **Lange Namen werden gekürzt, nicht gescrollt**: Wo die Terminal-UI einen
  Bereich seitlich scrollt, ziehen Sie die Trennlinie des Bereichs, um mehr zu
  sehen.
- **Tippen läuft über die Texteingabe des Systems**, sodass Tottasten und die
  Komposition von Eingabemethoden im Editor funktionieren.
- **`Alt` und `F10`** zeigen die Menüleiste, solange sie ausgeblendet ist. Ein
  kurzer Druck auf `Alt` gibt der Leiste die Tastatur: Die Pfeiltasten bewegen
  sich darin, `Down` oder `Enter` öffnet ein Menü, und `Esc` oder ein Klick
  woanders blendet sie wieder aus. Steht die Menüleiste auf Nie, bewirken sie
  nichts.

## Entwickler

Wie das Desktop-Fenster gebaut, gestartet und getestet wird, steht in
[`desktop/README.md`](../../../desktop/README.md); die Designentscheidung ist
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
