[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · **Deutsch** · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Referenz der `desktop.toml`

Jeder Schlüssel der `desktop.toml`, sein Standardwert und was er bewirkt: die Oberflächeneinstellungen von [GitPoulpi Desktop](desktop.md). Wo die Datei liegt und wie ein Wert gewählt wird: [Konfigurationsreferenz](config-reference.md). Die gemeinsamen Einstellungen stehen in [`config.toml`](config-toml.md); die Terminal-UI hat ihre eigene Kopie der Oberflächeneinstellungen in [`tui.toml`](tui-toml.md).

Nur das Desktop-Fenster schreibt diese Datei. Ohne sie startet das Fenster mit den eingebauten Standardwerten: Die Datei wird nie aus der `tui.toml` kopiert. In der CLI heißen die Schlüssel `desktop.ui.<schlüssel>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` gibt die Datei als `desktop_file` aus, und die Variable `GITPOULPI_DESKTOP_UI_<SCHLÜSSEL>` überschreibt einen Schlüssel für einen Start. Eine Änderung von außen (ein Texteditor, die CLI) gilt innerhalb einer Sekunde.

In den Tabellen bedeutet **Neustart**, dass der Wert beim Start gelesen wird; alles andere
gilt sofort (oder bei der nächsten Aktualisierung, dem nächsten Fetch oder dem Schließen der
Einstellungen).

## `[ui]` in `desktop.toml`

Diese Schlüssel haben dieselben Namen, Werte und Bedeutungen wie in der `tui.toml` und dieselben Standardwerte, außer `ui.avatars`. Jede Oberfläche behält ihren eigenen Wert.

**Log und Graph**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.theme` | `"system"` | Das Farbdesign: ein eingebauter Slug (`gitpoulpi theme list` listet alle), der Slug einer Datei in `<config>/themes/` oder `system` (GitPoulpi Dark oder Light, je nach Erscheinungsbild des Systems, live nachgeführt). Das Design **Terminal (16 Farben)** (`terminal`) der Terminal-UI wird nicht angeboten: Eine Datei, die es nennt, erhält `system`. Siehe [Designs](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Spurpalette: `theme` (dem Design folgen) oder ein beliebiger Name einer Spurpalette. |
| `ui.graph_lane_background` | `"off"` | `off` oder `row_tint` (ein schwaches Band in der Spurfarbe hinter dem Graphen, plus ein Balken an seinem Rand). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (nur mit `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` und `right` zeichnen eine Spalte. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: wo die Schaltflächen entlang der Symbolleiste sitzen. |
| `ui.toolbar_pr_pinned` | `true` | Die Pull-Request-Schaltfläche ist am Ende der Symbolleiste fixiert; `false` lässt sie mit den anderen Schaltflächen fließen. |
| `ui.statusbar_position` | `"bottom"` | `top` (über den Repository-Tabs) oder `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` oder `left` (eine Spalte am linken Rand). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: Ein Dialog, den Sie verschoben oder in der Größe geändert haben, behält seinen Platz bis GitPoulpi schließt (Standard), auf dem Datenträger für den nächsten Start oder gar nicht. |
| `ui.graph_show_stashes` | `true` | Eine Zeile pro Stash im Log. |
| `ui.ref_connector` | `true` | Eine dünne Linie von einer Ref-Pille zu ihrem Commit. |
| `ui.ref_tree` | `true` | Branches und Tags an `/` in Ordnern in der Refs-Seitenleiste gruppieren. |
| `ui.tree_folders_first` | `true` | In der Baumansicht der Dateibereiche listet ein Ordner seine Unterordner vor seinen Dateien auf; `false` behält die einfache Pfadreihenfolge. |
| `ui.graph_ghost_ref` | `true` | Die Ref-Spalte des Logs zeigt eine blasse Pille mit dem Branch, zu dem ein überfahrener Commit gehört, wenn der Commit keine eigene Ref hat. |
| `ui.reveal_on_ref_click` | `true` | Ein einfacher Klick auf eine Ref im Refs-Bereich scrollt das Log zu ihrem Commit und lässt die Zeile aufblinken; die Auswahl bleibt unverändert. |
| `ui.log_wip_counts_in_message` | `true` | WIP-Änderungszähler in der WIP-Nachricht, solange die Spalte Änder. ausgeblendet ist. |
| `ui.log_columns_layout` | `"fit"` | `fit`: Jede sichtbare Spalte passt in den Bereich, und nur `message` ist flexibel. `scroll`: Die Spalten behalten ihre Breite, und die Tabelle scrollt seitlich, wenn sie breiter als der Bereich ist. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | leer | Die angezeigten Log-Spalten (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) und ihre Reihenfolge, geschrieben, wenn Sie eine Spalte ausblenden oder ziehen. `message` lässt sich nicht ausblenden. Ihre Breiten stehen in [`ui.column_widths_px`](#log-spalten-und-commit-spalte). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | leer | Die Teile der [Commit-Spalte](interface-tour.md#die-commit-spalte) neben einem Diff, getrennt von denen des Logs: die angezeigten Teile nach Namen (leer sind es Spuren, Nachricht, Autor und Datum) und ihre Reihenfolge. `message` lässt sich nicht ausblenden. Ihre Breiten stehen in [`ui.commit_column_widths_px`](#log-spalten-und-commit-spalte). |
| `ui.sidebar_sections_hidden` | leer | Die Abschnitte des linken Bereichs, die Sie ausgeblendet haben (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). Der Standard für ein Repository ohne eigene Wahl. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (jedes Repository behält seine eigene Wahl) oder `global` (jedes Repository zeigt `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | Die Sprache der Oberfläche: `auto` (die Systemsprache, sonst Englisch), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Live.** `GITPOULPI_LANG` und `--lang` überschreiben sie. |
| `ui.translate_git_terms` | `false` | `true`: das Git-Vokabular der gewählten Sprache statt der englischen Wörter. **Live.** |
| `ui.git_terms_english` | `false` | Nur ja, ko und zh-CN: die englischen Git-Wörter statt ihrer Transkription. Ohne Wirkung, solange `ui.translate_git_terms` `true` ist. **Live.** |

**Avatare** (sie einzuschalten sendet einen SHA-256-Hash der Autoren-E-Mails an
Gravatar und fragt Ihr verbundenes GitHub/GitLab-Konto)

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (im Commit-Kreis des Graphen; bei Merge-Commits auch mit `ui.log_node_style = "avatar"`), `author` (in der Spalte Autor), `both` (beides: Commit-Kreis und Spalte Autor), `off`. Der Standard des Desktops ist `graph`, der der Terminal-UI `off`. Das alte `ui.show_avatars` (`true`) gilt als `author`, solange `ui.avatars` fehlt. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (lokal erzeugt) oder `initials`. |
| `ui.author_tooltip_avatar` | `false` | Der Tooltip des Autors einer Log-Zeile zeigt den Avatar des Autors neben Name und Adresse. Aus: nur Name und Adresse. Einstellungen > Darstellung > **Avatar im Autoren-Tooltip anzeigen**. |

**Anzeige von Diff und Editor**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` oder `split`. |
| `ui.diff_hunks_only` | `true` | `false` zeigt die ganze Datei mit den Änderungen an Ort und Stelle. |
| `ui.diff_whitespace_glyphs` | `false` | WS: zeichnet ein Leerzeichen als `·`, einen Tabulator als `→` und das Zeilenende als `¬`, in einer gedämpften Farbe. Eine Kopie liefert immer den echten Text. |
| `ui.diff_ignore_whitespace` | `false` | Leerraum ignorieren (das Menü `...` der Diff-Leiste, `Shift+S`): Änderungen, die sich nur im Leerraum unterscheiden, erscheinen als unveränderte Zeilen. Das alte `ui.diff_show_whitespace` mit `false` wird hier als `true` gelesen, solange dieser Schlüssel fehlt; der alte Schlüssel wird nie neu geschrieben und schaltet nie die Symbole ein. |
| `ui.diff_word_wrap` | `false` | Lange Diff-Zeilen umbrechen. |
| `ui.diff_intraline` | `true` | Die geänderten Wörter einer geänderten Zeile mit kräftigerem Hintergrund hervorheben. |
| `ui.minimap` | `false` | Eine Minimap neben der Bildlaufleiste von Diff und Editor. |
| `ui.input_color` | `"theme"` | Hintergrund der Textfelder: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Die Farbe für `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Der KI-Commit-Composer öffnet sich mit den Dateien jedes Vorschlags `expanded` oder `collapsed`. |
| `ui.blame_side` | `"right"` | Auf welcher Seite der Blame-Ansicht die Annotationsspalte steht: `right` oder `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (Pull Request auf GitHub, Merge Request auf GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Blendet den Chip der Symbolleiste mit dem letzten Request des ausgecheckten Branches aus, sobald dieser geschlossen oder gemergt ist; stattdessen erscheint der blasse Chip „+ PR“. |

Die Diff-Umschalter, die Sie in einem Diff ändern, werden hier sofort gespeichert.

**Datumsangaben**: `ui.date_format` (`"YYYY-MM-DD"`, die Datumsspalte von Blame / Dateiverlauf),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, die Spalte Datum des Logs) und
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, die Commit-Details). Die Platzhalter
sind die der [`tui.toml`](tui-toml.md#ui-in-tuitoml). `ui.date_locale` (`"system"`, der
Standard, oder `"english"`) hält Monats- und Wochentagsnamen auf Englisch, unabhängig
von der Sprache.

**Agenten und Fenster**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Das Fenster akzeptiert `ui show` / `ui propose` von Agenten. Siehe [MCP und Agenten](mcp-and-agents.md#dem-benutzer-dinge-zeigen). |
| `ui.reuse_window` | `true` | **Vorhandenes Fenster wiederverwenden** (Einstellungen > Starter). Wird der Desktop erneut gestartet, während eines seiner Fenster offen ist, öffnet er den Ordner als Tab dieses Fensters und holt das Fenster nach vorn. Aus: Jeder Start öffnet ein neues Fenster. `gitpoulpi-desktop --add` verwendet immer das offene Fenster. |

**Bilder**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.image_view` | `true` | Eine Binärdatei, die ein Bild ist, in der Diff-Ansicht und der Dateiansicht als Bild zeigen. |
| `ui.image_view_max_mib` | `32` | Größere Bilder (MiB, 1 bis 1024) werden nicht dekodiert; stattdessen erscheint eine Infokarte. |
| `ui.image_view_max_unit` | `"auto"` | Die Einheit, in der die Einstellungen das Limit zeigen: `mib`, `gib` oder `auto`. Nur Anzeige. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoomstufe, ab der Vergrößern quadratische Pixel statt Glättung zeigt: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Die Vorher- und Nachher-Bereiche teilen sich Zoom und Scrollposition. |

**Erhalten, aber vom Desktop-Fenster nicht gelesen**: `ui.graph_colorization` (beim
Laden akzeptiert, nichts liest sie) und `ui.tab_dir_follow` (dem Ordner des Tabs zu
folgen braucht eine Shell um GitPoulpi herum, die ein Desktop-Fenster nicht hat).

## Schlüssel nur für den Desktop

Diese `[ui]`-Schlüssel gibt es nur in der `desktop.toml`. Größen und Positionen sind in
logischen Pixeln angegeben (sie skalieren mit dem Zoom). Ein Wert außerhalb seines
Bereichs in der Datei wird beim Lesen in den Bereich zurückgeholt; `gitpoulpi config set desktop.ui.<schlüssel>`
lehnt ihn dagegen ab.

### Menüleiste und Zoom

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: immer sichtbar. `auto`: ausgeblendet, bis `Alt` oder `F10` gedrückt wird (ein kurzer Druck auf `Alt` zeigt sie mit der Tastatur darauf). `never`: nie angezeigt, `Alt` und `F10` bewirken nichts, die Befehlspalette erreicht weiterhin jeden Befehl. Einstellungen > Darstellung > **Menüleiste**. |
| `ui.zoom_percent` | `100` | Der Zoom des ganzen Fensters (Skalierung der Oberfläche und Schriftgröße), 50 bis 300. `Ctrl+Plus`, `Ctrl+Minus` und `Ctrl+0` ändern ihn. Einstellungen > Darstellung > **Zoom (%)**. |

### Schriften

Fünf Teile des Fensters haben eine eigene Schrift, jeder mit drei Schlüsseln:
`ui.font_<area>_family`, `ui.font_<area>_size` und `ui.font_<area>_weight`,
wobei `<area>` eines der Wörter unten ist. Sie stehen unter Einstellungen >
Darstellung, unter **Schriften**, und wirken sofort. Ein fehlender Schlüssel ist
der Standard. Ein Wert, der sich nicht lesen lässt (eine Stärke, die keines der
fünf Wörter ist, eine Größe, die keine Zahl ist oder außerhalb ihres Bereichs
liegt, eine leere oder mehrzeilige Familie), ist ebenfalls der Standard, ohne
den Rest der Datei anzutasten; `gitpoulpi config set` lehnt ihn ab. Eine
Familie, die auf diesem Computer nicht installiert ist, wird in der eingebauten
Schrift gezeichnet.

| Bereich | Was er umfasst | Standardgröße | Größen |
|---|---|---|---|
| `ui` | Die Symbolleiste, Menüs, Tabs, Dialoge, Einstellungen und die Statuszeile: der Grundtext des Fensters, nach dem sich kleinere Beschriftungen richten | `16` | 12 bis 22 |
| `log` | Die Zeilen des Logs (Nachricht, Autor, Datum, SHA) und seine Spaltenköpfe | `13` | 10 bis 18 |
| `sidebar` | Der Refs-Bereich und die Listen des rechten Bereichs (ihr Grundtext) | `16` | 12 bis 22 |
| `details` | Die Details und die Nachricht des ausgewählten Commits (der Text der Nachricht) | `13` | 10 bis 20 |
| `code` | Diffs, Dateiansichten, der Editor und der Merge-Editor (Monospace; die Zeilen wachsen mit dem Text) | `12` | 9 bis 24 |

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Eine auf diesem Computer installierte Schriftfamilie; leer ist die eingebaute Schrift (Adwaita Sans, JetBrains Mono für `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | siehe oben | Die Größe in logischen Pixeln bei 100 % Zoom (der Zoom skaliert sie). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` oder `bold`. Text, der aus einem Grund fett ist (eine Überschrift, der ausgecheckte Branch), bleibt fett. |

### Log-Darstellung

Unter Einstellungen > Verlauf & Graph; sie wirken sofort. Ein Wert, der sich
nicht lesen lässt, ist der Standard.

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | Der Raum zwischen zwei Log-Zeilen: `compact` (22-px-Zeilen), `comfortable` (4 px mehr) oder `spacious` (8 px mehr). Text, Spuren und Kreise des Graphen und die Ref-Verbinder bleiben zentriert. Einstellungen > Verlauf & Graph > **Zeilenabstand**. |
| `ui.log_node_size` | `"normal"` | Die Größe der Kreise des Graphen und der Avatare darin: `small`, `normal` oder `large`. Ein Kreis wächst nie über seine Zeile hinaus: Ein großer bekommt seine volle Größe bei einem großzügigeren Abstand. Einstellungen > Verlauf & Graph > **Größe der Graph-Kreise**. |
| `ui.log_node_style` | `"dot"` | Wie der Graph einen Merge-Commit zeichnet: `ringed` (ein kleiner Punkt mit einem Ring darum), `dot` (ein Punkt in der Farbe seiner Linie, etwas größer als die kleinen Kreise) oder `avatar` (das Bild des Autors wie bei den anderen Commits, nur solange `ui.avatars` `graph` oder `both` ist; sonst `dot`). Die anderen Commits folgen dem nicht: Ob sie ein Bild zeigen, entscheidet allein `ui.avatars`. Die früheren Werte werden weiter gelesen: `dots` und `large_dots` als `dot`, `avatars` als `avatar`. Einstellungen > Verlauf & Graph > **Darstellung der Merge-Commits**. |
| `ui.log_commit_style` | `"ring"` | Wie der Graph einen Commit ohne Avatar zeichnet, also alle Commits außer den Merge-Commits, solange `ui.avatars` weder `graph` noch `both` ist: `ring` (ein kleiner hohler Ring), `dot` (ein kleiner Punkt in der Farbe seiner Linie, so breit wie der Ring) oder `ringed` (ein kleiner Punkt mit einem Ring darum). Mit `ui.avatars = "graph"` oder `"both"` zeigen die Commits stattdessen das Bild ihres Autors; die Merge-Commits richten sich nach `ui.log_node_style`. Einstellungen > Verlauf & Graph > **Darstellung der Commits**. |

### Fenster und Bereiche

Geschrieben, wenn Sie das Fenster verschieben, in der Größe ändern oder maximieren oder eine Trennlinie ziehen.

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | Die Fenstergröße, von 900 x 560 bis 16000 x 16000. **Neustart.** |
| `ui.window_x`, `ui.window_y` | fehlt | Die obere linke Ecke des Fensters, -32000 bis 32000. Fehlt sie, platziert der Fenstermanager das Fenster. **Neustart.** |
| `ui.window_maximized` | `false` | Das Fenster öffnet sich maximiert. **Neustart.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Ob die Refs-Seitenleiste und der rechte Bereich angezeigt werden. |
| `ui.left_pane_width` | `260` | Die Breite der Refs-Seitenleiste, 180 bis 520. |
| `ui.right_pane_width` | `380` | Die Breite des rechten Bereichs, 280 bis 760. |

### Log-Spalten und Commit-Spalte

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Die Spalte Ref des Logs, 64 bis 420. |
| `ui.column_widths_px.graph_w` | `180` | Die Spalte Graph, 48 bis 700. |
| `ui.column_widths_px.author_w` | `130` | Die Spalte Autor, 72 bis 400. |
| `ui.column_widths_px.date_w` | `132` | Die Spalte Datum, 124 bis 240. |
| `ui.column_widths_px.sha_w` | `72` | Die Spalte SHA, 72 bis 160. |
| `ui.column_widths_px.message_w` | fehlt | Die Spalte Nachricht im Log-Layout `scroll`, 80 bis 4000, sobald sie dort gezogen oder angepasst wurde; fehlt sie, nimmt sie, was die anderen übrig lassen. Das Layout `fit` ignoriert sie. |
| `ui.commit_column` | `"auto"` | Die Commit-Spalte neben einer Diff-, Datei- oder Blame-Ansicht: `auto` (angezeigt, wenn das Fenster breit genug ist), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Welche Liste sie zeigt: `file` (die Commits der geöffneten Datei) oder `all` (alle Commits, mit dem Graphen). |
| `ui.commit_column_widths_px` | leer | Die gezogenen Breiten der Teile der Commit-Spalte, nach Namen (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), 24 bis 800; ein fehlender Teil ist automatisch, ein unbekannter Name wird verworfen. |

Die Spalte Nachricht nimmt, was die anderen übrig lassen, außer im Layout
`scroll`, sobald sie dort eine Größe hat. `ui.column_widths_px` enthält die
Breiten für ein Repository, das keine eigenen hat (siehe unten).

## `[repos."<path>"]`

Was sich das Fenster pro Repository merkt, unter dem Pfad des Repositorys:
`column_widths_px` (dieselben fünf Schlüssel wie [`ui.column_widths_px`](#log-spalten-und-commit-spalte),
mit denselben Grenzen), die eigenen Log-Spaltenbreiten des Repositorys. Ohne sie nutzt
das Repository `ui.column_widths_px`. Über `gitpoulpi config get|set` nicht erreichbar.

## `[keybindings]`

Die eigenen Tastenkürzel des Desktop-Fensters; Einstellungen > Tastatur & Maus (der Tab
**Tastenbelegung**) bearbeitet sie. Syntax und Regeln sind die der `tui.toml`:
`[keybindings.<Kontext>] <Aktion> = "<Tastenfolge>"`, eine Liste für Alternativen,
`[]` hebt die Belegung auf, und das Entfernen einer Zeile stellt die Standardwerte wieder her.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Kontexte, Aktions-IDs, Standardwerte und Konflikte: [Tastenkürzel](keybindings.md#neu-belegen).
