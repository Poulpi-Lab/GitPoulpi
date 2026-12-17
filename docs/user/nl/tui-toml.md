[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · **Nederlands** · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Naslag van `tui.toml`

Elke sleutel van `tui.toml`, zijn standaardwaarde en wat hij doet: de interface-instellingen van de terminal-UI. Waar het bestand staat, hoe het ontstaat en hoe een waarde wordt gekozen: [Configuratienaslag](config-reference.md). De gemeenschappelijke instellingen staan in [`config.toml`](config-toml.md).

In de tabellen betekent **Herstart** dat de waarde bij het opstarten wordt gelezen; al het
andere geldt meteen (of bij de volgende vernieuwing, fetch of het sluiten van Instellingen).

## `[ui]` in `tui.toml`

**Log en grafiek**

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (een afbeelding waar de terminal die kan tekenen, elders tekens), `image`, `text`. **Herstart.** |
| `ui.image_protocol` | `"auto"` | Hoe afbeeldingen (grafiek, avatars) de terminal bereiken: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = Kitty-protocol in kitty, Ghostty, iTerm2 3.7.7 of nieuwer en een herdr met `kitty_graphics = true`; het iTerm2-protocol in WezTerm en Rio (transparantie doorgemengd), oudere iTerm2 en mintty (ondoorzichtige achtergrond); sixel (de grafiekkolom en avatars) in Windows Terminal, foot, Tabby, Konsole, mlterm, in tmux als de terminal erachter sixel aankan, en in elke terminal waarvan de opstartantwoorden sixel noemen (een xterm gestart met `-ti vt340`, een VS Code-terminal met afbeeldingen aan); tekens in zellij, screen en onbekende terminals. In tmux hebben kitty-afbeeldingen hier `kitty` nodig plus `allow-passthrough on` ([Multiplexers](multiplexers.md)). Waar de pseudoconsole van de terminal afbeeldingen weggooit of verkeerd plaatst (WezTerm 20240203, Rio en mintty op Windows) gebruik je `ui.graph_renderer = "text"` ([Een terminal kiezen](terminals.md#windows)). **Herstart.** |
| `ui.theme` | `"system"` | Het kleurthema: een ingebouwde slug (`gitpoulpi theme list` toont ze allemaal), de slug van een bestand in `<config>/themes/`, of `system` (volgt de lichte of donkere achtergrond van de terminal, bij het opstarten gedetecteerd; de oude waarde `default` betekent hetzelfde). `config set` weigert onbekende namen. Zie [Thema's](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Baanpalet: `theme` (het thema volgen) of een naam van een baanpalet: `gitpoulpi`, `light`, `material`, `serie` en de paletten van de andere thema's. |
| `ui.graph_lane_background` | `"off"` | `off` of `row_tint` (een zwakke band in de baankleur achter de grafiek, plus een balk aan de rand). **App: Rijkleuring van de grafiek omschakelen** (`Ctrl+N Shift+Y`) schakelt het om; **App: Kleurthema van de grafiek wijzigen...** (`Ctrl+N Shift+T`) kiest `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (alleen met `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` en `right` tekenen een kolom; een venster smaller dan 80 kolommen valt terug op `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: of een dialoog dat je hebt verplaatst of geschaald (sleep de titelbalk of de randen, of `Ctrl+N m`) zijn plaats houdt. Eén instelling voor alle dialogen (elk houdt daaronder zijn eigen plaats en grootte): tot GitPoulpi sluit (standaard), op schijf voor de volgende start (elk dialoog in het ene `dialog_geometry.txt` in de gegevensmap) of helemaal niet (elk dialoog opent op zijn standaardplaats en -grootte). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: waar de knoppen langs de balk staan (links, midden, rechts van een rij; boven, midden, onder van een kolom). |
| `ui.toolbar_pr_pinned` | `true` | De pull request-knop zit vast aan het uiteinde van de werkbalk; `false` laat hem met de andere knoppen meestromen. |
| `ui.statusbar_position` | `"bottom"` | `top` (boven de tabbladen van de repository) of `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (de laatste regel van het venster, onder de statusbalk) of `left` (een kolom aan de linkerrand; onder 80 kolommen blijft ze bovenaan). |
| `ui.graph_show_stashes` | `true` | Een rij per stash in de Log. |
| `ui.ref_connector` | `true` | Een dunne lijn van een ref-pil naar zijn commit. |
| `ui.column_resize` | `"line"` | Hoe je een kolomgrens vastpakt in de Log, de Radar en de commitkolom van de diff-, bestands- en blame-weergaven. `line`: elke grens is een tussenruimte van één cel met een klein streepje in de kop; zolang de aanwijzer op de grens staat, in de kop of overal in de tabel, wordt een dunne accentlijn over de volle hoogte getekend en schaalt slepen vanaf elk punt ervan de kolom. `header`: geen tussenruimte en geen streepje; het eerste teken van de kopcel na de grens licht op en slepen vanaf daar schaalt de kolom (alleen in de kop). De toetsen om te schalen en de palet-rijen zijn in beide standen hetzelfde. |
| `ui.ref_tree` | `true` | Groepeer branches en tags op `/` in mappen in de Refs-zijbalk (`y` schakelt het om). |
| `ui.tree_folders_first` | `true` | In de boomweergave van de bestandspanelen (Wijzigingen, details, vergelijken) toont een map eerst zijn submappen en dan zijn bestanden; `false` behoudt de gewone padvolgorde. De platte lijst blijft ongewijzigd (Instellingen > Log & grafiek). |
| `ui.graph_ghost_ref` | `true` | De kolom Ref van de Log toont een vervaagde pil met de naam van de branch (anders de remote branch) waartoe een aangewezen commit behoort, als de commit geen eigen ref heeft en de kolom ruimte heeft; nooit een tag. Een verwijderde branch wordt afgeleid uit het onderwerp van de merge-commit die hem samenvoegde en doorgestreept getekend. Wijs je de pil aan, dan zie je het soort. |
| `ui.reveal_on_ref_click` | `true` | Eén klik op een ref (branch, tag, remote branch, stash) in het Refs-paneel scrolt de Log naar de bijbehorende commit en laat de rij even oplichten; de commit-selectie verplaatst niet. |
| `ui.log_wip_counts_in_message` | `true` | WIP-wijzigingsaantallen in het WIP-bericht zolang de kolom Wijzigingen verborgen is. |
| `ui.log_columns_layout` | `"fit"` | Hoe de Log zijn kolommen indeelt. `fit`: elke zichtbare kolom past precies in het paneel en alleen `message` rekt mee; is het paneel smal, dan wijken hele kolommen. `scroll`: kolommen behouden hun breedte (`message` ook), niets wijkt, en de tabel scrollt zijwaarts als hij breder is dan het paneel. |
| `ui.log_column_widths_scroll` | leeg | Verouderd: de kolombreedtes van de Log gelden nu per repository, in zijn `repo-state.toml` (`[log_columns]`, de tabellen `fit` en `scroll`, naam -> cellen; `scroll` mag `message` bevatten, `fit` nooit). Een repository zonder opgeslagen breedtes gebruikt de verouderde `ui.log_column_widths` / `ui.log_column_widths_scroll` als je die hebt, anders wordt hij bij het eerste openen aan zijn inhoud aangepast. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | leeg | De getoonde Log-kolommen (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) en hun volgorde, geschreven als je een kolom verbergt of sleept; gedeeld door elke repository. `message` kan niet worden verborgen. `ui.log_column_widths` is verouderd (zie hierboven). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | leeg | De delen van de [commit-kolom](interface-tour.md#de-commit-kolom) naast een diff, op zichzelf, los van die van de Log: de getoonde delen bij naam (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; leeg is banen, bericht, auteur en datum), hun volgorde van links naar rechts bij dezelfde namen (leeg is de zojuist genoemde volgorde; een weggelaten naam volgt in die volgorde) en de gesleepte breedtes in cellen per deel (een weggelaten deel is automatisch), geschreven als je de delen kiest, verplaatst of hun grootte wijzigt. `message` kan niet worden verborgen. Een sessiebestand dat vóór deze sleutels is geschreven, wordt eenmaal in de sleutels ingelezen. |
| `ui.sidebar_sections_hidden` | leeg | De secties van het linkerpaneel die je hebt verborgen (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), geschreven vanuit het rechtsklikmenu van het paneel of het palet. Minstens één bestaande sectie blijft altijd zichtbaar. Dit is de standaard: elke repository kan eigen secties verbergen (bewaard in het statusbestand van die repository) en deze sleutel geldt voor een repository zonder eigen keuze; *Voor alle repositories gebruiken* schrijft hem. |
| `ui.sidebar_sections_scope` | `"repository"` | Voor wie de secties van het linkerpaneel gelden: `repository` (elke repository houdt een eigen keuze, met `ui.sidebar_sections_hidden` als standaard) of `global` (elke repository toont `ui.sidebar_sections_hidden`, en een wijziging wordt daar geschreven). Wisselen verliest nooit een van beide sets: de keuzes per repository blijven in hun statusbestanden staan zolang `global` aan staat. Instellingen: *Secties van het linkerpaneel*. |
| `ui.language` | `"auto"` | De interfacetaal: `auto` (de systeemlocale, anders Engels), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Live.** `GITPOULPI_LANG` overschrijft het. Een taal die niet in deze build zit, toont Engels. **App: Taal wijzigen...** (`Ctrl+N l`) stelt hem ook in, met een live voorbeeld. De uitvoer van CLI en MCP blijft Engels. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... blijven in elke taal Engels. `true`: het git-vocabulaire van de gekozen taal (Frans "remiser", "étiquette", "valider"...). **Live.** |
| `ui.git_terms_english` | `false` | Alleen ja, ko en zh-CN: toon de Engelse git-woorden (stage, unstage, staged, unstaged...) in plaats van hun transcriptie. Geen effect zolang `ui.translate_git_terms` `true` is. **Live.** |
| `ui.mouse_enabled` | `true` | `false` laat de muis (en tekstselectie) aan de terminal. **Herstart.** |
| `ui.mouse_scroll_lines` | `3` | Log-rijen per tik van het wiel, 1 tot 20. **Herstart.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` vraagt de terminal om het kitty-toetsenbordprotocol (zodat `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` aankomen; alleen Unix, tmux antwoordt nooit: zie [Multiplexers](multiplexers.md#tmux)); `off` vraagt nooit. **Herstart.** |

**Avatars** (standaard uit; als je ze aanzet, wordt een SHA-256-hash van de e-mailadressen
van auteurs naar Gravatar gestuurd en wordt je verbonden GitHub/GitLab-account gevraagd)

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (in de commit-cirkel van de afbeeldingsgrafiek), `author` (in de kolom Auteur), `both` (beide: de commit-cirkel en de kolom Auteur), `off`. De oude `ui.show_avatars` (`true`) wordt nog als `author` gelezen zolang `ui.avatars` ontbreekt. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (lokaal gegenereerd) of `initials`. Op een terminal zonder afbeeldingsprotocol wordt altijd de initialenbadge gebruikt. |
| `ui.author_tooltip_avatar` | `false` | `true` toont de avatar van de auteur in de tooltip van de Auteur-cel van de Log (en van de afbeelding in de grafiek), naast naam en e-mail; waar de terminal geen afbeeldingen kan tekenen, in plaats daarvan de avatar-terugval. Geen effect zolang `ui.avatars` op `off` staat. |

**Weergave van diff en editor**

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` of `split` (`m` in een diff). |
| `ui.diff_hunks_only` | `true` | `false` toont het hele bestand met de wijzigingen op hun plaats (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): tekent een spatie als `·`, een tab als `→` en het regeleinde als `¬`, in een gedempte kleur, op de regels van de diff en de Bestandsweergave. Een kopie geeft altijd de echte tekst. |
| `ui.diff_ignore_whitespace` | `false` | Witruimte negeren (het menu `⋯` van de diffbalk, `Shift+S`): een verwijderde regel en de toegevoegde regel die hij werd, gelijk zonder hun witruimte, worden als één ongewijzigde regel getoond, en een hunk zonder andere wijziging verdwijnt. Uit: wijzigingen in alleen witruimte worden getoond. |
| `ui.diff_word_wrap` | `false` | Breek lange diff-regels af (`w`; Instellingen > Diff & editor). |
| `ui.diff_intraline` | `true` | Kleur de gewijzigde woorden van een gewijzigde regel met een sterkere achtergrond (palet `Diff: Markering van gewijzigde woorden omschakelen`; Instellingen > Diff & editor). |
| `ui.minimap` | `false` | Een minimap naast de schuifbalk van de diff en de editor (`M`). |
| `ui.text_cursor` | `"terminal"` | Waar de invoegpositie van een actief tekstveld wordt getoond: `terminal` zet de eigen cursor van de terminal daar (een knipperend streepje, zodat de cursorinstellingen van de terminal en het kandidatenvenster van een invoermethode meebewegen; verborgen als geen veld het toetsenbord heeft en bij het afsluiten hersteld naar je eigen cursorstijl), `drawn` tekent de eigen invoegpositie van GitPoulpi en houdt de terminalcursor verborgen. Live. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` of `16`: met hoeveel kleuren wordt getekend. `auto` is truecolor behalve op Apple Terminal (256), de Linux-console (16) en `*-256color`-terminals zonder `COLORTERM` (256). Live. Zie [Thema's](themes.md). |
| `ui.input_color` | `"theme"` | Achtergrond van tekstvelden: `theme` (die van het thema zelf), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | De `custom`-kleur, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | De AI-commit-composer opent met de bestanden van elk voorstel `expanded` of `collapsed`. |
| `ui.blame_side` | `"right"` | Welke kant van de Blame-weergave de annotatiekolom (avatar, auteur, leeftijd, samenvatting) draagt: `right` (standaard) of `left`. |
| `ui.blame_width` | `46` | Breedte van de annotatiekolom van Blame in cellen (24 tot 90). Sleep haar rand of druk in de weergave op `<` / `>`; de nieuwe breedte wordt hier opgeslagen. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request op GitHub, merge request op GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Verbergt de werkbalkchip van het laatste pull of merge request van de uitgecheckte branch zodra dat gesloten of gemerged is; de gedimde chip "+ PR" (een nieuw verzoek starten) toont dan in plaats daarvan, alsof de branch er geen had. `false`: de chip toont altijd het laatste verzoek, in welke status het ook staat. |

De diff-schakelaars die je in een diff wijzigt, worden hier meteen opgeslagen en gebruikt
door elke diff die daarna opent.

**Datums**: `ui.date_format` (`"YYYY-MM-DD"`, de datumkolom van Blame / Bestandsgeschiedenis),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, de kolom Datum van de Log) en
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, de commit-details, de tooltip van Datum
en *Kopiëren > Datum*). Tokens: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (weekdag, voluit / afgekort) `HH` `mm` `ss`; al het andere wordt
ongewijzigd overgenomen. Maand- en weekdagnamen volgen `ui.language`, en een maand die
na een dagnummer staat, krijgt de genitiefvorm waar de taal die heeft (Russisch,
Oekraïens, Pools, Tsjechisch). Een reeks `D MMMM YYYY` wordt in het Japans, Chinees en
Koreaans met het jaar eerst geschreven (`2024年3月5日`). `ui.date_locale` (`"system"`,
de standaard, of `"english"`) houdt de namen Engels, welke taal ook.

**Agents, terminals en de map van het tabblad**

| Sleutel | Standaard | Waarden en effect |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Het venster accepteert `ui show` / `ui propose` van agents helemaal (Instellingen > Agents & MCP > *AI-agents de weergave laten besturen*). Uit bereikt geen enkele agent het. Zie [MCP en agents](mcp-and-agents.md#dingen-aan-de-gebruiker-tonen). |
| `ui.launch` | `"off"` | Of een agent een GitPoulpi-venster mag openen als er geen open is: `off`, een preset (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) of `custom`. |
| `ui.launch_command` | `""` | Het `custom`-sjabloon: `{repo}`, `{session}`, `{gitpoulpi}`. In argumenten gesplitst, geen shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (de tabbalk biedt *Afsluiten & cd hier*) of `auto` (elke afsluiting wijzigt de map van de shell, en een nieuw tabblad voert de standaard *Openen in*-regel uit). Zie [De map van het actieve tabblad volgen](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | De terminal waarin de bureaubladsnelkoppelingen (Instellingen > Starter) en de herstart op Windows GitPoulpi starten. `auto` kiest uit wat is geïnstalleerd (Windows: Windows Terminal, anders WezTerm, Alacritty, de gewone console; Linux: `xdg-terminal-exec`, anders de eerste gevonden terminal; macOS: iTerm2, Ghostty, WezTerm of kitty als die geïnstalleerd is, anders Terminal), `default` is die van het besturingssysteem, of een terminal-id zoals `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Alleen Windows: als de exe met een dubbelklik in een eigen console start, opent GitPoulpi zich opnieuw in `ui.launch_terminal` en sluit af. Een terminal die de exe rechtstreeks draait (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) is ook een console van zichzelf, maar geen klassiek consolevenster: hij wordt nooit heropend. Uit: hij blijft in die console. |
| `ui.reuse_window` | `true` | Een klik op een GitPoulpi-snelkoppeling (`gitpoulpi launch`) toont het venster van een GitPoulpi dat al open staat, in plaats van een nieuw te starten. Uit: elke klik start een nieuw venster. |

### Afbeeldingen

| Sleutel | Standaard | Betekenis |
|---|---|---|
| `ui.image_view` | `true` | Toon een binair bestand dat een afbeelding is (PNG, JPEG, GIF, WebP, BMP, ...) als afbeelding in de Diff-weergave en de Bestandsweergave. Uit: de gewone binaire melding. |
| `ui.image_view_max_mib` | `32` | Afbeeldingen groter dan dit (MiB) worden niet gedecodeerd; in plaats daarvan verschijnt een infokaart. |
| `ui.image_view_max_unit` | `"auto"` | De eenheid waarin Instellingen de limiet toont: `mib`, `gib` (1024 MiB) of `auto`. Alleen weergave: de limiet is altijd `image_view_max_mib` MiB, 1 tot 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | Op een terminal zonder afbeeldingsprotocol: `halfblock` (gekleurde halve-blok-tekens) of `card` (alleen infokaart). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom vanaf waar vergroten vierkante pixels toont in plaats van te egaliseren: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | De panelen voor en na delen één zoom en scrollpositie. |

**Nog niet gebruikt** (geaccepteerd, opgeslagen, maar niets leest ze):
`ui.graph_colorization` (uit Instellingen verwijderd;
bij het laden nog geaccepteerd), `ui.date_word_format` (uit Instellingen verwijderd; bij
het laden nog geaccepteerd). De oude `ui.diff_view_mode`
wordt eenmalig gelezen als `diff_layout` / `diff_hunks_only`.
Het oude `ui.diff_show_whitespace` (dat "wijzigingen in alleen witruimte tonen"
betekende) wordt gelezen als `diff_ignore_whitespace = true` wanneer het `false`
is en het bestand `diff_ignore_whitespace` niet zelf instelt; het zet nooit de
symbolen aan en wordt nooit herschreven. Zijn omgevingsvariabele
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE` wordt op dezelfde manier gelezen.

## `[merge]`

Bestand: `tui.toml`.

De merge-conflicteditor ([Merge-conflicten oplossen](merge-conflicts.md)). Instellingen > Diff & editor toont hem.

| Sleutel | Standaard | Betekenis |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | De breedte, in kolommen, van het gebied van de editor vanaf waar A en B naast elkaar worden getoond (lange regels scrollen zijwaarts: Shift+wiel, Shift+pijlen). Smaller toont hij één kant tegelijk achter tabbladen. `40` is de laagste waarde, `0` betekent altijd naast elkaar (de melding onder 40 kolommen blijft). De editor verbergt de panelen Refs en Status zolang hij open is, dus zijn gebied is meestal het hele venster. |

## `[keybindings]`

Bestand: `tui.toml`.

Herbindt de sneltoetsen van de TUI; Instellingen > Toetsenbord & muis bewerkt het.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # standaard Ctrl+G
nav_prefix = "Alt+n"             # standaard Ctrl+N
settings   = ["Ctrl+,", "F2"]    # een lijst = alternatieven
tab_menu   = []                  # niet gekoppeld

[keybindings.git_prefix]         # de toets na de git-prefix
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; een waarde vervangt de standaarden van
die actie, de regel verwijderen herstelt ze. Toetscombinaties: `Ctrl+Shift+N`, `Alt+n`,
`F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Een ongeldige regel blokkeert nooit
iets: de TUI negeert hem, houdt de standaard en meldt dat op de statusbalk.
`[keybindings.sequence]` bindt je [`[[sequences]]`](config-toml.md#sequences) op id.
Contexten, actie-id's, standaarden en de conflictregels: [Sneltoetsen](keybindings.md).
