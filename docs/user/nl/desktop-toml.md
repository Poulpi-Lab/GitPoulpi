[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · **Nederlands** · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Naslag van `desktop.toml`

Elke sleutel van `desktop.toml`, zijn standaardwaarde en wat hij doet: de interface-instellingen van [GitPoulpi Desktop](desktop.md). Waar het bestand staat en hoe een waarde wordt gekozen: [Configuratienaslag](config-reference.md). De gemeenschappelijke instellingen staan in [`config.toml`](config-toml.md); de terminal-UI houdt een eigen kopie van de interface-instellingen bij in [`tui.toml`](tui-toml.md).

Alleen het desktopvenster schrijft dit bestand. Zonder het bestand start het venster met de ingebouwde standaardwaarden: het wordt nooit uit `tui.toml` gekopieerd. Vanuit de CLI heten de sleutels `desktop.ui.<sleutel>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` toont het bestand als `desktop_file`, en de variabele `GITPOULPI_DESKTOP_UI_<SLEUTEL>` overschrijft een sleutel voor één keer starten. Een wijziging van buitenaf (een teksteditor, de CLI) geldt binnen een seconde.

In de tabellen betekent **Herstart** dat de waarde bij het opstarten wordt gelezen; al het
andere geldt meteen (of bij de volgende vernieuwing, fetch of het sluiten van Instellingen).

## `[ui]` in `desktop.toml`

Deze sleutels hebben dezelfde namen, waarden en betekenis als in `tui.toml`, en dezelfde standaardwaarden behalve `ui.avatars`. Elke interface houdt een eigen waarde bij.

**Log en grafiek**

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.theme` | `"system"` | Het kleurthema: een ingebouwde slug (`gitpoulpi theme list` toont ze allemaal), de slug van een bestand in `<config>/themes/`, of `system` (GitPoulpi Dark of Light volgens de weergave van het systeem, live gevolgd). Het thema **Terminal (16 kleuren)** (`terminal`) van de terminal-UI wordt niet aangeboden: een bestand dat het noemt krijgt `system`. Zie [Thema's](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Baanpalet: `theme` (het thema volgen) of de naam van een willekeurig baanpalet. |
| `ui.graph_lane_background` | `"off"` | `off` of `row_tint` (een vage band in de baankleur achter de grafiek, plus een balk aan de rand). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (alleen met `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` en `right` tekenen een kolom. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: waar de knoppen langs de werkbalk staan. |
| `ui.toolbar_pr_pinned` | `true` | De pull-requestknop staat vast aan het uiteinde van de werkbalk; `false` laat hem meelopen met de andere knoppen. |
| `ui.statusbar_position` | `"bottom"` | `top` (boven de repositorytabbladen) of `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` of `left` (een kolom aan de linkerrand). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: een dialoog die je hebt verplaatst of waarvan je de grootte hebt veranderd, houdt zijn plek tot GitPoulpi sluit (standaard), op schijf voor de volgende start, of helemaal niet. |
| `ui.graph_show_stashes` | `true` | Een rij per stash in de Log. |
| `ui.ref_connector` | `true` | Een dunne lijn van een ref-label naar zijn commit. |
| `ui.ref_tree` | `true` | Groepeert branches en tags op `/` in mappen in de Refs-zijbalk. |
| `ui.tree_folders_first` | `true` | In de boomweergave van de bestandspanelen toont een map eerst zijn submappen en dan zijn bestanden; `false` houdt de gewone padvolgorde aan. |
| `ui.graph_ghost_ref` | `true` | De Ref-kolom van de Log toont een vaag label met de branch waartoe een commit onder de aanwijzer behoort, als die commit geen eigen ref heeft. |
| `ui.reveal_on_ref_click` | `true` | Eén klik op een ref in het Refs-paneel scrolt de Log naar zijn commit en laat de rij oplichten; de selectie verschuift niet. |
| `ui.log_wip_counts_in_message` | `true` | WIP-wijzigingstellers in het WIP-bericht zolang de kolom Wijzigingen verborgen is. |
| `ui.log_columns_layout` | `"fit"` | `fit`: elke zichtbare kolom past in het paneel en alleen `message` past zich aan. `scroll`: kolommen houden hun breedte en de tabel scrolt zijwaarts als hij breder is dan het paneel. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | leeg | De getoonde Log-kolommen (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) en hun volgorde, geschreven als je een kolom verbergt of versleept. `message` kan niet verborgen worden. Hun breedtes staan in [`ui.column_widths_px`](#log-kolommen-en-commit-kolom). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | leeg | De delen van de [commit-kolom](interface-tour.md#de-commit-kolom) naast een diff, los van die van de Log: de getoonde delen op naam (leeg: banen, bericht, auteur en datum) en hun volgorde. `message` kan niet verborgen worden. Hun breedtes staan in [`ui.commit_column_widths_px`](#log-kolommen-en-commit-kolom). |
| `ui.sidebar_sections_hidden` | leeg | De secties van het linkerpaneel die je hebt verborgen (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). De standaard voor een repository zonder eigen keuze. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (elke repository houdt een eigen keuze) of `global` (elke repository toont `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | De taal van de interface: `auto` (de systeemtaal, anders Engels), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Live.** `GITPOULPI_LANG` en `--lang` gaan voor. |
| `ui.translate_git_terms` | `false` | `true`: de git-woordenschat van de gekozen taal in plaats van de Engelse woorden. **Live.** |
| `ui.git_terms_english` | `false` | Alleen ja, ko en zh-CN: de Engelse git-woorden in plaats van hun transcriptie. Geen effect zolang `ui.translate_git_terms` `true` is. **Live.** |

**Avatars** (ze aanzetten stuurt een SHA-256-hash van de e-mailadressen van auteurs naar
Gravatar en raadpleegt je gekoppelde GitHub-/GitLab-account)

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (in de commit-cirkel van de grafiek; ook bij merge-commits met `ui.log_node_style = "avatar"`), `author` (in de kolom Auteur), `both` (beide: de commit-cirkel en de kolom Auteur), `off`. De standaard van de desktop is `graph`; die van de terminal-UI is `off`. De oude `ui.show_avatars` (`true`) geldt als `author` zolang `ui.avatars` ontbreekt. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (lokaal gegenereerd) of `initials`. |
| `ui.author_tooltip_avatar` | `false` | De tooltip van de auteur van een Log-rij toont de avatar van de auteur naast naam en adres. Uit: alleen naam en adres. Instellingen > Weergave > **Avatar tonen in de tooltip van de auteur**. |

**Weergave van diff en editor**

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` of `split`. |
| `ui.diff_hunks_only` | `true` | `false` toont het hele bestand met de wijzigingen op hun plaats. |
| `ui.diff_whitespace_glyphs` | `false` | WS: tekent een spatie als `·`, een tab als `→` en het regeleinde als `¬`, in een gedempte kleur. Een kopie geeft altijd de echte tekst. |
| `ui.diff_ignore_whitespace` | `false` | Witruimte negeren (het menu `...` van de diffbalk, `Shift+S`): wijzigingen die alleen in witruimte verschillen, worden als ongewijzigde regels getoond. Het oude `ui.diff_show_whitespace` op `false` wordt hier als `true` gelezen zolang deze sleutel ontbreekt; de oude sleutel wordt nooit herschreven en zet nooit de symbolen aan. |
| `ui.diff_word_wrap` | `false` | Lange diff-regels laten teruglopen. |
| `ui.diff_intraline` | `true` | De gewijzigde woorden van een gewijzigde regel met een sterkere achtergrond kleuren. |
| `ui.minimap` | `false` | Een minimap naast de schuifbalk van de diff en de editor. |
| `ui.input_color` | `"theme"` | Achtergrond van tekstvelden: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | De kleur voor `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | De AI-commitcomposer opent met de bestanden van elk voorstel `expanded` of `collapsed`. |
| `ui.blame_side` | `"right"` | Aan welke kant van de Blame-weergave de annotatiekolom staat: `right` of `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request op GitHub, merge request op GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Verbergt de werkbalkchip van het laatste verzoek van de uitgecheckte branch zodra dat gesloten of gemerged is; de gedimde chip "+ PR" toont dan in plaats daarvan. |

De diff-schakelaars die je in een diff verandert, worden hier meteen opgeslagen.

**Datums**: `ui.date_format` (`"YYYY-MM-DD"`, de datumkolom van Blame / Bestandsgeschiedenis),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, de kolom Datum van de Log) en
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, de commitdetails). De tokens zijn die
van [`tui.toml`](tui-toml.md#ui-in-tuitoml). `ui.date_locale` (`"system"`, de standaard,
of `"english"`) houdt de namen van maanden en weekdagen Engels, ongeacht de taal.

**Agents en vensters**

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Het venster accepteert `ui show` / `ui propose` van agents. Zie [MCP en agents](mcp-and-agents.md#dingen-aan-de-gebruiker-tonen). |
| `ui.reuse_window` | `true` | **Bestaand venster hergebruiken** (Instellingen > Starter). De desktop opnieuw starten terwijl een van zijn vensters open is, opent de map als tabblad van dat venster en haalt dat venster naar voren. Uit: elke start opent een nieuw venster. `gitpoulpi-desktop --add` gebruikt altijd het open venster. |

**Afbeeldingen**

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.image_view` | `true` | Een binair bestand dat een afbeelding is als afbeelding tonen in de Diff-weergave en de Bestandsweergave. |
| `ui.image_view_max_mib` | `32` | Grotere afbeeldingen (MiB, 1 tot 1024) worden niet gedecodeerd; er verschijnt een infokaart in plaats daarvan. |
| `ui.image_view_max_unit` | `"auto"` | De eenheid waarin Instellingen de limiet toont: `mib`, `gib` of `auto`. Alleen weergave. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoomniveau vanaf waar een vergroting vierkante pixels toont in plaats van een vloeiend beeld: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | De panelen voor en na delen één zoom en scrollpositie. |

**Bewaard maar niet gelezen door het desktopvenster**: `ui.graph_colorization`
(geaccepteerd bij het laden, niets leest hem) en `ui.tab_dir_follow` (de map van het
tabblad volgen vraagt een shell rond GitPoulpi, en een desktopvenster heeft die niet).

## Sleutels alleen voor de desktop

Deze `[ui]`-sleutels bestaan alleen in `desktop.toml`. Afmetingen en posities zijn in
logische pixels (ze schalen mee met de zoom). Een waarde buiten het bereik in het
bestand wordt bij het lezen binnen het bereik teruggezet; `gitpoulpi config set desktop.ui.<sleutel>`
weigert hem.

### Menubalk en zoom

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: altijd zichtbaar. `auto`: de menubalk is verborgen tot je `Alt` of `F10` indrukt (een tik op `Alt` toont hem met het toetsenbord erop). `never`: nooit getoond, `Alt` en `F10` doen niets, het commandopalet bereikt nog steeds elk commando. Instellingen > Weergave > **Menubalk**. |
| `ui.zoom_percent` | `100` | De zoom van het hele venster (schaal van de interface en lettergrootte), 50 tot 300. `Ctrl+Plus`, `Ctrl+Minus` en `Ctrl+0` veranderen hem. Instellingen > Weergave > **Zoom (%)**. |

### Lettertypen

Vijf delen van het venster hebben een eigen lettertype, elk met drie sleutels:
`ui.font_<area>_family`, `ui.font_<area>_size` en `ui.font_<area>_weight`,
waarbij `<area>` een van de woorden hieronder is. Ze staan in Instellingen >
Weergave, onder **Lettertypen**, en werken meteen. Een ontbrekende sleutel is de
standaardwaarde. Een waarde die niet te lezen is (een dikte die niet een van de
vijf woorden is, een grootte die geen getal is of buiten het bereik valt, een
lege familie of een familie over meerdere regels) is ook de standaardwaarde,
zonder de rest van het bestand aan te raken; `gitpoulpi config set` weigert hem.
Een familie die niet op deze computer is geïnstalleerd, wordt in het ingebouwde
lettertype getekend.

| Deel | Wat het omvat | Standaardgrootte | Groottes |
|---|---|---|---|
| `ui` | De werkbalk, menu's, tabbladen, dialogen, Instellingen en de statusbalk: de basistekst van het venster, waarop kleinere labels zijn afgestemd | `16` | 12 tot 22 |
| `log` | De rijen van de Log (Bericht, Auteur, Datum, SHA) en zijn kolomkoppen | `13` | 10 tot 18 |
| `sidebar` | Het Refs-paneel en de lijsten van het rechterpaneel (hun basistekst) | `16` | 12 tot 22 |
| `details` | De details en het bericht van de geselecteerde commit (de tekst van het bericht) | `13` | 10 tot 20 |
| `code` | Diffs, bestandsweergaven, de editor en de merge-editor (monospace; de rijen groeien mee met de tekst) | `12` | 9 tot 24 |

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Een lettertypefamilie die op deze computer is geïnstalleerd; leeg is het ingebouwde lettertype (Adwaita Sans, JetBrains Mono voor `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | zie hierboven | De grootte in logische pixels bij 100 % zoom (de zoom schaalt hem). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` of `bold`. Tekst die met een reden vet is (een kop, de uitgecheckte branch), blijft vet. |

### Uiterlijk van de Log

In Instellingen > Log & grafiek; ze werken meteen. Een waarde die niet te lezen
is, is de standaardwaarde.

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | De ruimte tussen twee Log-rijen: `compact` (rijen van 22 px), `comfortable` (4 px meer) of `spacious` (8 px meer). De tekst, de banen en cirkels van de grafiek en de ref-verbindingen blijven gecentreerd. Instellingen > Log & grafiek > **Regelafstand**. |
| `ui.log_node_size` | `"normal"` | De grootte van de cirkels van de grafiek en van de avatars erin: `small`, `normal` of `large`. Een cirkel groeit nooit buiten zijn rij: een grote krijgt zijn volle grootte bij een ruimere afstand. Instellingen > Log & grafiek > **Grootte van de grafiekcirkels**. |
| `ui.log_node_style` | `"dot"` | Hoe de grafiek een merge-commit tekent: `ringed` (een kleine stip met een ring eromheen), `dot` (een stip gevuld met de kleur van zijn lijn, iets groter dan de kleine cirkels) of `avatar` (de afbeelding van de auteur, zoals bij de andere commits, alleen zolang `ui.avatars` `graph` of `both` is; anders `dot`). De andere commits volgen deze instelling niet: alleen `ui.avatars` bepaalt of ze een afbeelding tonen. De eerdere waarden worden nog gelezen: `dots` en `large_dots` als `dot`, `avatars` als `avatar`. Instellingen > Log & grafiek > **Weergave van merge-commits**. |
| `ui.log_commit_style` | `"ring"` | Hoe de grafiek een commit zonder avatar tekent, dus alle commits behalve merge-commits zolang `ui.avatars` niet `graph` of `both` is: `ring` (een kleine holle ring), `dot` (een kleine stip gevuld met de kleur van zijn lijn, even breed als de ring) of `ringed` (een kleine stip met een ring eromheen). Met `ui.avatars = "graph"` of `"both"` tonen de commits in plaats daarvan de afbeelding van hun auteur; merge-commits volgen `ui.log_node_style`. Instellingen > Log & grafiek > **Weergave van commits**. |

### Venster en panelen

Geschreven als je het venster verplaatst, van grootte verandert of maximaliseert, of een scheidingslijn versleept.

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | De grootte van het venster, van 900 x 560 tot 16000 x 16000. **Herstart.** |
| `ui.window_x`, `ui.window_y` | afwezig | De linkerbovenhoek van het venster, -32000 tot 32000. Afwezig: de vensterbeheerder plaatst het. **Herstart.** |
| `ui.window_maximized` | `false` | Het venster opent gemaximaliseerd. **Herstart.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Of de Refs-zijbalk en het rechterpaneel getoond worden. |
| `ui.left_pane_width` | `260` | De breedte van de Refs-zijbalk, 180 tot 520. |
| `ui.right_pane_width` | `380` | De breedte van het rechterpaneel, 280 tot 760. |

### Log-kolommen en commit-kolom

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | De Ref-kolom van de Log, 64 tot 420. |
| `ui.column_widths_px.graph_w` | `180` | De kolom Grafiek, 48 tot 700. |
| `ui.column_widths_px.author_w` | `130` | De kolom Auteur, 72 tot 400. |
| `ui.column_widths_px.date_w` | `132` | De kolom Datum, 124 tot 240. |
| `ui.column_widths_px.sha_w` | `72` | De kolom SHA, 72 tot 160. |
| `ui.column_widths_px.message_w` | afwezig | De kolom Bericht in de Log-lay-out `scroll`, 80 tot 4000, zodra hij daar is gesleept of passend gemaakt; afwezig neemt hij wat de andere overlaten. De lay-out `fit` negeert hem. |
| `ui.commit_column` | `"auto"` | De commit-kolom naast een diff-, bestands- of blame-weergave: `auto` (getoond als het venster breed genoeg is), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Welke lijst hij toont: `file` (de commits van het geopende bestand) of `all` (alle commits, met de grafiek). |
| `ui.commit_column_widths_px` | leeg | De versleepte breedtes van de delen van de commit-kolom, op naam (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), 24 tot 800; een weggelaten deel is automatisch en een onbekende naam vervalt. |

De kolom Bericht neemt wat de andere overlaten, behalve in de lay-out `scroll`
zodra hij daar een grootte heeft. `ui.column_widths_px` bevat de breedtes voor
een repository die geen eigen breedtes heeft (zie hieronder).

## `[repos."<path>"]`

Wat het venster per repository onthoudt, onder het pad van de repository:
`column_widths_px` (dezelfde vijf sleutels als [`ui.column_widths_px`](#log-kolommen-en-commit-kolom),
met dezelfde grenzen), de eigen Log-kolombreedtes van de repository. Zonder die gebruikt
de repository `ui.column_widths_px`. Niet bereikbaar via `gitpoulpi config get|set`.

## `[keybindings]`

De eigen sneltoetsen van het desktopvenster; Instellingen > Toetsenbord & muis (het
tabblad **Sneltoetsen**) bewerkt ze. Syntaxis en regels zijn die van `tui.toml`:
`[keybindings.<context>] <action> = "<chord>"`, een lijst voor alternatieven,
`[]` om los te koppelen, en een regel verwijderen herstelt de standaardwaarden.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Contexten, actie-id's, standaardwaarden en conflicten: [Sneltoetsen](keybindings.md#opnieuw-toewijzen).
