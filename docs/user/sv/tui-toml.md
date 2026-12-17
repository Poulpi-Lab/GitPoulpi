[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · **Svenska** · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Referens för `tui.toml`

Varje nyckel i `tui.toml`, dess standardvärde och vad den gör: terminalgränssnittets inställningar. Var filen finns, hur den skapas och hur ett värde väljs: [Konfigurationsreferens](config-reference.md). De gemensamma inställningarna finns i [`config.toml`](config-toml.md).

I tabellerna betyder **Omstart** att värdet läses vid start; allt annat gäller direkt
(eller vid nästa uppdatering, fetch eller när Inställningar stängs).

## `[ui]` i `tui.toml`

**Log & graf**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (en bild där terminalen kan rita en, tecken annars), `image`, `text`. **Omstart.** |
| `ui.image_protocol` | `"auto"` | Hur bilder (graf, avatarer) når terminalen: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = Kitty-protokollet i kitty, Ghostty, iTerm2 3.7.7 eller nyare och en herdr med `kitty_graphics = true`; iTerm2-protokollet i WezTerm och Rio (transparens blandas), äldre iTerm2 och mintty (ogenomskinlig bakgrund); sixel (grafkolumnen och avatarerna) i Windows Terminal, foot, Tabby, Konsole, mlterm, i tmux när terminalen bakom tar sixel och i varje terminal vars svar vid start nämner sixel (en xterm startad med `-ti vt340`, en VS Code-terminal med bilder på); tecken i zellij, screen och okända terminaler. I tmux kräver kitty-bilder `kitty` här plus `allow-passthrough on` ([Multiplexers](multiplexers.md)). Där terminalens pseudokonsol tappar eller felplacerar bilder (WezTerm 20240203, Rio och mintty på Windows) använd `ui.graph_renderer = "text"` ([Välja terminal](terminals.md#windows)). **Omstart.** |
| `ui.theme` | `"system"` | Färgtemat: en inbyggd slug (`gitpoulpi theme list` listar alla), sluggen för en fil i `<config>/themes/`, eller `system` (följer terminalens ljusa eller mörka bakgrund, avläst vid start; det gamla värdet `default` betyder detsamma). `config set` avvisar okända namn. Se [Teman](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Spårpalett: `theme` (följ temat) eller vilket spårpalettnamn som helst: `gitpoulpi`, `light`, `material`, `serie` och de andra temans paletter. |
| `ui.graph_lane_background` | `"off"` | `off` eller `row_tint` (ett svagt band i spårfärgen bakom grafen, plus en stapel vid dess kant). **App: Växla radfärgning i grafen** (`Ctrl+N Shift+Y`) växlar den; **App: Byt färgtema för grafen...** (`Ctrl+N Shift+T`) väljer `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (bara med `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` och `right` ritar en kolumn; ett fönster smalare än 80 kolumner faller tillbaka på `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: om en dialogruta du flyttat eller ändrat storlek på (dra i titelraden eller kanterna, eller `Ctrl+N m`) behåller sin plats. En inställning för alla dialogrutor (var och en behåller sin egen plats och storlek): tills GitPoulpi stängs (standard), på disk till nästa start (alla dialogrutor i den enda filen `dialog_geometry.txt` i datamappen) eller inte alls (varje dialogruta öppnas på sin standardplats och i sin standardstorlek). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: var knapparna sitter längs verktygsfältet (vänster, mitten, höger i en rad; överst, mitten, nederst i en kolumn). |
| `ui.toolbar_pr_pinned` | `true` | Pull request-knappen är fäst längst bort i verktygsfältet; `false` låter den flöda med de andra knapparna. |
| `ui.statusbar_position` | `"bottom"` | `top` (ovanför repositoryfliken) eller `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (fönstrets sista rad, under statusraden) eller `left` (en kolumn vid vänsterkanten; under 80 kolumner stannar den överst). |
| `ui.graph_show_stashes` | `true` | En rad per stash i Log. |
| `ui.ref_connector` | `true` | En tunn linje från en ref-pill till dess commit. |
| `ui.column_resize` | `"line"` | Hur en kolumngräns greppas i Log, Radar och commit-kolumnen i diff-, fil- och blame-vyerna. `line`: varje gräns är ett mellanrum på en cell med en liten markering i rubriken; medan pekaren står på gränsen, i rubriken eller var som helst nedåt i tabellen, ritas en tunn accentlinje över hela höjden och en dragning från var som helst längs den ändrar storlek. `header`: inget mellanrum och ingen markering; första tecknet i rubrikcellen efter gränsen lyses upp och en dragning därifrån ändrar storlek (bara i rubriken). Tangentbordets storlekstangenter och palettens rader är desamma i båda lägena. |
| `ui.ref_tree` | `true` | Gruppera grenar och taggar på `/` i mappar i Refs-sidofältet (`y` växlar). |
| `ui.tree_folders_first` | `true` | I trädvyn i filrutorna (Ändringar, detaljer, jämförelse) listar en mapp sina undermappar före sina filer; `false` behåller den vanliga sökvägsordningen. Den platta listan är oförändrad (Inställningar > Log & graf). |
| `ui.graph_ghost_ref` | `true` | Log-vyns Ref-kolumn visar ett bleknat piller med namnet på den gren (annars fjärrgren) som en commit som pekas på tillhör, när commiten saknar egen ref och kolumnen har plats; aldrig en tagg. En borttagen gren härleds ur ämnesraden på den merge-commit som slog ihop den och ritas genomstruken. När du pekar på pillret visas dess typ. |
| `ui.reveal_on_ref_click` | `true` | Ett enkelklick på en ref (gren, tag, remote-gren, stash) i Refs-rutan rullar Log till dess commit och blinkar raden; commit-markeringen flyttas inte. |
| `ui.log_wip_counts_in_message` | `true` | WIP-antal ändringar i WIP-meddelandet medan kolumnen Ändringar är dold. |
| `ui.log_columns_layout` | `"fit"` | Hur Log lägger ut sina kolumner. `fit`: varje synlig kolumn ryms exakt i rutan och bara `message` är flexibel; när rutan är smal viker sig hela kolumner. `scroll`: kolumnerna behåller sina bredder (`message` också), inget viker sig, och tabellen rullar i sidled när den är bredare än rutan. |
| `ui.log_column_widths_scroll` | tom | Äldre: Logs kolumnbredder gäller nu per repository, i dess `repo-state.toml` (`[log_columns]`, mapparna `fit` och `scroll`, namn -> celler; `scroll` kan innehålla `message`, `fit` aldrig). Ett repository utan sparade bredder använder de äldre `ui.log_column_widths` / `ui.log_column_widths_scroll` om du har dem, annars anpassas det efter sitt innehåll vid första öppningen. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | tom | Log-kolumnerna (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) som visas och deras ordning, skrivs när du döljer eller drar en kolumn; gemensamt för alla repositoryn. `message` kan inte döljas. `ui.log_column_widths` är äldre (se ovan). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | tom | Delarna i [commit-kolumnen](interface-tour.md#commit-kolumnen) bredvid en diff, för sig och skilda från Logs: de visade delarna med namn (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; tom betyder spår, meddelande, författare och datum), deras ordning från vänster till höger med samma namn (tom är ordningen just nämnd; ett utelämnat namn följer i den ordningen) och de dragna bredderna i celler per del (en del som utelämnas är automatisk), skrivs när du väljer, flyttar eller ändrar storlek på delarna. `message` kan inte döljas. En sessionsfil som skrevs innan nycklarna fanns läses en gång in i dem. |
| `ui.sidebar_sections_hidden` | tom | Sektionerna i vänsterpanelen som du dolt (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), skrivs från panelens högerklicksmeny eller paletten. Minst en befintlig sektion visas alltid. Detta är standarden: varje repository kan dölja egna avsnitt (sparas i dess tillståndsfil) och nyckeln gäller för ett repository utan eget val; *Använd för alla repositories* skriver den. |
| `ui.sidebar_sections_scope` | `"repository"` | Vems val avsnitten i vänsterpanelen är: `repository` (varje repository behåller sitt eget, med `ui.sidebar_sections_hidden` som standard) eller `global` (alla repositories visar `ui.sidebar_sections_hidden`, och en ändring skrivs dit). Att växla förlorar aldrig någon av uppsättningarna: valen per repository ligger kvar i deras tillståndsfiler medan `global` är på. Inställningar: *Avsnitt i sidopanelen*. |
| `ui.language` | `"auto"` | Gränssnittets språk: `auto` (systemets språk, annars engelska), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Direkt.** `GITPOULPI_LANG` åsidosätter det. Ett språk som inte finns i det här bygget visar engelska. **App: Byt språk...** (`Ctrl+N l`) ställer också in det, med live-förhandsvisning. CLI- och MCP-utdata förblir på engelska. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... förblir engelska i alla språk. `true`: det valda språkets git-ordförråd (franska ”remiser”, ”étiquette”, ”valider”...). **Direkt.** |
| `ui.git_terms_english` | `false` | Bara ja, ko och zh-CN: visa de engelska git-orden (stage, unstage, staged, unstaged...) i stället för deras transkription. Ingen effekt medan `ui.translate_git_terms` är `true`. **Direkt.** |
| `ui.mouse_enabled` | `true` | `false` lämnar musen (och textmarkering) åt terminalen. **Omstart.** |
| `ui.mouse_scroll_lines` | `3` | Log-rader per hjulsteg, 1 till 20. **Omstart.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` frågar terminalen efter kitty-tangentbordsprotokollet (så att `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` kommer fram; bara Unix, tmux svarar aldrig: se [Multiplexers](multiplexers.md#tmux)); `off` frågar aldrig. **Omstart.** |

**Avatarer** (av som standard; att slå på dem skickar en SHA-256-hash av författarnas
e-postadresser till Gravatar, och frågar ditt anslutna GitHub-/GitLab-konto)

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (i commit-cirkeln i bildgrafen), `author` (i kolumnen Författare), `both` (båda: commit-cirkeln och kolumnen Författare), `off`. Den gamla `ui.show_avatars` (`true`) läses fortfarande som `author` medan `ui.avatars` saknas. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (genereras lokalt) eller `initials`. På en terminal utan bildprotokoll används alltid initialmärket. |
| `ui.author_tooltip_avatar` | `false` | `true` visar författarens avatar i tooltipen för Loggens Författare-cell (och för bilden i grafen), bredvid namn och e-post; där terminalen inte kan rita bilder visas avatarreserven i stället. Ingen effekt så länge `ui.avatars` är `off`. |

**Diff- och redigerarvisning**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` eller `split` (`m` i en diff). |
| `ui.diff_hunks_only` | `true` | `false` visar hela filen med ändringarna på plats (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): ritar ett mellanslag som `·`, en tabb som `→` och radslutet som `¬`, i en dämpad färg, på raderna i diffen och filvyn. En kopia ger alltid den verkliga texten. |
| `ui.diff_ignore_whitespace` | `false` | Ignorera blanksteg (diff-fältets meny `⋯`, `Shift+S`): en borttagen rad och den tillagda rad den blev, lika när blankstegen tagits bort, visas som en enda oförändrad rad, och en hunk utan annan ändring försvinner. Av: ändringar med bara blanksteg visas. |
| `ui.diff_word_wrap` | `false` | Bryt långa diff-rader (`w`; Inställningar > Diff & redigerare). |
| `ui.diff_intraline` | `true` | Måla de ändrade orden i en ändrad rad med en starkare bakgrund (paletten `Diff: Växla markering av ändrade ord`; Inställningar > Diff & redigerare). |
| `ui.minimap` | `false` | En minikarta bredvid rullningslisten i diffen och redigeraren (`M`). |
| `ui.text_cursor` | `"terminal"` | Var skrivpositionen i ett fokuserat textfält visas: `terminal` placerar terminalens egen markör där (ett blinkande streck, så terminalens markörinställningar och en inmatningsmetods kandidatfönster följer med; dold när inget fält har tangentbordet och återställd till din egen markörstil vid avslut), `drawn` ritar GitPoulpis egen markörglyf och håller terminalmarkören dold. Direkt. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` eller `16`: hur många färger som ritas med. `auto` är truecolor utom i Apple Terminal (256), Linux-konsolen (16) och `*-256color`-terminaler utan `COLORTERM` (256). Direkt. Se [Teman](themes.md). |
| `ui.input_color` | `"theme"` | Textfältens bakgrund: `theme` (temats egen), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Färgen `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | AI-commit-composern öppnas med varje förslags filer `expanded` eller `collapsed`. |
| `ui.blame_side` | `"right"` | Vilken sida av Blame-vyn som bär annoteringskolumnen (avatar, författare, ålder, sammanfattning): `right` (standard) eller `left`. |
| `ui.blame_width` | `46` | Blames annoteringskolumns bredd i celler (24 till 90). Dra dess kant eller tryck `<` / `>` i vyn; den nya bredden sparas här. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request på GitHub, merge request på GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Döljer verktygsradens chip för den utcheckade grenens senaste pull request eller merge request när den är stängd eller mergad; den dämpade chipen "+ PR" (starta en ny) visas i stället, som om grenen inte hade någon. `false`: chipen visar alltid den senaste begäran, oavsett tillstånd. |

De diff-växlare du ändrar inne i en diff sparas här direkt och används av varje diff
som öppnas efteråt.

**Datum**: `ui.date_format` (`"YYYY-MM-DD"`, Blame / Filhistorik-datumkolumnen),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, Logs Datum-kolumn) och
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, commit-detaljerna, Datum-tooltipen
och *Kopiera > Datum*). Tokens: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (veckodag, hel / förkortad) `HH` `mm` `ss`; allt annat kopieras som det
är. Månads- och veckodagsnamn följer `ui.language`, och en månad skriven efter ett
dagsnummer är genitivformen där språket har en (ryska, ukrainska, polska, tjeckiska).
En `D MMMM YYYY`-sekvens skrivs med året först på japanska, kinesiska och koreanska
(`2024年3月5日`). `ui.date_locale` (`"system"`, standard, eller `"english"`) håller
namnen engelska oavsett språk.

**Agenter, terminaler och flikens mapp**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Fönstret tar överhuvudtaget emot `ui show` / `ui propose` från agenter (Inställningar > Agenter & MCP > *Låt AI-agenter styra vyn*). Av, ingen agent når det. Se [MCP och agenter](mcp-and-agents.md#att-visa-saker-för-användaren). |
| `ui.launch` | `"off"` | Om en agent får öppna ett GitPoulpi-fönster när inget är öppet: `off`, en förinställning (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) eller `custom`. |
| `ui.launch_command` | `""` | Mallen `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. Delas upp i argument, inget skal. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (flikraden erbjuder *Avsluta, cd hit*) eller `auto` (varje avslut byter skalets mapp, och en ny flik kör standardposten i *Öppna i*). Se [Följa den aktiva flikens mapp](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | Terminalen som skrivbordsgenvägarna (Inställningar > Startare) och omstarten på Windows startar GitPoulpi i. `auto` väljer bland det som är installerat (Windows: Windows Terminal, annars WezTerm, Alacritty, den vanliga konsolen; Linux: `xdg-terminal-exec`, annars den första terminal som hittas; macOS: iTerm2, Ghostty, WezTerm eller kitty om de är installerade, annars Terminal), `default` är operativsystemets egen, eller ett terminal-id som `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Endast Windows: när exe-filen startas med dubbelklick i en egen konsol öppnar GitPoulpi sig igen i `ui.launch_terminal` och avslutas. En terminal som kör exe-filen direkt (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) är också en egen konsol, men inte ett klassiskt konsolfönster: den startas aldrig om. Av: den stannar i den konsolen. |
| `ui.reuse_window` | `true` | Ett klick på en GitPoulpi-genväg (`gitpoulpi launch`) visar fönstret för en GitPoulpi som redan är öppen i stället för att starta en till. Av: varje klick startar ett nytt fönster. |

### Bilder

| Nyckel | Standard | Betydelse |
|---|---|---|
| `ui.image_view` | `true` | Visa en binärfil som är en bild (PNG, JPEG, GIF, WebP, BMP, ...) som en bild i Diff-vyn och filvyn. Av: det vanliga binärmeddelandet. |
| `ui.image_view_max_mib` | `32` | Bilder större än detta (MiB) avkodas inte; ett infokort visas i stället. |
| `ui.image_view_max_unit` | `"auto"` | Enheten som Inställningar visar gränsen i: `mib`, `gib` (1024 MiB) eller `auto`. Bara visning: gränsen är alltid `image_view_max_mib` MiB, 1 till 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | På en terminal utan bildprotokoll: `halfblock` (färgade halvblockstecken) eller `card` (bara infokort). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom från vilken förstoring visar fyrkantiga pixlar i stället för utjämning: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Före- och efter-rutorna delar en zoom och rullningsposition. |

**Används inte ännu** (accepteras, sparas, men inget läser dem):
`ui.graph_colorization` (borttagna från Inställningar;
accepteras fortfarande vid inläsning), `ui.date_word_format` (borttagen från
Inställningar; accepteras fortfarande vid inläsning). Den gamla `ui.diff_view_mode`
läses en gång som `diff_layout` / `diff_hunks_only`.
Den gamla `ui.diff_show_whitespace` (som betydde "visa ändringar med bara
blanksteg") läses som `diff_ignore_whitespace = true` när den är `false` och
filen inte själv sätter `diff_ignore_whitespace`; den slår aldrig på symbolerna
och skrivs aldrig om. Dess miljövariabel `GITPOULPI_UI_DIFF_SHOW_WHITESPACE`
läses på samma sätt.

## `[merge]`

Fil: `tui.toml`.

Merge-konfliktredigeraren ([Lösa merge-konflikter](merge-conflicts.md)). Inställningar > Diff & redigerare visar den.

| Nyckel | Standard | Betydelse |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | Bredden, i kolumner, på redigerarens yta från vilken A och B visas sida vid sida (långa rader rullar i sidled: Shift+hjul, Shift+piltangenter). Smalare visar den en sida i taget bakom flikar. `40` är lägsta värde, `0` betyder alltid sida vid sida (meddelandet under 40 kolumner finns kvar). Redigeraren döljer panelerna Refs och Status medan den är öppen, så dess yta är oftast hela fönstret. |

## `[keybindings]`

Fil: `tui.toml`.

Binder om TUI:ts genvägar; Inställningar > Tangentbord & mus redigerar den.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # standard Ctrl+G
nav_prefix = "Alt+n"             # standard Ctrl+N
settings   = ["Ctrl+,", "F2"]    # en lista = alternativ
tab_menu   = []                  # obunden

[keybindings.git_prefix]         # tangenten som trycks efter git-prefixet
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; ett värde ersätter den åtgärdens
standardvärden, och att ta bort raden återställer dem. Tangentkombinationer:
`Ctrl+Shift+N`, `Alt+n`, `F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). En dålig post
blockerar aldrig något: TUI:t ignorerar den, behåller standardvärdet och säger det på
statusraden. `[keybindings.sequence]` binder dina [`[[sequences]]`](config-toml.md#sequences) via id. Områden, åtgärds-id:n, standardvärden och konfliktreglerna:
[Kortkommandon](keybindings.md).
