[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · **Português (Portugal)** · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Referência de `desktop.toml`

Todas as chaves de `desktop.toml`, a sua predefinição e o que fazem: as definições de interface do [GitPoulpi Desktop](desktop.md). Onde está o ficheiro e como é escolhido um valor: [Referência de configuração](config-reference.md). As definições comuns estão em [`config.toml`](config-toml.md); a UI de terminal guarda a sua própria cópia das definições de interface em [`tui.toml`](tui-toml.md).

Só a janela de ambiente de trabalho escreve este ficheiro. Sem ele, a janela arranca com as predefinições incorporadas: o ficheiro nunca é copiado de `tui.toml`. Na CLI as chaves são `desktop.ui.<chave>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` mostra o ficheiro como `desktop_file`, e a variável `GITPOULPI_DESKTOP_UI_<CHAVE>` substitui uma chave durante uma execução. Uma alteração feita de fora (um editor de texto, a CLI) aplica-se em menos de um segundo.

Nas tabelas, **Reiniciar** significa que o valor é lido no arranque; tudo o resto
aplica-se de imediato (ou na próxima atualização, fetch ou fecho das
Definições).

## `[ui]` em `desktop.toml`

Estas chaves têm os mesmos nomes, valores e significado que em `tui.toml`, e as mesmas predefinições, exceto `ui.avatars`. Cada interface guarda o seu próprio valor.

**Log e grafo**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.theme` | `"system"` | O tema de cores: um slug incorporado (`gitpoulpi theme list` lista-os todos), o slug de um ficheiro em `<config>/themes/`, ou `system` (GitPoulpi Dark ou Light conforme o aspeto do sistema, acompanhado em direto). O tema **Terminal (16 colors)** (`terminal`) da UI de terminal não é oferecido: um ficheiro que o indique recebe `system`. Ver [Temas](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta de faixas: `theme` (acompanha o tema) ou o nome de qualquer paleta de faixas. |
| `ui.graph_lane_background` | `"off"` | `off` ou `row_tint` (uma faixa ténue da cor da faixa atrás do grafo, mais uma barra na sua margem). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (só com `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` e `right` desenham uma coluna. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: onde ficam os botões ao longo da barra de ferramentas. |
| `ui.toolbar_pr_pinned` | `true` | O botão do pull request fica fixo na extremidade da barra de ferramentas; `false` deixa-o acompanhar os outros botões. |
| `ui.statusbar_position` | `"bottom"` | `top` (acima dos separadores dos repositórios) ou `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` ou `left` (uma coluna na margem esquerda). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: uma caixa de diálogo movida ou redimensionada mantém o seu lugar até o GitPoulpi fechar (predefinição), em disco para o próximo arranque, ou nunca. |
| `ui.graph_show_stashes` | `true` | Uma linha por stash no Log. |
| `ui.ref_connector` | `true` | Uma linha fina desde a etiqueta de uma ref até ao seu commit. |
| `ui.ref_tree` | `true` | Agrupa branches e tags por `/` em pastas na barra lateral Refs. |
| `ui.tree_folders_first` | `true` | Na vista em árvore dos painéis de ficheiros, uma pasta lista as subpastas antes dos ficheiros; `false` mantém a ordem dos caminhos. |
| `ui.graph_ghost_ref` | `true` | A coluna Ref do Log mostra uma etiqueta esbatida com a branch a que pertence o commit sob o ponteiro, quando esse commit não tem ref própria. |
| `ui.reveal_on_ref_click` | `true` | Um clique simples numa ref do painel Refs desloca o Log até ao seu commit e faz a linha piscar; a seleção não se move. |
| `ui.log_wip_counts_in_message` | `true` | Contadores de alterações WIP na mensagem WIP enquanto a coluna Alterações está oculta. |
| `ui.log_columns_layout` | `"fit"` | `fit`: cada coluna visível cabe no painel e só `message` se ajusta. `scroll`: as colunas mantêm a largura e a tabela desloca-se na horizontal quando é mais larga do que o painel. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vazio | As colunas do Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) mostradas e a sua ordem, escritas quando se oculta ou arrasta uma coluna. `message` não pode ser ocultada. As larguras estão em [`ui.column_widths_px`](#colunas-do-log-e-coluna-de-commits). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | vazio | As partes da [coluna de commits](interface-tour.md#a-coluna-de-commits) ao lado de um diff, separadas das do Log: as partes mostradas por nome (vazio: faixas, mensagem, autor e data) e a sua ordem. `message` não pode ser ocultada. As larguras estão em [`ui.commit_column_widths_px`](#colunas-do-log-e-coluna-de-commits). |
| `ui.sidebar_sections_hidden` | vazio | As secções do painel esquerdo que foram ocultadas (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). A predefinição de um repositório sem escolha própria. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (cada repositório guarda a sua escolha) ou `global` (todos os repositórios mostram `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | O idioma da interface: `auto` (o idioma do sistema, senão inglês), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Em direto.** `GITPOULPI_LANG` e `--lang` têm prioridade. |
| `ui.translate_git_terms` | `false` | `true`: o vocabulário de git do idioma escolhido em vez das palavras inglesas. **Em direto.** |
| `ui.git_terms_english` | `false` | Só ja, ko e zh-CN: as palavras de git em inglês em vez da sua transcrição. Sem efeito enquanto `ui.translate_git_terms` for `true`. **Em direto.** |

**Avatares** (ativá-los envia um hash SHA-256 dos e-mails dos autores para o Gravatar e
consulta a sua conta GitHub/GitLab ligada)

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (no círculo do commit do grafo; também nos commits de merge com `ui.log_node_style = "avatar"`), `author` (na coluna Autor), `both` (os dois: o círculo do commit e a coluna Autor), `off`. A predefinição do ambiente de trabalho é `graph`; a da UI de terminal é `off`. O antigo `ui.show_avatars` (`true`) vale como `author` enquanto `ui.avatars` estiver ausente. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (gerado localmente) ou `initials`. |
| `ui.author_tooltip_avatar` | `false` | A dica do autor de uma linha do Log mostra o avatar do autor ao lado do nome e do endereço. Desativado, apenas o nome e o endereço. Definições > Aspeto > **Mostrar o avatar na dica do autor**. |

**Apresentação do diff e do editor**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ou `split`. |
| `ui.diff_hunks_only` | `true` | `false` mostra o ficheiro inteiro com as alterações no lugar. |
| `ui.diff_whitespace_glyphs` | `false` | EB: desenha um espaço como `·`, uma tabulação como `→` e o fim de linha como `¬`, numa cor suave. Uma cópia dá sempre o texto real. |
| `ui.diff_ignore_whitespace` | `false` | Ignorar espaços em branco (o menu `...` da barra do diff, `Shift+S`): as alterações que diferem só em espaços em branco aparecem como linhas inalteradas. O antigo `ui.diff_show_whitespace` com `false` é lido aqui como `true` enquanto esta chave faltar; a chave antiga nunca é reescrita e nunca ativa os símbolos. |
| `ui.diff_word_wrap` | `false` | Quebrar as linhas longas do diff. |
| `ui.diff_intraline` | `true` | Pintar as palavras alteradas de uma linha alterada com um fundo mais forte. |
| `ui.minimap` | `false` | Um minimapa ao lado da barra de deslocamento do diff e do editor. |
| `ui.input_color` | `"theme"` | Fundo dos campos de texto: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | A cor `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | O compositor de commits com IA abre com os ficheiros de cada proposta `expanded` ou `collapsed`. |
| `ui.blame_side` | `"right"` | Em que lado da vista Blame fica a coluna de anotações: `right` ou `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request no GitHub, merge request no GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Oculta o chip da barra de ferramentas com o último pedido da branch em checkout quando este é fechado ou o merge é feito; aparece em seu lugar o chip esbatido "+ PR". |

Os interruptores do diff alterados dentro de um diff são guardados aqui de imediato.

**Datas**: `ui.date_format` (`"YYYY-MM-DD"`, a coluna de data do Blame / Histórico do ficheiro),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, a coluna Data do Log) e
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, os detalhes do commit). Os tokens são
os de [`tui.toml`](tui-toml.md#ui-em-tuitoml). `ui.date_locale` (`"system"`, a
predefinição, ou `"english"`) mantém em inglês os nomes dos meses e dos dias da semana,
seja qual for o idioma.

**Agentes e janelas**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | A janela aceita `ui show` / `ui propose` dos agentes. Ver [MCP e agentes](mcp-and-agents.md#mostrar-coisas-ao-utilizador). |
| `ui.reuse_window` | `true` | **Reutilizar a janela aberta** (Definições > Lançador). Arrancar de novo o ambiente de trabalho enquanto uma das suas janelas está aberta abre a pasta como separador dessa janela e traz essa janela para a frente. Desativado: cada arranque abre uma nova janela. `gitpoulpi-desktop --add` usa sempre a janela aberta. |

**Imagens**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.image_view` | `true` | Mostrar um ficheiro binário que é uma imagem como imagem na vista Diff e na vista de Ficheiro. |
| `ui.image_view_max_mib` | `32` | Imagens maiores (MiB, de 1 a 1024) não são descodificadas; aparece um cartão informativo em seu lugar. |
| `ui.image_view_max_unit` | `"auto"` | A unidade em que as Definições mostram o limite: `mib`, `gib` ou `auto`. Só apresentação. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom a partir do qual ampliar mostra píxeis quadrados em vez de suavizar: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Os painéis de antes e depois partilham o zoom e a posição de deslocamento. |

**Mantidas, mas não lidas pela janela de ambiente de trabalho**: `ui.graph_colorization`
(aceite ao carregar, nada a lê) e `ui.tab_dir_follow` (seguir a pasta do separador exige
uma shell à volta do GitPoulpi, que uma janela de ambiente de trabalho não tem).

## Chaves exclusivas do ambiente de trabalho

Estas chaves de `[ui]` só existem em `desktop.toml`. Tamanhos e posições estão em píxeis
lógicos (acompanham o zoom). Um valor fora do intervalo no ficheiro é trazido de volta
ao seu intervalo na leitura; `gitpoulpi config set desktop.ui.<chave>` recusa-o.

### Barra de menus e zoom

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: sempre visível. `auto`: a barra de menus fica oculta até se premir `Alt` ou `F10` (um toque em `Alt` mostra-a com o teclado nela). `never`: nunca aparece, `Alt` e `F10` não fazem nada, a paleta de comandos continua a chegar a todos os comandos. Definições > Aspeto > **Barra de menus**. |
| `ui.zoom_percent` | `100` | O zoom da janela inteira (escala da interface e tamanho da letra), de 50 a 300. `Ctrl+Plus`, `Ctrl+Minus` e `Ctrl+0` alteram-no. Definições > Aspeto > **Zoom (%)**. |

### Tipos de letra

Cinco partes da janela têm o seu próprio tipo de letra, cada uma com três
chaves: `ui.font_<area>_family`, `ui.font_<area>_size` e
`ui.font_<area>_weight`, em que `<area>` é uma das palavras abaixo. Estão em
Definições > Aspeto, em **Tipos de letra**, e aplicam-se de imediato. Uma chave
em falta é a predefinição. Um valor que não pode ser lido (uma espessura que não
é uma das cinco palavras, um tamanho que não é um número ou está fora do seu
intervalo, uma família vazia ou em várias linhas) é também a predefinição, sem
mexer no resto do ficheiro; `gitpoulpi config set` recusa-o. Uma família que não
está instalada neste computador é desenhada com o tipo de letra incorporado.

| Área | O que abrange | Tamanho predefinido | Tamanhos |
|---|---|---|---|
| `ui` | A barra de ferramentas, os menus, os separadores, as janelas de diálogo, as Definições e a barra de estado: o texto base da janela, a partir do qual se calculam as etiquetas mais pequenas | `16` | 12 a 22 |
| `log` | As linhas do Log (Mensagem, Autor, Data, SHA) e os seus cabeçalhos de coluna | `13` | 10 a 18 |
| `sidebar` | O painel Refs e as listas do painel direito (o seu texto base) | `16` | 12 a 22 |
| `details` | Os detalhes e a mensagem do commit selecionado (o texto da mensagem) | `13` | 10 a 20 |
| `code` | Diffs, vistas de ficheiro, o editor e o editor de merge (monoespaçado; as linhas crescem com o texto) | `12` | 9 a 24 |

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Uma família de tipos de letra instalada neste computador; vazio é o tipo de letra incorporado (Adwaita Sans, JetBrains Mono para `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | ver acima | O tamanho em píxeis lógicos com zoom de 100 % (o zoom escala-o). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` ou `bold`. O texto que está a negrito por um motivo (um título, a branch atual) continua a negrito. |

### Aspeto do Log

Em Definições > Log e grafo; aplicam-se de imediato. Um valor que não pode ser
lido é a predefinição.

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | O espaço entre duas linhas do Log: `compact` (linhas de 22 px), `comfortable` (mais 4 px) ou `spacious` (mais 8 px). O texto, as faixas e os círculos do grafo e os conectores de ref ficam centrados. Definições > Log e grafo > **Espaçamento das linhas**. |
| `ui.log_node_size` | `"normal"` | O tamanho dos círculos do grafo e dos avatares dentro deles: `small`, `normal` ou `large`. Um círculo nunca fica maior do que a sua linha: um grande recebe o tamanho completo com um espaçamento mais folgado. Definições > Log e grafo > **Tamanho dos círculos do grafo**. |
| `ui.log_node_style` | `"dot"` | Como o grafo desenha um commit de merge: `ringed` (um ponto pequeno rodeado por um anel), `dot` (um ponto preenchido com a cor da sua linha, um pouco maior do que os círculos pequenos) ou `avatar` (a imagem do autor, como nos outros commits, só enquanto `ui.avatars` for `graph` ou `both`; caso contrário, `dot`). Os outros commits não seguem esta definição: só `ui.avatars` decide se mostram uma imagem. Os valores anteriores continuam a ser lidos: `dots` e `large_dots` como `dot`, `avatars` como `avatar`. Definições > Log e grafo > **Aspeto dos commits de merge**. |
| `ui.log_commit_style` | `"ring"` | Como o grafo desenha um commit sem avatar, ou seja, todos os commits, exceto os de merge, enquanto `ui.avatars` não é `graph` nem `both`: `ring` (um anel pequeno e oco), `dot` (um ponto pequeno preenchido com a cor da sua linha, com a mesma largura do anel) ou `ringed` (um ponto pequeno rodeado por um anel). Com `ui.avatars = "graph"` ou `"both"` os commits mostram antes a imagem do autor; os de merge seguem `ui.log_node_style`. Definições > Log e grafo > **Aspeto dos commits**. |

### Janela e painéis

Escritas quando a janela é movida, redimensionada ou maximizada, ou quando se arrasta um divisor.

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | O tamanho da janela, de 900 x 560 até 16000 x 16000. **Reiniciar.** |
| `ui.window_x`, `ui.window_y` | ausentes | O canto superior esquerdo da janela, de -32000 a 32000. Ausentes: o gestor de janelas posiciona-a. **Reiniciar.** |
| `ui.window_maximized` | `false` | A janela abre maximizada. **Reiniciar.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Se a barra lateral Refs e o painel direito são mostrados. |
| `ui.left_pane_width` | `260` | A largura da barra lateral Refs, de 180 a 520. |
| `ui.right_pane_width` | `380` | A largura do painel direito, de 280 a 760. |

### Colunas do Log e coluna de commits

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | A coluna Ref do Log, de 64 a 420. |
| `ui.column_widths_px.graph_w` | `180` | A coluna Grafo, de 48 a 700. |
| `ui.column_widths_px.author_w` | `130` | A coluna Autor, de 72 a 400. |
| `ui.column_widths_px.date_w` | `132` | A coluna Data, de 124 a 240. |
| `ui.column_widths_px.sha_w` | `72` | A coluna SHA, de 72 a 160. |
| `ui.column_widths_px.message_w` | ausente | A coluna Mensagem no layout `scroll` do Log, de 80 a 4000, depois de arrastada ou ajustada aí; ausente, fica com o que as outras deixam. O layout `fit` ignora-a. |
| `ui.commit_column` | `"auto"` | A coluna de commits ao lado de uma vista de diff, de ficheiro ou de blame: `auto` (mostrada quando a janela é suficientemente larga), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Que lista mostra: `file` (os commits do ficheiro aberto) ou `all` (todos os commits, com o grafo). |
| `ui.commit_column_widths_px` | vazio | As larguras arrastadas das partes da coluna de commits, por nome (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), de 24 a 800; uma parte omitida é automática e um nome desconhecido é descartado. |

A coluna Mensagem fica com o que as outras deixam, exceto no layout `scroll`
depois de dimensionada. `ui.column_widths_px` guarda as larguras de um
repositório que não tem as suas (ver abaixo).

## `[repos."<path>"]`

O que a janela memoriza por repositório, sob o caminho do repositório:
`column_widths_px` (as mesmas cinco chaves de [`ui.column_widths_px`](#colunas-do-log-e-coluna-de-commits),
com os mesmos limites), as larguras das colunas do Log próprias do repositório. Sem elas,
o repositório usa `ui.column_widths_px`. Não acessível através de `gitpoulpi config get|set`.

## `[keybindings]`

Os atalhos próprios da janela de ambiente de trabalho; Definições > Teclado e rato (o
separador **Atalhos de teclado**) edita-os. A sintaxe e as regras são as de `tui.toml`:
`[keybindings.<context>] <action> = "<chord>"`, uma lista para alternativas, `[]`
para remover a atribuição, e remover uma linha repõe as predefinições.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Contextos, ids de ações, predefinições e conflitos: [Atalhos de teclado](keybindings.md#reatribuir-atalhos).
