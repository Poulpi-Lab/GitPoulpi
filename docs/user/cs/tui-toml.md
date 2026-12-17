[English](../tui-toml.md) · **Čeština** · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Referenční příručka `tui.toml`

Každý klíč souboru `tui.toml`, jeho výchozí hodnota a co dělá: nastavení rozhraní terminálového UI. Kde soubor je, jak vzniká a jak se volí hodnota: [Referenční příručka konfigurace](config-reference.md). Společná nastavení jsou v [`config.toml`](config-toml.md).

V tabulkách **Restart** znamená, že se hodnota čte při spuštění; vše ostatní se
projeví okamžitě (nebo při dalším obnovení, fetch či zavření Nastavení).

## `[ui]` v `tui.toml`

**Log a graf**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (obrázek tam, kde ho terminál umí nakreslit, jinak znaky), `image`, `text`. **Restart.** |
| `ui.image_protocol` | `"auto"` | Jak se obrázky (graf, avatary) dostanou do terminálu: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = protokol Kitty v kitty, Ghostty, iTerm2 3.7.7 a novějším a v herdr s `kitty_graphics = true`; protokol iTerm2 ve WezTerm a Rio (průhlednost se míchá), starším iTerm2 a mintty (neprůhledné pozadí); sixel (sloupec grafu i avatary) ve Windows Terminal, foot, Tabby, Konsole, mlterm, v tmux, když terminál za ním sixel umí, a v každém terminálu, jehož odpověď při startu sixel uvádí (xterm spuštěný s `-ti vt340`, terminál VS Code se zapnutými obrázky); znaky v zellij, screen a neznámých terminálech. V tmux vyžadují obrázky kitty zde `kitty` plus `allow-passthrough on` ([Multiplexery](multiplexers.md)). Kde pseudokonzole terminálu obrázky zahazuje nebo špatně umisťuje (WezTerm 20240203, Rio a mintty ve Windows), použijte `ui.graph_renderer = "text"` ([Výběr terminálu](terminals.md#windows)). **Restart.** |
| `ui.theme` | `"system"` | Barevný motiv: vestavěný slug (`gitpoulpi theme list` vypíše všechny), slug souboru v `<config>/themes/`, nebo `system` (řídí se světlým či tmavým pozadím terminálu zjištěným při spuštění; stará hodnota `default` znamená totéž). `config set` odmítne neznámé názvy. Viz [Motivy](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta drah: `theme` (podle motivu) nebo libovolný název palety drah: `gitpoulpi`, `light`, `material`, `serie` a palety ostatních motivů. |
| `ui.graph_lane_background` | `"off"` | `off` nebo `row_tint` (slabý pruh barvy dráhy za grafem a lišta na jeho okraji). **Aplikace: Přepnout zbarvení řádků grafu** (`Ctrl+N Shift+Y`) ho přepíná; **Aplikace: Změnit barevný motiv grafu...** (`Ctrl+N Shift+T`) volí `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (jen s `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` a `right` kreslí sloupec; okno užší než 80 sloupců se vrátí na `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: zda dialog, který jste přesunuli nebo jemuž jste změnili velikost (tažením za záhlaví nebo okraje, nebo `Ctrl+N m`), drží své místo. Jedno nastavení pro všechny dialogy (každý si pod ním drží své vlastní místo a velikost): do zavření GitPoulpi (výchozí), na disku pro příští spuštění (všechny dialogy v jednom `dialog_geometry.txt` ve složce s daty), nebo vůbec (každý dialog se otevře na výchozím místě a ve výchozí velikosti). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: kde leží tlačítka podél panelu (vlevo, uprostřed, vpravo v řádku; nahoře, uprostřed, dole ve sloupci). |
| `ui.toolbar_pr_pinned` | `true` | Tlačítko pull requestu je připnuté na konci panelu nástrojů; `false` ho nechá plynout spolu s ostatními tlačítky. |
| `ui.statusbar_position` | `"bottom"` | `top` (nad kartami repozitářů) nebo `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (poslední řádek okna, pod stavovým řádkem) nebo `left` (sloupec u levého okraje; pod 80 sloupců zůstává nahoře). |
| `ui.graph_show_stashes` | `true` | Řádek pro každý stash v Logu. |
| `ui.ref_connector` | `true` | Tenká čára od štítku refu k jeho commitu. |
| `ui.column_resize` | `"line"` | Jak se chytá hranice sloupce v Logu, v Radaru a ve sloupci commitů zobrazení diff, Soubor a blame. `line`: každá hranice je jednobuňková mezera s malou značkou v záhlaví; dokud je ukazatel na hranici, v záhlaví nebo kdekoli dole v tabulce, vykreslí se přes celou výšku tenká akcentní čára a tažení odkudkoli z ní mění šířku. `header`: bez mezery a bez značky; rozsvítí se první znak buňky záhlaví za hranicí a tažení odtud mění šířku (jen v záhlaví). Klávesy pro změnu šířky a řádky v paletě jsou v obou režimech stejné. |
| `ui.ref_tree` | `true` | Seskupí větve a tagy podle `/` do složek v postranním panelu Refs (přepíná `y`). |
| `ui.tree_folders_first` | `true` | V zobrazení Strom v panelech souborů (Změny, podrobnosti, porovnání) složka vypisuje své podsložky před soubory; `false` zachová prosté pořadí cest. Plochý seznam se nemění (Nastavení > Log a graf). |
| `ui.graph_ghost_ref` | `true` | Sloupec Ref v Logu ukazuje vybledlou pilulku s názvem větve (jinak vzdálené větve), do které patří najetý commit, pokud commit nemá vlastní ref a ve sloupci je místo; nikdy tag. Smazaná větev se odvodí z předmětu slučovacího commitu, který ji sloučil, a kreslí se přeškrtnutě. Najetí na pilulku ukáže její druh. |
| `ui.reveal_on_ref_click` | `true` | Jedno kliknutí na ref (větev, tag, vzdálenou větev, stash) v panelu Refs posune Log na jeho commit a řádek krátce zvýrazní; výběr commitu se nezmění. |
| `ui.log_wip_counts_in_message` | `true` | Počty změn WIP ve zprávě WIP, když je sloupec Změny skrytý. |
| `ui.log_columns_layout` | `"fit"` | Jak Log rozkládá své sloupce. `fit`: každý viditelný sloupec se do panelu vejde přesně a pružný je jen `message`; když je panel úzký, celé sloupce ustoupí. `scroll`: sloupce si drží šířky (i `message`), nic neustupuje a tabulka se posouvá do stran, když je širší než panel. |
| `ui.log_column_widths_scroll` | prázdné | Zastaralé: šířky sloupců Logu jsou nově pro každý repozitář, v jeho `repo-state.toml` (`[log_columns]`, mapy `fit` a `scroll`, název -> buňky; `scroll` může obsahovat `message`, `fit` nikdy). Repozitář, který nemá nic uloženo, použije zastaralé `ui.log_column_widths` / `ui.log_column_widths_scroll`, pokud je máte, jinak se při prvním otevření přizpůsobí obsahu. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | prázdné | Zobrazené sloupce Logu (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) a jejich pořadí, zapisují se při skrytí nebo přetažení sloupce; sdílí je všechny repozitáře. `message` nelze skrýt. `ui.log_column_widths` je zastaralé (viz výše). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | prázdné | Části [sloupce commitů](interface-tour.md#sloupec-commitů) vedle diffu, samostatně a nezávisle na Logu: zobrazené části podle názvu (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; prázdné znamená dráhy, zprávu, autora a datum), jejich pořadí zleva doprava stejnými názvy (prázdné je právě vypsané pořadí; vynechaný název následuje v tomto pořadí) a přetažené šířky v buňkách pro každou část (vynechaná část je automatická); zapisují se, když části zvolíte, přesunete nebo jim nastavíte velikost. `message` nelze skrýt. Soubor relace zapsaný před vznikem těchto klíčů se do nich jednou načte. |
| `ui.sidebar_sections_hidden` | prázdné | Sekce levého panelu, které jste skryli (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`); zapisuje se z nabídky pod pravým tlačítkem na panelu nebo z palety. Alespoň jedna existující sekce zůstane vždy zobrazena. Toto je výchozí hodnota: každý repozitář může skrýt vlastní sekce (uložené v jeho souboru stavu) a tento klíč platí pro repozitář bez vlastní volby; zapíše ho *Použít pro všechny repozitáře*. |
| `ui.sidebar_sections_scope` | `"repository"` | Čí volba určuje sekce levého panelu: `repository` (každý repozitář má vlastní, `ui.sidebar_sections_hidden` je výchozí) nebo `global` (každý repozitář ukazuje `ui.sidebar_sections_hidden` a změna se zapíše tam). Přepínání nikdy neztratí žádnou ze sad: volby jednotlivých repozitářů zůstávají v jejich souborech stavu, dokud je zapnuto `global`. Nastavení: *Sekce levého panelu*. |
| `ui.language` | `"auto"` | Jazyk rozhraní: `auto` (národní prostředí systému, jinak angličtina), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Živě.** Přebíjí ho `GITPOULPI_LANG`. Jazyk, který v tomto sestavení není, zobrazuje angličtinu. Nastavuje ho i **Aplikace: Změnit jazyk...** (`Ctrl+N l`), se živým náhledem. Výstup CLI a MCP zůstává anglicky. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... zůstávají ve všech jazycích anglicky. `true`: slovník gitu zvoleného jazyka (francouzsky „remiser“, „étiquette“, „valider“...). **Živě.** |
| `ui.git_terms_english` | `false` | Jen ja, ko a zh-CN: zobrazí anglická slova gitu (stage, unstage, staged, unstaged...) místo jejich přepisu. Nemá účinek, dokud je `ui.translate_git_terms` `true`. **Živě.** |
| `ui.mouse_enabled` | `true` | `false` ponechá myš (a výběr textu) terminálu. **Restart.** |
| `ui.mouse_scroll_lines` | `3` | Řádků Logu na jedno cvaknutí kolečka, 1 až 20. **Restart.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` požádá terminál o klávesnicový protokol kitty (takže dorazí `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N`; jen Unix, tmux neodpovídá nikdy: viz [Multiplexery](multiplexers.md#tmux)); `off` nepožádá nikdy. **Restart.** |

**Avatary** (ve výchozím stavu vypnuty; jejich zapnutí odešle hash SHA-256
e-mailů autorů službě Gravatar a zeptá se vašeho připojeného účtu
GitHub/GitLab)

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (v kolečku commitu obrázkového grafu), `author` (ve sloupci Autor), `both` (obojí: kolečko commitu i sloupec Autor), `off`. Starý `ui.show_avatars` (`true`) se čte jako `author`, dokud `ui.avatars` chybí. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generovaný lokálně) nebo `initials`. Na terminálu bez protokolu obrázků se vždy použije odznak s iniciálami. |
| `ui.author_tooltip_avatar` | `false` | `true` zobrazí avatar autora v popisku buňky Autor v Logu (i obrázku v grafu), vedle jména a e-mailu; kde terminál neumí kreslit obrázky, místo něj náhradní avatar. Bez účinku, dokud je `ui.avatars` `off`. |

**Zobrazení diffu a editoru**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` nebo `split` (`m` v diffu). |
| `ui.diff_hunks_only` | `true` | `false` zobrazí celý soubor se změnami na svých místech (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): kreslí mezeru jako `·`, tabulátor jako `→` a konec řádku jako `¬`, tlumenou barvou, na řádcích diffu a zobrazení Soubor. Kopie vždy dá skutečný text. |
| `ui.diff_ignore_whitespace` | `false` | Ignorovat bílé znaky (nabídka `⋯` lišty diffu, `Shift+S`): odebraný řádek a přidaný řádek, kterým se stal, shodné po odebrání bílých znaků, se zobrazí jako jediný nezměněný řádek a hunk bez jiné změny zmizí. Vypnuto: změny jen v bílých znacích se zobrazí. |
| `ui.diff_word_wrap` | `false` | Zalamuje dlouhé řádky diffu (`w`; Nastavení > Diff a editor). |
| `ui.diff_intraline` | `true` | Vymaluje změněná slova změněného řádku silnějším pozadím (paleta `Diff: Přepnout zvýraznění změněných slov`; Nastavení > Diff a editor). |
| `ui.minimap` | `false` | Minimapa vedle posuvníku diffu a editoru (`M`). |
| `ui.text_cursor` | `"terminal"` | Kde se ukazuje kurzor aktivního textového pole: `terminal` tam umístí vlastní kurzor terminálu (blikající svislou čárku, takže se jím řídí nastavení kurzoru terminálu i okno s návrhy metody zadávání; skrytý, když klávesnici nemá žádné pole, a při ukončení obnovený na váš vlastní styl kurzoru), `drawn` vykreslí vlastní znak kurzoru GitPoulpi a kurzor terminálu nechá skrytý. Okamžitě. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` nebo `16`: kolika barvami se kreslí. `auto` je truecolor, kromě Apple Terminal (256), konzole Linuxu (16) a terminálů `*-256color` bez `COLORTERM` (256). Živě. Viz [Motivy](themes.md). |
| `ui.input_color` | `"theme"` | Pozadí textových polí: `theme` (vlastní z motivu), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Barva `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | AI composer commitů se otevře se soubory každého návrhu `expanded` (rozbalenými) nebo `collapsed` (sbalenými). |
| `ui.blame_side` | `"right"` | Na které straně zobrazení Blame je sloupec anotací (avatar, autor, stáří, shrnutí): `right` (výchozí) nebo `left`. |
| `ui.blame_width` | `46` | Šířka sloupce anotací v Blame v buňkách (24 až 90). Přetáhněte jeho okraj nebo stiskněte v zobrazení `<` / `>`; nová šířka se uloží sem. |
| `ui.pr_terminology` | `"auto"` | `auto` (Pull Request na GitHubu, Merge Request na GitLabu), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Skryje čip na panelu nástrojů s nejnovější žádostí o sloučení (pull nebo merge request) větve, která je právě v checkoutu, jakmile je zavřená nebo sloučená; místo něj se zobrazí tlumený čip „+ PR“ (založit novou), jako by větev žádnou neměla. `false`: čip vždy ukazuje nejnovější žádost bez ohledu na její stav. |

Přepínače diffu, které změníte uvnitř diffu, se zde okamžitě uloží a použijí se
ve všech diffech otevřených později.

**Formáty data**: `ui.date_format` (`"YYYY-MM-DD"`, sloupec s datem v Blame / Historii souboru),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, sloupec Datum v Logu) a
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, podrobnosti commitu, tooltip
Datum a *Kopírovat > Datum*). Tokeny: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (den v týdnu, plný / zkrácený) `HH` `mm` `ss`; cokoli jiného se
zkopíruje beze změny. Názvy měsíců a dnů v týdnu se řídí `ui.language` a měsíc
zapsaný za číslem dne je v genitivu, má-li jej daný jazyk (ruština, ukrajinština,
polština, čeština). Úsek `D MMMM YYYY` se v japonštině, čínštině a korejštině
zapisuje s rokem na prvním místě (`2024年3月5日`). `ui.date_locale` (`"system"`,
výchozí, nebo `"english"`) ponechá názvy anglicky bez ohledu na jazyk.

**Agenti, terminály a složka karty**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Okno vůbec přijímá `ui show` / `ui propose` od agentů (Nastavení > Agenti a MCP > *Povolit AI agentům ovládat zobrazení*). Vypnuto: žádný agent okno neovlivní. Viz [MCP a agenti](mcp-and-agents.md#zobrazování-věcí-uživateli). |
| `ui.launch` | `"off"` | Zda smí agent otevřít okno GitPoulpi, když žádné není otevřené: `off`, předvolba (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) nebo `custom`. |
| `ui.launch_command` | `""` | Šablona `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. Rozdělí se na argumenty, bez shellu. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (řada karet nabízí *Konec a cd sem*) nebo `auto` (každé ukončení změní složku shellu a nová karta spustí výchozí položku *Otevřít v*). Viz [Sledování složky karty](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | Terminál, ve kterém zástupce na ploše (Nastavení > Spouštěč) a znovuspuštění ve Windows spouštějí GitPoulpi. `auto` vybírá z nainstalovaných (Windows: Windows Terminal, jinak WezTerm, Alacritty, běžná konzole; Linux: `xdg-terminal-exec`, jinak první nalezený terminál; macOS: iTerm2, Ghostty, WezTerm nebo kitty, jsou-li nainstalovány, jinak Terminal), `default` je terminál systému, nebo id terminálu, například `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Jen Windows: když se exe spustí dvojklikem ve vlastní konzoli, GitPoulpi se znovu otevře v `ui.launch_terminal` a skončí. Terminál, který exe spouští přímo (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`), je také vlastní konzole, ale ne klasické okno konzole: nikdy se znovu nespouští. Vypnuto: zůstane v té konzoli. |
| `ui.reuse_window` | `true` | Kliknutí na zástupce GitPoulpi (`gitpoulpi launch`) zobrazí okno už otevřeného GitPoulpi místo spuštění dalšího. Vypnuto: každé kliknutí spustí nové okno. |


### Obrázky

| Klíč | Výchozí | Význam |
|---|---|---|
| `ui.image_view` | `true` | Zobrazí binární soubor, který je obrázkem (PNG, JPEG, GIF, WebP, BMP, ...), jako obrázek v zobrazení Diff a v zobrazení Soubor. Vypnuto: prosté upozornění na binární soubor. |
| `ui.image_view_max_mib` | `32` | Obrázky větší než tato hodnota (MiB) se nedekódují; místo nich se zobrazí informační karta. |
| `ui.image_view_max_unit` | `"auto"` | Jednotka, v níž Nastavení ukazuje limit: `mib`, `gib` (1024 MiB) nebo `auto`. Jen zobrazení: limit je vždy `image_view_max_mib` MiB, 1 až 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | V terminálu bez protokolu obrázků: `halfblock` (barevné znaky půlbloků) nebo `card` (jen informační karta). |
| `ui.image_view_pixelated_from` | `"2x"` | Přiblížení, od kterého zvětšení ukazuje čtvercové pixely místo vyhlazení: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Panely před a po sdílejí jedno přiblížení a jednu polohu posunu. |

**Zatím se nepoužívá** (přijímá se, ukládá se, ale nic je nečte):
`ui.graph_colorization` (odstraněno z Nastavení;
při načtení se stále přijímá), `ui.date_word_format` (odstraněno z Nastavení;
při načtení se stále přijímá). Starý `ui.diff_view_mode`
se jednou přečte jako `diff_layout` / `diff_hunks_only`.
Starý `ui.diff_show_whitespace` (který znamenal „zobrazit změny jen v bílých
znacích“) se čte jako `diff_ignore_whitespace = true`, když má hodnotu `false` a
soubor sám nenastavuje `diff_ignore_whitespace`; nikdy nezapne symboly a nikdy se
nepřepisuje. Jeho proměnná prostředí `GITPOULPI_UI_DIFF_SHOW_WHITESPACE` se čte
stejně.

## `[merge]`

Soubor: `tui.toml`.

Editor konfliktů merge ([Řešení konfliktů merge](merge-conflicts.md)). Zobrazuje ho Nastavení > Diff a editor.

| Klíč | Výchozí | Význam |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | Šířka oblasti editoru ve sloupcích, od které se A a B zobrazují vedle sebe (dlouhé řádky se posouvají do stran: Shift+kolečko, Shift+šipky). Při menší šířce zobrazuje vždy jednu stranu za kartami. `40` je nejnižší hodnota, `0` znamená vždy vedle sebe (upozornění pod 40 sloupců zůstává). Editor při otevření skrývá panely Refs a Stav, takže jeho oblastí je obvykle celé okno. |

## `[keybindings]`

Soubor: `tui.toml`.

Přiřazuje zkratky TUI znovu; upravuje je Nastavení > Klávesnice a myš.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # default Ctrl+G
nav_prefix = "Alt+n"             # default Ctrl+N
settings   = ["Ctrl+,", "F2"]    # a list = alternatives
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # the key pressed after the git prefix
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; hodnota nahradí výchozí klávesy
akce, odstranění řádku je obnoví. Akordy: `Ctrl+Shift+N`, `Alt+n`, `F2`,
`PageDown`, `Space`, `,`, `P` (= `Shift+p`). Chybný záznam nikdy nic neblokuje:
TUI ho ignoruje, ponechá výchozí a oznámí to ve stavovém řádku.
`[keybindings.sequence]` přiřazuje klávesy vašim [`[[sequences]]`](config-toml.md#sequences) podle id.
Kontexty, id akcí, výchozí hodnoty a pravidla konfliktů: [Klávesové zkratky](keybindings.md).
