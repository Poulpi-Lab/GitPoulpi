[English](../desktop-toml.md) · **Čeština** · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Referenční příručka `desktop.toml`

Každý klíč souboru `desktop.toml`, jeho výchozí hodnota a co dělá: nastavení rozhraní [GitPoulpi Desktop](desktop.md). Kde soubor je a jak se volí hodnota: [Referenční příručka konfigurace](config-reference.md). Společná nastavení jsou v [`config.toml`](config-toml.md); terminálové UI má vlastní kopii nastavení rozhraní v [`tui.toml`](tui-toml.md).

Tento soubor zapisuje jen desktopové okno. Bez něj se okno spustí s vestavěnými výchozími hodnotami: soubor se nikdy nekopíruje z `tui.toml`. V CLI mají klíče tvar `desktop.ui.<klíč>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` vypíše soubor jako `desktop_file` a proměnná `GITPOULPI_DESKTOP_UI_<KLÍČ>` přepíše klíč pro jedno spuštění. Změna provedená zvenčí (v textovém editoru, přes CLI) se projeví do sekundy.

V tabulkách **Restart** znamená, že se hodnota čte při spuštění; vše ostatní se
projeví okamžitě (nebo při dalším obnovení, fetch či zavření Nastavení).

## `[ui]` v `desktop.toml`

Tyto klíče mají stejné názvy, hodnoty a význam jako v `tui.toml` a stejné výchozí hodnoty kromě `ui.avatars`. Každé rozhraní má vlastní hodnotu.

**Log a graf**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.theme` | `"system"` | Barevný motiv: vestavěný slug (`gitpoulpi theme list` je vypíše všechny), slug souboru v `<config>/themes/` nebo `system` (GitPoulpi Dark nebo Light podle vzhledu systému, sledovaného živě). Motiv **Terminal (16 colors)** (`terminal`) terminálového UI se nenabízí: soubor, který ho uvádí, dostane `system`. Viz [Motivy](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta drah: `theme` (podle motivu) nebo libovolný název palety drah. |
| `ui.graph_lane_background` | `"off"` | `off` nebo `row_tint` (slabý pruh barvy dráhy za grafem a lišta na jeho okraji). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (jen s `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` a `right` vykreslí sloupec. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: kde podél panelu nástrojů stojí tlačítka. |
| `ui.toolbar_pr_pinned` | `true` | Tlačítko pull requestu je připnuté na konec panelu nástrojů; `false` ho nechá plynout s ostatními tlačítky. |
| `ui.statusbar_position` | `"bottom"` | `top` (nad kartami repozitářů) nebo `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` nebo `left` (sloupec u levého okraje). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: dialog, který jste přesunuli nebo kterému jste změnili velikost, si drží své místo do zavření GitPoulpi (výchozí), na disku pro další spuštění, nebo vůbec ne. |
| `ui.graph_show_stashes` | `true` | Řádek pro každý stash v Logu. |
| `ui.ref_connector` | `true` | Tenká čára od štítku refu k jeho commitu. |
| `ui.ref_tree` | `true` | Seskupí větve a tagy podle `/` do složek v postranním panelu Refs. |
| `ui.tree_folders_first` | `true` | Ve stromovém zobrazení panelů souborů uvádí složka podsložky před soubory; `false` ponechá prosté pořadí cest. |
| `ui.graph_ghost_ref` | `true` | Sloupec Ref v Logu ukáže vybledlý štítek s větví, do které patří commit pod ukazatelem, když tento commit nemá vlastní ref. |
| `ui.reveal_on_ref_click` | `true` | Jedno kliknutí na ref v panelu Refs posune Log k jeho commitu a řádek blikne; výběr se nepohne. |
| `ui.log_wip_counts_in_message` | `true` | Počty změn WIP ve zprávě WIP, dokud je sloupec Změny skrytý. |
| `ui.log_columns_layout` | `"fit"` | `fit`: každý viditelný sloupec se vejde do panelu a přizpůsobuje se jen `message`. `scroll`: sloupce si drží šířku a tabulka se posouvá do strany, když je širší než panel. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | prázdné | Zobrazené sloupce Logu (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) a jejich pořadí, zapsané, když sloupec skryjete nebo přetáhnete. `message` nelze skrýt. Jejich šířky jsou v [`ui.column_widths_px`](#sloupce-logu-a-sloupec-commitů). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | prázdné | Části [sloupce commitů](interface-tour.md#sloupec-commitů) vedle diffu, oddělené od částí Logu: zobrazené části podle názvu (prázdné: dráhy, zpráva, autor a datum) a jejich pořadí. `message` nelze skrýt. Jejich šířky jsou v [`ui.commit_column_widths_px`](#sloupce-logu-a-sloupec-commitů). |
| `ui.sidebar_sections_hidden` | prázdné | Oddíly levého panelu, které jste skryli (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). Výchozí hodnota pro repozitář bez vlastní volby. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (každý repozitář si drží vlastní volbu) nebo `global` (každý repozitář ukazuje `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | Jazyk rozhraní: `auto` (jazyk systému, jinak angličtina), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Živě.** `GITPOULPI_LANG` a `--lang` mají přednost. |
| `ui.translate_git_terms` | `false` | `true`: git slovník zvoleného jazyka místo anglických slov. **Živě.** |
| `ui.git_terms_english` | `false` | Jen ja, ko a zh-CN: anglická git slova místo jejich přepisu. Bez účinku, dokud je `ui.translate_git_terms` `true`. **Živě.** |

**Avatary** (jejich zapnutí posílá hash SHA-256 e-mailů autorů službě Gravatar a dotazuje
se vašeho připojeného účtu GitHub/GitLab)

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (v kroužku commitu v grafu; u commitů typu merge také s `ui.log_node_style = "avatar"`), `author` (ve sloupci Autor), `both` (obojí: kolečko commitu i sloupec Autor), `off`. Výchozí hodnota desktopu je `graph`, terminálového UI `off`. Staré `ui.show_avatars` (`true`) se čte jako `author`, dokud `ui.avatars` chybí. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generovaný lokálně) nebo `initials`. |
| `ui.author_tooltip_avatar` | `false` | Popisek autora řádku Logu ukazuje avatar autora vedle jména a adresy. Vypnuto: jen jméno a adresa. Nastavení > Vzhled > **Zobrazit avatar v popisku autora**. |

**Zobrazení diffu a editoru**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` nebo `split`. |
| `ui.diff_hunks_only` | `true` | `false` ukáže celý soubor se změnami na místě. |
| `ui.diff_whitespace_glyphs` | `false` | WS: kreslí mezeru jako `·`, tabulátor jako `→` a konec řádku jako `¬`, tlumenou barvou. Kopie vždy dá skutečný text. |
| `ui.diff_ignore_whitespace` | `false` | Ignorovat bílé znaky (nabídka `...` lišty diffu, `Shift+S`): změny, které se liší jen v bílých znacích, se zobrazí jako nezměněné řádky. Starý `ui.diff_show_whitespace` s hodnotou `false` se tu čte jako `true`, dokud tento klíč chybí; starý klíč se nikdy nepřepisuje a nikdy nezapne symboly. |
| `ui.diff_word_wrap` | `false` | Zalamovat dlouhé řádky diffu. |
| `ui.diff_intraline` | `true` | Zvýraznit změněná slova změněného řádku sytějším pozadím. |
| `ui.minimap` | `false` | Minimapa vedle posuvníku diffu a editoru. |
| `ui.input_color` | `"theme"` | Pozadí textových polí: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Barva pro `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | AI skladatel commitů se otevře se soubory každého návrhu `expanded` nebo `collapsed`. |
| `ui.blame_side` | `"right"` | Na které straně zobrazení Blame je sloupec anotací: `right` nebo `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request na GitHubu, merge request na GitLabu), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Skryje čip na panelu nástrojů s nejnovější žádostí větve, která je právě v checkoutu, jakmile je zavřená nebo sloučená; místo něj se zobrazí tlumený čip „+ PR“. |

Přepínače diffu, které změníte v diffu, se sem hned uloží.

**Data**: `ui.date_format` (`"YYYY-MM-DD"`, sloupec data v Blame / Historii souboru),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, sloupec Datum v Logu) a
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, podrobnosti commitu). Zástupné symboly
jsou stejné jako v [`tui.toml`](tui-toml.md#ui-v-tuitoml). `ui.date_locale` (`"system"`,
výchozí, nebo `"english"`) ponechá názvy měsíců a dnů anglicky bez ohledu na jazyk.

**Agenti a okna**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Okno přijímá `ui show` / `ui propose` od agentů. Viz [MCP a agenti](mcp-and-agents.md#zobrazování-věcí-uživateli). |
| `ui.reuse_window` | `true` | **Použít otevřené okno** (Nastavení > Spouštěč). Nové spuštění desktopu, když je otevřené některé z jeho oken, otevře složku jako kartu tohoto okna a přenese toto okno do popředí. Vypnuto: každé spuštění otevře nové okno. `gitpoulpi-desktop --add` vždy použije otevřené okno. |

**Obrázky**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.image_view` | `true` | Zobrazit binární soubor, který je obrázkem, jako obrázek v zobrazení Diff a v zobrazení souboru. |
| `ui.image_view_max_mib` | `32` | Větší obrázky (MiB, 1 až 1024) se nedekódují; místo nich se zobrazí informační karta. |
| `ui.image_view_max_unit` | `"auto"` | Jednotka, ve které Nastavení ukazuje limit: `mib`, `gib` nebo `auto`. Jen zobrazení. |
| `ui.image_view_pixelated_from` | `"2x"` | Přiblížení, od kterého zvětšení ukazuje čtvercové pixely místo vyhlazení: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Panely před a po sdílejí přiblížení a pozici posunu. |

**Ponechané, ale desktopové okno je nečte**: `ui.graph_colorization` (přijímá se při
načtení, nic ho nečte) a `ui.tab_dir_follow` (sledování složky karty potřebuje shell
kolem GitPoulpi, který desktopové okno nemá).

## Klíče jen pro desktop

Tyto klíče `[ui]` existují jen v `desktop.toml`. Velikosti a pozice jsou v logických
pixelech (škálují se s přiblížením). Hodnota mimo rozsah v souboru se při čtení vrátí do svého
rozsahu; `gitpoulpi config set desktop.ui.<klíč>` ji naopak odmítne.

### Panel nabídek a přiblížení

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: vždy viditelný. `auto`: panel nabídek je skrytý, dokud nestisknete `Alt` nebo `F10` (krátký stisk `Alt` ho zobrazí s klávesnicí na něm). `never`: nikdy se nezobrazí, `Alt` a `F10` nedělají nic, paleta příkazů dál nabízí každý příkaz. Nastavení > Vzhled > **Panel nabídek**. |
| `ui.zoom_percent` | `100` | Přiblížení celého okna (měřítko rozhraní a velikost písma), 50 až 300. Mění ho `Ctrl+Plus`, `Ctrl+Minus` a `Ctrl+0`. Nastavení > Vzhled > **Přiblížení (%)**. |

### Písma

Pět částí okna má vlastní písmo, každá se třemi klíči: `ui.font_<area>_family`,
`ui.font_<area>_size` a `ui.font_<area>_weight`, kde `<area>` je jedno ze slov
níže. Jsou v Nastavení > Vzhled, pod **Písma**, a platí hned. Chybějící klíč je
výchozí hodnota. Hodnota, kterou nelze přečíst (tloušťka mimo pět slov,
velikost, která není číslo nebo je mimo svůj rozsah, prázdná nebo víceřádková
rodina), je také výchozí, bez dotčení zbytku souboru; `gitpoulpi config set` ji
odmítne. Rodina, která na tomto počítači není nainstalovaná, se kreslí
vestavěným písmem.

| Část | Co pokrývá | Výchozí velikost | Velikosti |
|---|---|---|---|
| `ui` | Panel nástrojů, nabídky, karty, dialogy, Nastavení a stavový řádek: základní text okna, od kterého se odvozují menší popisky | `16` | 12 až 22 |
| `log` | Řádky Logu (zpráva, autor, datum, SHA) a záhlaví jeho sloupců | `13` | 10 až 18 |
| `sidebar` | Panel Refs a seznamy pravého panelu (jejich základní text) | `16` | 12 až 22 |
| `details` | Podrobnosti a zpráva vybraného commitu (text zprávy) | `13` | 10 až 20 |
| `code` | Diffy, zobrazení souborů, editor a editor slučování (neproporcionální; řádky rostou s textem) | `12` | 9 až 24 |

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Rodina písma nainstalovaná na tomto počítači; prázdná je vestavěné písmo (Adwaita Sans, JetBrains Mono pro `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | viz výše | Velikost v logických pixelech při přiblížení 100 % (přiblížení ji škáluje). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` nebo `bold`. Text, který je tučný z nějakého důvodu (nadpis, aktuální větev), zůstane tučný. |

### Vzhled Logu

V Nastavení > Log a graf; platí hned. Hodnota, kterou nelze přečíst, je
výchozí.

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | Mezera mezi dvěma řádky Logu: `compact` (řádky po 22 px), `comfortable` (o 4 px víc) nebo `spacious` (o 8 px víc). Text, dráhy a kroužky grafu a spojnice refů zůstávají uprostřed. Nastavení > Log a graf > **Řádkování**. |
| `ui.log_node_size` | `"normal"` | Velikost kroužků grafu a avatarů v nich: `small`, `normal` nebo `large`. Kroužek nikdy nepřeroste svůj řádek: velký dostane plnou velikost při volnějším řádkování. Nastavení > Log a graf > **Velikost kroužků grafu**. |
| `ui.log_node_style` | `"dot"` | Jak graf kreslí commit typu merge: `ringed` (malá tečka obklopená kroužkem), `dot` (tečka vyplněná barvou své linie, o něco větší než malé kroužky) nebo `avatar` (obrázek autora jako u ostatních commitů, jen když je `ui.avatars` `graph` nebo `both`; jinak `dot`). Ostatní commity se tím neřídí: zda ukazují obrázek, určuje jen `ui.avatars`. Dřívější hodnoty se stále načtou: `dots` a `large_dots` jako `dot`, `avatars` jako `avatar`. Nastavení > Log a graf > **Vzhled commitů typu merge**. |
| `ui.log_commit_style` | `"ring"` | Jak graf kreslí commit bez avataru, tedy všechny commity kromě commitů typu merge, dokud `ui.avatars` není `graph` ani `both`: `ring` (malý dutý kroužek), `dot` (malá tečka vyplněná barvou své linie, stejně široká jako kroužek) nebo `ringed` (malá tečka obklopená kroužkem). S `ui.avatars = "graph"` nebo `"both"` ukazují commity místo toho obrázek autora; commity typu merge se řídí `ui.log_node_style`. Nastavení > Log a graf > **Vzhled commitů**. |

### Okno a panely

Zapisují se, když okno přesunete, změníte jeho velikost nebo ho maximalizujete, nebo když přetáhnete oddělovač.

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | Velikost okna, od 900 x 560 do 16000 x 16000. **Restart.** |
| `ui.window_x`, `ui.window_y` | chybí | Levý horní roh okna, -32000 až 32000. Když chybí, okno umístí správce oken. **Restart.** |
| `ui.window_maximized` | `false` | Okno se otevře maximalizované. **Restart.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Zda se zobrazuje postranní panel Refs a pravý panel. |
| `ui.left_pane_width` | `260` | Šířka postranního panelu Refs, 180 až 520. |
| `ui.right_pane_width` | `380` | Šířka pravého panelu, 280 až 760. |

### Sloupce Logu a sloupec commitů

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Sloupec Ref v Logu, 64 až 420. |
| `ui.column_widths_px.graph_w` | `180` | Sloupec Graf, 48 až 700. |
| `ui.column_widths_px.author_w` | `130` | Sloupec Autor, 72 až 400. |
| `ui.column_widths_px.date_w` | `132` | Sloupec Datum, 124 až 240. |
| `ui.column_widths_px.sha_w` | `72` | Sloupec SHA, 72 až 160. |
| `ui.column_widths_px.message_w` | chybí | Sloupec Zpráva v rozvržení Logu `scroll`, 80 až 4000, jakmile ho tam přetáhnete nebo přizpůsobíte; chybí-li, bere, co ostatní nechají. Rozvržení `fit` ho přeskočí. |
| `ui.commit_column` | `"auto"` | Sloupec commitů vedle zobrazení diffu, souboru nebo blame: `auto` (zobrazí se, když je okno dost široké), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Který seznam ukazuje: `file` (commity otevřeného souboru) nebo `all` (všechny commity, s grafem). |
| `ui.commit_column_widths_px` | prázdné | Přetažené šířky částí sloupce commitů podle názvu (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), 24 až 800; vynechaná část je automatická a neznámý název se zahodí. |

Sloupec Zpráva bere, co ostatní nechají, kromě rozvržení `scroll`, jakmile má
velikost. `ui.column_widths_px` drží šířky pro repozitář, který nemá vlastní
(viz níže).

## `[repos."<path>"]`

Co si okno pamatuje pro každý repozitář, pod jeho cestou: `column_widths_px` (stejných
pět klíčů jako [`ui.column_widths_px`](#sloupce-logu-a-sloupec-commitů), se stejnými
mezemi), tedy vlastní šířky sloupců Logu daného repozitáře. Bez nich repozitář používá
`ui.column_widths_px`. Přes `gitpoulpi config get|set` nedostupné.

## `[keybindings]`

Vlastní klávesové zkratky desktopového okna; upravuje je Nastavení > Klávesnice a myš
(karta **Klávesové zkratky**). Syntaxe a pravidla jsou stejná jako v `tui.toml`:
`[keybindings.<context>] <action> = "<chord>"`, seznam pro alternativy, `[]` zruší
přiřazení a odstranění řádku obnoví výchozí hodnoty.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Kontexty, identifikátory akcí, výchozí hodnoty a konflikty: [Klávesové zkratky](keybindings.md#přemapování).
