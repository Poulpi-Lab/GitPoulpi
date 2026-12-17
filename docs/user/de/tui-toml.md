[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · **Deutsch** · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Referenz der `tui.toml`

Jeder Schlüssel der `tui.toml`, sein Standardwert und was er bewirkt: die Oberflächeneinstellungen der Terminal-UI. Wo die Datei liegt, wie sie entsteht und wie ein Wert gewählt wird: [Konfigurationsreferenz](config-reference.md). Die gemeinsamen Einstellungen stehen in [`config.toml`](config-toml.md).

In den Tabellen bedeutet **Neustart**, dass der Wert beim Start gelesen wird; alles andere
gilt sofort (oder bei der nächsten Aktualisierung, dem nächsten Fetch oder dem Schließen der
Einstellungen).

## `[ui]` in `tui.toml`

**Log und Graph**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (ein Bild, wo das Terminal eines zeichnen kann, sonst Zeichen), `image`, `text`. **Neustart.** |
| `ui.image_protocol` | `"auto"` | Wie Bilder (Graph, Avatare) zum Terminal gelangen: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = Kitty-Protokoll in kitty, Ghostty, iTerm2 ab 3.7.7 und einem herdr mit `kitty_graphics = true`; das iTerm2-Protokoll in WezTerm und Rio (Transparenz wird eingeblendet), älteren iTerm2-Versionen und mintty (deckender Hintergrund); Sixel (die Graph-Spalte und Avatare) in Windows Terminal, foot, Tabby, Konsole, mlterm, in tmux, wenn das Terminal dahinter Sixel kann, und in jedem Terminal, dessen Start-Antworten Sixel nennen (ein xterm, gestartet mit `-ti vt340`, ein VS-Code-Terminal mit eingeschalteten Bildern); Zeichen in zellij, screen und unbekannten Terminals. In tmux brauchen Kitty-Bilder hier `kitty` plus `allow-passthrough on` ([Multiplexer](multiplexers.md)). Wo die Pseudokonsole des Terminals Bilder verwirft oder falsch platziert (WezTerm 20240203, Rio und mintty unter Windows), nutzen Sie `ui.graph_renderer = "text"` ([Ein Terminal wählen](terminals.md#windows)). **Neustart.** |
| `ui.theme` | `"system"` | Das Farbdesign: ein eingebauter Slug (`gitpoulpi theme list` listet alle), der Slug einer Datei in `<config>/themes/` oder `system` (folgt dem hellen oder dunklen Hintergrund des Terminals, beim Start erkannt; der alte Wert `default` bedeutet dasselbe). `config set` lehnt unbekannte Namen ab. Siehe [Designs](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Spurpalette: `theme` (dem Design folgen) oder ein beliebiger Name einer Spurpalette: `gitpoulpi`, `light`, `material`, `serie` und die Paletten der anderen Designs. |
| `ui.graph_lane_background` | `"off"` | `off` oder `row_tint` (ein schwaches Band in der Spurfarbe hinter dem Graphen, plus ein Balken an seinem Rand). **App: Zeilenfärbung des Graphen umschalten** (`Ctrl+N Shift+Y`) schaltet es um; **App: Farbschema des Graphen wechseln...** (`Ctrl+N Shift+T`) wählt `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (nur mit `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` und `right` zeichnen eine Spalte; ein Fenster unter 80 Spalten fällt auf `bottom` zurück. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: ob ein Dialog, den Sie verschoben oder in der Größe geändert haben (Titelleiste oder Ränder ziehen, oder `Ctrl+N m`), seinen Platz behält. Eine Einstellung für jeden Dialog (jeder behält darunter seine eigene Position und Größe): bis GitPoulpi geschlossen wird (Standard), auf dem Datenträger für den nächsten Start (alle Dialoge in der einen `dialog_geometry.txt` im Datenordner) oder gar nicht (jeder Dialog öffnet sich an Standardposition und in Standardgröße). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: wo die Schaltflächen entlang der Leiste sitzen (links, Mitte, rechts einer Zeile; oben, Mitte, unten einer Spalte). |
| `ui.toolbar_pr_pinned` | `true` | Die Pull-Request-Schaltfläche ist am Ende der Symbolleiste fixiert; `false` lässt sie mit den anderen Schaltflächen fließen. |
| `ui.statusbar_position` | `"bottom"` | `top` (über den Repository-Tabs) oder `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (die letzte Zeile des Fensters, unter der Statuszeile) oder `left` (eine Spalte am linken Rand; unter 80 Spalten bleibt sie oben). |
| `ui.graph_show_stashes` | `true` | Eine Zeile pro Stash im Log. |
| `ui.ref_connector` | `true` | Eine dünne Linie von einer Ref-Pille zu ihrem Commit. |
| `ui.column_resize` | `"line"` | Wie eine Spaltengrenze im Log, im Radar und in der Commit-Spalte der Diff-, Datei- und Blame-Ansichten gegriffen wird. `line`: Jede Grenze ist eine einzellige Lücke mit einer kleinen Markierung in der Kopfzeile; solange der Zeiger auf der Grenze steht, in der Kopfzeile oder irgendwo in der Tabelle, wird über die volle Höhe eine dünne Akzentlinie gezeichnet, und ein Ziehen von jeder Stelle daran ändert die Größe. `header`: keine Lücke und keine Markierung; das erste Zeichen der Kopfzelle nach der Grenze leuchtet auf, und ein Ziehen von dort ändert die Größe (nur in der Kopfzeile). Die Tasten zum Einstellen und die Paletteneinträge sind in beiden Modi gleich. |
| `ui.ref_tree` | `true` | Branches und Tags an `/` in Ordnern in der Refs-Seitenleiste gruppieren (`y` schaltet es um). |
| `ui.tree_folders_first` | `true` | In der Baumansicht der Dateibereiche (Änderungen, Details, Vergleich) listet ein Ordner seine Unterordner vor seinen Dateien auf; `false` behält die einfache Pfadreihenfolge. Die flache Liste bleibt unverändert (Einstellungen > Verlauf & Graph). |
| `ui.graph_ghost_ref` | `true` | Die Ref-Spalte des Logs zeigt eine blasse Pille mit dem Namen des Branches (sonst Remote-Branch), zu dem ein überfahrener Commit gehört, wenn der Commit keine eigene Ref hat und die Spalte Platz hat; nie ein Tag. Ein gelöschter Branch wird aus dem Betreff des Merge-Commits abgeleitet, der ihn zusammengeführt hat, und durchgestrichen gezeichnet. Fährt man über die Pille, erscheint ihre Art. |
| `ui.reveal_on_ref_click` | `true` | Ein einfacher Klick auf eine Ref (Branch, Tag, Remote-Branch, Stash) im Refs-Bereich scrollt das Log zu ihrem Commit und lässt die Zeile aufblinken; die Commit-Auswahl bleibt unverändert. |
| `ui.log_wip_counts_in_message` | `true` | WIP-Änderungszähler in der WIP-Nachricht, solange die Spalte Änder. ausgeblendet ist. |
| `ui.log_columns_layout` | `"fit"` | Wie das Log seine Spalten anordnet. `fit`: Jede sichtbare Spalte passt genau in den Bereich, und nur `message` ist flexibel; ist der Bereich schmal, weichen ganze Spalten. `scroll`: Die Spalten behalten ihre Breiten (`message` auch), nichts weicht, und die Tabelle scrollt seitlich, wenn sie breiter als der Bereich ist. |
| `ui.log_column_widths_scroll` | leer | Veraltet: Die Spaltenbreiten des Logs gelten jetzt je Repository, in dessen `repo-state.toml` (`[log_columns]`, Maps `fit` und `scroll`, Name -> Zellen; `scroll` darf `message` enthalten, `fit` nie). Ein Repository ohne gespeicherte Breiten nutzt das veraltete `ui.log_column_widths` / `ui.log_column_widths_scroll`, falls vorhanden, sonst wird es beim ersten Öffnen an seinen Inhalt angepasst. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | leer | Die angezeigten Log-Spalten (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) und ihre Reihenfolge, geschrieben, wenn Sie eine Spalte ausblenden oder ziehen; für alle Repositories gemeinsam. `message` lässt sich nicht ausblenden. `ui.log_column_widths` ist veraltet (siehe oben). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | leer | Die Teile der [Commit-Spalte](interface-tour.md#die-commit-spalte) neben einem Diff, für sich und getrennt von denen des Logs: die angezeigten Teile nach Namen (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; leer bedeutet Spuren, Nachricht, Autor und Datum), ihre Reihenfolge von links nach rechts mit denselben Namen (leer ist die eben genannte Reihenfolge; ein ausgelassener Name folgt in dieser Reihenfolge) und die gezogenen Breiten in Zellen je Teil (ein ausgelassener Teil ist automatisch), geschrieben, wenn Sie die Teile wählen, verschieben oder ihre Größe ändern. `message` lässt sich nicht ausblenden. Eine Sitzungsdatei, die vor diesen Schlüsseln geschrieben wurde, wird einmal in sie eingelesen. |
| `ui.sidebar_sections_hidden` | leer | Die ausgeblendeten Abschnitte der linken Seitenleiste (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), geschrieben über das Rechtsklickmenü der Leiste oder die Palette. Mindestens ein vorhandener Abschnitt bleibt immer sichtbar. Das ist der Standard: Jedes Repository kann eigene Abschnitte ausblenden (in seiner Statusdatei gespeichert), und dieser Schlüssel gilt für ein Repository ohne eigene Wahl; *Für alle Repositories verwenden* schreibt ihn. |
| `ui.sidebar_sections_scope` | `"repository"` | Wessen Auswahl die Abschnitte der linken Seitenleiste sind: `repository` (jedes Repository behält seine eigene, `ui.sidebar_sections_hidden` ist der Standard) oder `global` (jedes Repository zeigt `ui.sidebar_sections_hidden`, und eine Änderung wird dort geschrieben). Beim Umschalten geht keine der beiden Auswahlen verloren: Die Auswahlen der einzelnen Repositories bleiben in ihren Statusdateien, solange `global` aktiv ist. Einstellungen: *Abschnitte der Seitenleiste*. |
| `ui.language` | `"auto"` | Die Sprache der Oberfläche: `auto` (das System-Locale, sonst Englisch), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Live.** `GITPOULPI_LANG` überschreibt sie. Eine Sprache, die nicht in diesem Build ist, zeigt Englisch. **App: Sprache wechseln...** (`Ctrl+N l`) setzt sie ebenfalls, mit Live-Vorschau. Die Ausgabe von CLI und MCP bleibt Englisch. |
| `ui.translate_git_terms` | `false` | `false`: Commit, Push, Pull, Stash, Tag... bleiben in jeder Sprache Englisch. `true`: das Git-Vokabular der gewählten Sprache (Französisch „remiser“, „étiquette“, „valider“...). **Live.** |
| `ui.git_terms_english` | `false` | Nur ja, ko und zh-CN: zeigt die englischen Git-Wörter (stage, unstage, staged, unstaged...) statt ihrer Umschrift. Ohne Wirkung, solange `ui.translate_git_terms` `true` ist. **Live.** |
| `ui.mouse_enabled` | `true` | `false` überlässt die Maus (und die Textauswahl) dem Terminal. **Neustart.** |
| `ui.mouse_scroll_lines` | `3` | Log-Zeilen pro Mausrad-Raste, 1 bis 20. **Neustart.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` fragt das Terminal nach dem Kitty-Tastaturprotokoll (damit `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` ankommen; nur Unix, tmux antwortet nie: siehe [Multiplexer](multiplexers.md#tmux)); `off` fragt nie. **Neustart.** |

**Avatare** (standardmäßig aus; sie einzuschalten sendet einen SHA-256-Hash der
Autoren-E-Mails an Gravatar und fragt Ihr verbundenes GitHub/GitLab-Konto)

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (im Commit-Kreis des Bildgraphen), `author` (in der Spalte Autor), `both` (beides: Commit-Kreis und Spalte Autor), `off`. Das alte `ui.show_avatars` (`true`) wird weiterhin als `author` gelesen, solange `ui.avatars` fehlt. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (lokal erzeugt) oder `initials`. Auf einem Terminal ohne Bildprotokoll wird immer das Initialen-Abzeichen verwendet. |
| `ui.author_tooltip_avatar` | `false` | `true` zeigt den Avatar des Autors im Tooltip der Autor-Zelle des Logs (und des Bilds im Graphen), neben Name und E-Mail; wo das Terminal keine Bilder zeichnen kann, stattdessen den Avatar-Ersatz. Ohne Wirkung, solange `ui.avatars` auf `off` steht. |

**Anzeige von Diff und Editor**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` oder `split` (`m` in einem Diff). |
| `ui.diff_hunks_only` | `true` | `false` zeigt die ganze Datei mit den Änderungen an Ort und Stelle (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): zeichnet ein Leerzeichen als `·`, einen Tabulator als `→` und das Zeilenende als `¬`, in einer gedämpften Farbe, auf den Zeilen des Diffs und der Dateiansicht. Eine Kopie liefert immer den echten Text. |
| `ui.diff_ignore_whitespace` | `false` | Leerraum ignorieren (das Menü `⋯` der Diff-Leiste, `Shift+S`): Eine entfernte Zeile und die hinzugefügte Zeile, zu der sie wurde, die ohne ihren Leerraum gleich sind, erscheinen als eine einzige unveränderte Zeile, und ein Hunk ohne andere Änderung verschwindet. Aus: Änderungen nur am Leerraum werden gezeigt. |
| `ui.diff_word_wrap` | `false` | Lange Diff-Zeilen umbrechen (`w`; Einstellungen > Diff & Editor). |
| `ui.diff_intraline` | `true` | Die geänderten Wörter einer geänderten Zeile mit einem stärkeren Hintergrund hervorheben (Palette `Diff: Hervorhebung geänderter Wörter umschalten`; Einstellungen > Diff & Editor). |
| `ui.minimap` | `false` | Eine Minimap neben der Bildlaufleiste von Diff und Editor (`M`). |
| `ui.text_cursor` | `"terminal"` | Wo der Cursor eines fokussierten Textfelds angezeigt wird: `terminal` setzt dort den eigenen Cursor des Terminals (einen blinkenden Balken, sodass die Cursor-Einstellungen des Terminals und das Kandidatenfenster einer Eingabemethode ihm folgen; ausgeblendet, wenn kein Feld die Tastatur hat, und beim Beenden auf Ihren eigenen Cursorstil zurückgesetzt), `drawn` zeichnet GitPoulpis eigenes Cursor-Zeichen und hält den Terminal-Cursor ausgeblendet. Live. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` oder `16`: mit wie vielen Farben gezeichnet wird. `auto` ist Truecolor, außer auf Apple Terminal (256), der Linux-Konsole (16) und `*-256color`-Terminals ohne `COLORTERM` (256). Live. Siehe [Designs](themes.md). |
| `ui.input_color` | `"theme"` | Hintergrund von Textfeldern: `theme` (der des Designs), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Die Farbe `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Der KI-Commit-Composer öffnet mit den Dateien jedes Vorschlags `expanded` oder `collapsed`. |
| `ui.blame_side` | `"right"` | Auf welcher Seite der Blame-Ansicht die Annotationsspalte (Avatar, Autor, Alter, Zusammenfassung) sitzt: `right` (Standard) oder `left`. |
| `ui.blame_width` | `46` | Breite der Blame-Annotationsspalte in Zellen (24 bis 90). Ziehen Sie ihren Rand oder drücken Sie in der Ansicht `<` / `>`; die neue Breite wird hier gespeichert. |
| `ui.pr_terminology` | `"auto"` | `auto` (Pull Request bei GitHub, Merge Request bei GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Blendet den Symbolleisten-Chip des jüngsten Pull oder Merge Requests des ausgecheckten Branches aus, sobald er geschlossen oder gemergt ist; stattdessen erscheint der blasse Chip „+ PR“ (einen neuen starten), als hätte der Branch keinen. `false`: Der Chip zeigt immer den jüngsten Request, egal in welchem Zustand. |

Die Diff-Schalter, die Sie in einem Diff ändern, werden hier sofort gespeichert und von
jedem danach geöffneten Diff verwendet.

**Datumsformate**: `ui.date_format` (`"YYYY-MM-DD"`, die Datumsspalte Blame / Dateiverlauf),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, die Spalte Datum des Logs) und
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, die Commit-Details, der Tooltip des
Datums und *Kopieren > Datum*). Platzhalter: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (Wochentag, voll / abgekürzt) `HH` `mm` `ss`; alles andere wird unverändert
kopiert. Monats- und Wochentagsnamen folgen `ui.language`, und ein nach einer Tageszahl
geschriebener Monat steht im Genitiv, wo die Sprache einen hat (Russisch, Ukrainisch,
Polnisch, Tschechisch). Eine Folge `D MMMM YYYY` wird auf Japanisch, Chinesisch und
Koreanisch mit dem Jahr zuerst geschrieben (`2024年3月5日`). `ui.date_locale` (`"system"`,
der Standard, oder `"english"`) hält die Namen unabhängig von der Sprache auf Englisch.

**Agenten, Terminals und der Tab-Ordner**

| Schlüssel | Standard | Werte und Wirkung |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Das Fenster akzeptiert überhaupt `ui show` / `ui propose` von Agenten (Einstellungen > Agenten & MCP > *KI-Agenten die Ansicht steuern lassen*). Aus: Kein Agent erreicht es. Siehe [MCP und Agenten](mcp-and-agents.md#dem-benutzer-dinge-zeigen). |
| `ui.launch` | `"off"` | Ob ein Agent ein GitPoulpi-Fenster öffnen darf, wenn keines offen ist: `off`, eine Voreinstellung (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) oder `custom`. |
| `ui.launch_command` | `""` | Die Vorlage `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. In Argumente zerlegt, keine Shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (die Tab-Leiste bietet *Beenden & cd hierher* an) oder `auto` (jedes Beenden ändert den Ordner der Shell, und ein neuer Tab führt den Standardeintrag von *Öffnen in* aus). Siehe [Dem Ordner des Tabs folgen](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | Das Terminal, in dem die Desktop-Verknüpfungen (Einstellungen > Starter) und der Neustart unter Windows GitPoulpi starten. `auto` wählt unter dem Installierten (Windows: Windows Terminal, sonst WezTerm, Alacritty, die einfache Konsole; Linux: `xdg-terminal-exec`, sonst das erste gefundene Terminal; macOS: iTerm2, Ghostty, WezTerm oder kitty, falls installiert, sonst Terminal), `default` ist das des Betriebssystems, oder eine Terminal-ID wie `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Nur Windows: Wird die exe per Doppelklick in einer eigenen Konsole gestartet, öffnet GitPoulpi sich in `ui.launch_terminal` neu und beendet sich. Ein Terminal, das die exe direkt startet (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`), ist ebenfalls eine eigene Konsole, aber kein klassisches Konsolenfenster: dort wird nie neu gestartet. Aus: Es bleibt in dieser Konsole. |
| `ui.reuse_window` | `true` | Ein Klick auf eine GitPoulpi-Verknüpfung (`gitpoulpi launch`) zeigt das Fenster eines bereits geöffneten GitPoulpi, statt ein weiteres zu starten. Aus: Jeder Klick startet ein neues Fenster. |

### Bilder

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `ui.image_view` | `true` | Eine Binärdatei, die ein Bild ist (PNG, JPEG, GIF, WebP, BMP, ...), in der Diff-Ansicht und der Dateiansicht als Bild anzeigen. Aus: der einfache Binärhinweis. |
| `ui.image_view_max_mib` | `32` | Größere Bilder (in MiB) werden nicht dekodiert; stattdessen erscheint eine Infokarte. |
| `ui.image_view_max_unit` | `"auto"` | Die Einheit, in der Einstellungen die Grenze zeigt: `mib`, `gib` (1024 MiB) oder `auto`. Nur Anzeige: Die Grenze ist immer `image_view_max_mib` MiB, 1 bis 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | Auf einem Terminal ohne Bildprotokoll: `halfblock` (farbige Halbblock-Zeichen) oder `card` (nur Infokarte). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom, ab dem das Vergrößern eckige Pixel zeigt statt zu glätten: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Die Vorher- und Nachher-Bereiche teilen sich einen Zoom und eine Scroll-Position. |

**Noch nicht genutzt** (akzeptiert, gespeichert, aber nichts liest sie):
`ui.graph_colorization` (aus den Einstellungen entfernt; beim
Laden weiterhin akzeptiert), `ui.date_word_format` (aus den Einstellungen entfernt; beim
Laden weiterhin akzeptiert). Das alte
`ui.diff_view_mode` wird einmal als `diff_layout` / `diff_hunks_only` gelesen.
Das alte `ui.diff_show_whitespace` (das „Änderungen nur am Leerraum zeigen“
bedeutete) wird als `diff_ignore_whitespace = true` gelesen, wenn es `false` ist
und die Datei `diff_ignore_whitespace` nicht selbst setzt; es schaltet nie die
Symbole ein und wird nie neu geschrieben. Seine Umgebungsvariable
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE` wird ebenso gelesen.

## `[merge]`

Datei: `tui.toml`.

Der Editor für Merge-Konflikte ([Merge-Konflikte lösen](merge-conflicts.md)). Einstellungen > Diff & Editor zeigt ihn.

| Schlüssel | Standard | Bedeutung |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | Die Breite des Bereichs des Editors in Spalten, ab der A und B nebeneinander gezeigt werden (lange Zeilen scrollen seitwärts: Shift+Mausrad, Shift+Pfeile). Schmaler zeigt er jeweils eine Seite hinter Tabs. `40` ist der niedrigste Wert, `0` heißt immer nebeneinander (der Hinweis unter 40 Spalten bleibt). Der Editor blendet die Bereiche Refs und Status aus, solange er offen ist, sein Bereich ist also meist das ganze Fenster. |

## `[keybindings]`

Datei: `tui.toml`.

Belegt die Tastenkürzel der TUI neu; Einstellungen > Tastatur & Maus bearbeitet sie.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # default Ctrl+G
nav_prefix = "Alt+n"             # default Ctrl+N
settings   = ["Ctrl+,", "F2"]    # a list = alternatives
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # the key pressed after the git prefix
stage_file = "z"
```

`[keybindings.<Kontext>] <Aktion> = "<Tastenfolge>"`; ein Wert ersetzt die Standards dieser
Aktion, das Entfernen der Zeile stellt sie wieder her. Tastenfolgen: `Ctrl+Shift+N`,
`Alt+n`, `F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Ein fehlerhafter Eintrag
blockiert nie etwas: Die TUI ignoriert ihn, behält den Standard und sagt das in der
Statuszeile.
`[keybindings.sequence]` bindet Ihre [`[[sequences]]`](config-toml.md#sequences) per ID.
Kontexte, Aktions-IDs, Standards und die Konfliktregeln:
[Tastenkürzel](keybindings.md).
