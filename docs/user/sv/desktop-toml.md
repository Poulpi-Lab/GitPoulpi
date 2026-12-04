[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · **Svenska** · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Referens för `desktop.toml`

Varje nyckel i `desktop.toml`, dess standardvärde och vad den gör: gränssnittsinställningarna för [GitPoulpi Desktop](../desktop.md). Var filen finns och hur ett värde väljs: [Konfigurationsreferens](config-reference.md). De gemensamma inställningarna finns i [`config.toml`](config-toml.md); terminalgränssnittet har en egen kopia av gränssnittsinställningarna i [`tui.toml`](tui-toml.md).

Bara skrivbordsfönstret skriver den här filen. Utan den startar fönstret med de inbyggda standardvärdena: filen kopieras aldrig från `tui.toml`. Från CLI:t heter nycklarna `desktop.ui.<nyckel>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` visar filen som `desktop_file`, och variabeln `GITPOULPI_DESKTOP_UI_<NYCKEL>` ersätter en nyckel för en körning. En ändring som görs utifrån (en textredigerare, CLI:t) gäller inom en sekund.

I tabellerna betyder **Omstart** att värdet läses vid start; allt annat gäller direkt
(eller vid nästa uppdatering, fetch eller när Inställningar stängs).

## `[ui]` i `desktop.toml`

De här nycklarna har samma namn, värden och betydelse som i `tui.toml`, och samma standardvärden utom `ui.avatars`. Varje gränssnitt har sitt eget värde.

**Log & graf**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.theme` | `"system"` | Färgtemat: en inbyggd slug (`gitpoulpi theme list` listar alla), sluggen för en fil i `<config>/themes/`, eller `system` (GitPoulpi Dark eller Light efter systemets utseende, som följs direkt). Se [Teman](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Spårpalett: `theme` (följ temat) eller namnet på valfri spårpalett. |
| `ui.graph_lane_background` | `"off"` | `off` eller `row_tint` (ett svagt band i spårets färg bakom grafen, plus en stapel vid kanten). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (bara med `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` och `right` ritar en kolumn. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: var knapparna sitter längs verktygsraden. |
| `ui.toolbar_pr_pinned` | `true` | Pull request-knappen är fäst längst ut på verktygsraden; `false` låter den följa med de andra knapparna. |
| `ui.statusbar_position` | `"bottom"` | `top` (ovanför repository-flikarna) eller `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` eller `left` (en kolumn vid vänsterkanten). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: en dialog som du har flyttat eller ändrat storlek på behåller sin plats tills GitPoulpi stängs (standard), på disk till nästa start, eller inte alls. |
| `ui.graph_show_stashes` | `true` | En rad per stash i loggen. |
| `ui.ref_connector` | `true` | En tunn linje från en ref-etikett till dess commit. |
| `ui.column_resize` | `"line"` | Hur en kolumngräns greppas i loggen, Radarn och commit-kolumnen: `line` (en linje markerar gränsen över hela höjden och ett drag var som helst längs den ändrar bredden) eller `header` (drag bara från rubriken). |
| `ui.ref_tree` | `true` | Grupperar grenar och taggar på `/` i mappar i Refs-sidofältet. |
| `ui.tree_folders_first` | `true` | I trädvyn i filpanelerna listar en mapp sina undermappar före sina filer; `false` behåller den vanliga sökvägsordningen. |
| `ui.graph_ghost_ref` | `true` | Loggens Ref-kolumn visar en blek etikett med grenen som en commit under pekaren hör till, när den commiten saknar egen ref. |
| `ui.reveal_on_ref_click` | `true` | Ett enkelklick på en ref i Refs-panelen rullar loggen till dess commit och får raden att blinka; markeringen flyttas inte. |
| `ui.log_wip_counts_in_message` | `true` | WIP-ändringsräknare i WIP-meddelandet medan kolumnen Ändringar är dold. |
| `ui.log_columns_layout` | `"fit"` | `fit`: varje synlig kolumn ryms i panelen och bara `message` anpassar sig. `scroll`: kolumnerna behåller sin bredd och tabellen rullar i sidled när den är bredare än panelen. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | tom | Loggens kolumner (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) som visas och deras ordning, skrivna när du döljer eller drar en kolumn. `message` kan inte döljas. Bredderna finns i [`ui.column_widths_px`](#log-kolumner-och-commit-kolumnen). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | tom | Delarna i [commit-kolumnen](interface-tour.md#commit-kolumnen) bredvid en diff, skilda från loggens: de visade delarna efter namn (tom: spår, meddelande, författare och datum) och deras ordning. `message` kan inte döljas. Bredderna finns i [`ui.commit_column_widths_px`](#log-kolumner-och-commit-kolumnen). |
| `ui.sidebar_sections_hidden` | tom | Avsnitten i vänsterpanelen som du har dolt (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). Standardvärdet för ett repository utan eget val. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (varje repository behåller sitt eget val) eller `global` (varje repository visar `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | Gränssnittets språk: `auto` (systemets språk, annars engelska), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Direkt.** `GITPOULPI_LANG` och `--lang` går före. |
| `ui.translate_git_terms` | `false` | `true`: det valda språkets git-ordförråd i stället för de engelska orden. **Direkt.** |
| `ui.git_terms_english` | `false` | Bara ja, ko och zh-CN: de engelska git-orden i stället för deras transkription. Ingen effekt så länge `ui.translate_git_terms` är `true`. **Direkt.** |

**Avatarer** (att slå på dem skickar en SHA-256-hash av författarnas e-postadresser till
Gravatar och frågar ditt anslutna GitHub/GitLab-konto)

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (i grafens commit-cirkel), `author` (i kolumnen Författare), `off`. Skrivbordets standard är `graph`; terminalgränssnittets är `off`. Det gamla `ui.show_avatars` (`true`) läses som `author` så länge `ui.avatars` saknas. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (skapas lokalt) eller `initials`. |

**Visning av diff och redigerare**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` eller `split`. |
| `ui.diff_hunks_only` | `true` | `false` visar hela filen med ändringarna på plats. |
| `ui.diff_show_whitespace` | `true` | Visa ändringar som bara gäller blanksteg. |
| `ui.diff_word_wrap` | `false` | Radbryt långa diff-rader. |
| `ui.diff_intraline` | `true` | Färga de ändrade orden på en ändrad rad med en starkare bakgrund. |
| `ui.minimap` | `false` | En minikarta bredvid rullningslisten i diffen och redigeraren. |
| `ui.input_color` | `"theme"` | Textfältens bakgrund: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Färgen för `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | AI-commitkompositören öppnas med varje förslags filer `expanded` eller `collapsed`. |
| `ui.blame_side` | `"right"` | Vilken sida av Blame-vyn som har annoteringskolumnen: `right` eller `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request på GitHub, merge request på GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Döljer verktygsradens chip för den utcheckade grenens senaste begäran när den är stängd eller mergad; den dämpade chipen "+ PR" visas i stället. |

Diff-växlarna som du ändrar i en diff sparas här direkt.

**Datum**: `ui.date_format` (`"YYYY-MM-DD"`, datumkolumnen i Blame / Filhistorik),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, loggens Datum-kolumn) och
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, commit-detaljerna). Symbolerna är
desamma som i [`tui.toml`](tui-toml.md#ui-i-tuitoml). `ui.date_locale` (`"system"`,
standard, eller `"english"`) håller månads- och veckodagsnamn på engelska oavsett språk.

**Agenter och fönster**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Fönstret tar emot `ui show` / `ui propose` från agenter. Se [MCP och agenter](mcp-and-agents.md#att-visa-saker-för-användaren). |
| `ui.reuse_window` | `true` | En andra start med en mapp öppnar den som en flik i fönstret som redan är öppet och tar fram det fönstret. Av: varje start öppnar ett nytt fönster. |

**Bilder**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.image_view` | `true` | Visa en binärfil som är en bild som en bild i Diff-vyn och Filvyn. |
| `ui.image_view_max_mib` | `32` | Större bilder (MiB, 1 till 1024) avkodas inte; ett infokort visas i stället. |
| `ui.image_view_max_unit` | `"auto"` | Enheten som Inställningar visar gränsen i: `mib`, `gib` eller `auto`. Bara visning. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom från vilken förstoring visar fyrkantiga pixlar i stället för utjämning: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Panelerna före och efter delar zoom och rullningsposition. |

**Behålls men läses inte av skrivbordsfönstret**: `ui.graph_colorization` (godtas vid
inläsning, inget läser den) och `ui.tab_dir_follow` (att följa flikens mapp kräver ett
skal runt GitPoulpi, vilket ett skrivbordsfönster inte har).

## Nycklar bara för skrivbordet

De här `[ui]`-nycklarna finns bara i `desktop.toml`. Storlekar och positioner anges i
logiska pixlar (de skalas med zoomen). Ett värde utanför intervallet i filen dras in i
sitt intervall när det läses; `gitpoulpi config set desktop.ui.<nyckel>` vägrar i stället.

### Menyrad och zoom

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `auto`: menyraden är dold tills du trycker på `Alt` eller `F10`. `always`: alltid synlig. Inställningar > Utseende > **Menyrad**. |
| `ui.zoom_percent` | `100` | Zoomen för hela fönstret (gränssnittets skala och teckenstorlek), 50 till 300. `Ctrl+Plus`, `Ctrl+Minus` och `Ctrl+0` ändrar den. Inställningar > Utseende > **Zoom (%)**. |

### Fönster och paneler

Skrivs när du flyttar, ändrar storlek på eller maximerar fönstret, eller drar en avdelare.

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | Fönstrets storlek, från 900 x 560 upp till 16000 x 16000. **Omstart.** |
| `ui.window_x`, `ui.window_y` | saknas | Fönstrets övre vänstra hörn, -32000 till 32000. Saknas de placerar fönsterhanteraren fönstret. **Omstart.** |
| `ui.window_maximized` | `false` | Fönstret öppnas maximerat. **Omstart.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Om Refs-sidofältet och den högra panelen visas. |
| `ui.left_pane_width` | `260` | Refs-sidofältets bredd, 180 till 520. |
| `ui.right_pane_width` | `380` | Den högra panelens bredd, 280 till 760. |

### Log-kolumner och commit-kolumnen

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Loggens Ref-kolumn, 64 till 420. |
| `ui.column_widths_px.graph_w` | `180` | Kolumnen Graf, 48 till 700. |
| `ui.column_widths_px.author_w` | `130` | Kolumnen Författare, 72 till 400. |
| `ui.column_widths_px.date_w` | `132` | Kolumnen Datum, 124 till 240. |
| `ui.column_widths_px.sha_w` | `72` | Kolumnen SHA, 72 till 160. |
| `ui.commit_column` | `"auto"` | Commit-kolumnen bredvid en diff-, fil- eller blame-vy: `auto` (visas när fönstret är tillräckligt brett), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Vilken lista den visar: `file` (den öppna filens commits) eller `all` (alla commits, med grafen). |
| `ui.commit_column_widths_px` | tom | De dragna bredderna för commit-kolumnens delar, efter namn (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), 24 till 800; en utelämnad del är automatisk och ett okänt namn tas bort. |

Kolumnen Meddelande tar det som de andra lämnar. `ui.column_widths_px` innehåller
bredderna för ett repository som saknar egna (se nedan).

## `[repos."<path>"]`

Det som fönstret minns per repository, under repositoryts sökväg: `column_widths_px`
(samma fem nycklar som [`ui.column_widths_px`](#log-kolumner-och-commit-kolumnen), med
samma gränser), repositoryts egna kolumnbredder i loggen. Utan dem använder repositoryt
`ui.column_widths_px`. Går inte att nå med `gitpoulpi config get|set`.

## `[keybindings]`

Skrivbordsfönstrets egna kortkommandon; Inställningar > Tangentbord & mus (fliken
**Tangentbindningar**) redigerar dem. Syntax och regler är desamma som i `tui.toml`:
`[keybindings.<kontext>] <åtgärd> = "<tangentkombination>"`, en lista för alternativ,
`[]` för att ta bort bindningen, och att ta bort en rad återställer standardvärdena.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Kontexter, åtgärds-id:n, standardvärden och konflikter: [Kortkommandon](keybindings.md#binda-om).
