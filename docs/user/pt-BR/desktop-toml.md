[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · **Português (Brasil)** · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Referência do `desktop.toml`

Cada chave do `desktop.toml`, seu valor padrão e o que ela faz: as configurações de interface do [GitPoulpi Desktop](desktop.md). Onde fica o arquivo e como um valor é escolhido: [Referência de configuração](config-reference.md). As configurações comuns ficam no [`config.toml`](config-toml.md); a interface de terminal guarda sua própria cópia das configurações de interface no [`tui.toml`](tui-toml.md).

Só a janela desktop escreve este arquivo. Sem ele, a janela inicia com os valores padrão embutidos: o arquivo nunca é copiado do `tui.toml`. Na CLI as chaves são `desktop.ui.<chave>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` mostra o arquivo como `desktop_file`, e a variável `GITPOULPI_DESKTOP_UI_<CHAVE>` substitui uma chave durante uma execução. Uma alteração feita de fora (um editor de texto, a CLI) vale em menos de um segundo.

Nas tabelas, **Reiniciar** significa que o valor é lido na inicialização; todo o
resto vale na hora (ou na próxima atualização, fetch ou fechamento das
Configurações).

## `[ui]` no `desktop.toml`

Estas chaves têm os mesmos nomes, valores e significado que no `tui.toml`, e os mesmos valores padrão, exceto `ui.avatars`. Cada interface guarda seu próprio valor.

**Log e grafo**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.theme` | `"system"` | O tema de cores: um slug embutido (`gitpoulpi theme list` lista todos), o slug de um arquivo em `<config>/themes/`, ou `system` (GitPoulpi Dark ou Light conforme a aparência do sistema, acompanhada ao vivo). O tema **Terminal (16 colors)** (`terminal`) da interface de terminal não é oferecido: um arquivo que o nomeia recebe `system`. Veja [Temas](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta das faixas: `theme` (seguir o tema) ou o nome de qualquer paleta de faixas. |
| `ui.graph_lane_background` | `"off"` | `off` ou `row_tint` (uma faixa tênue da cor da faixa atrás do grafo, mais uma barra na borda). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (só com `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` e `right` desenham uma coluna. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: onde os botões ficam ao longo da barra de ferramentas. |
| `ui.toolbar_pr_pinned` | `true` | O botão de pull request fica fixo na ponta da barra de ferramentas; `false` o deixa seguir os outros botões. |
| `ui.statusbar_position` | `"bottom"` | `top` (acima das abas de repositório) ou `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` ou `left` (uma coluna na borda esquerda). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: um diálogo que você moveu ou redimensionou mantém o lugar até o GitPoulpi fechar (padrão), em disco para a próxima abertura, ou nunca. |
| `ui.graph_show_stashes` | `true` | Uma linha por stash no Log. |
| `ui.ref_connector` | `true` | Uma linha fina de um rótulo de ref até o seu commit. |
| `ui.ref_tree` | `true` | Agrupa branches e tags por `/` em pastas na barra lateral Refs. |
| `ui.tree_folders_first` | `true` | Na visualização em árvore dos painéis de arquivos, uma pasta lista as subpastas antes dos arquivos; `false` mantém a ordem dos caminhos. |
| `ui.graph_ghost_ref` | `true` | A coluna Ref do Log mostra um rótulo esmaecido com a branch à qual pertence o commit sob o ponteiro, quando esse commit não tem ref própria. |
| `ui.reveal_on_ref_click` | `true` | Um clique simples em uma ref do painel Refs rola o Log até o commit dela e faz a linha piscar; a seleção não se move. |
| `ui.log_wip_counts_in_message` | `true` | Contadores de alterações WIP na mensagem WIP enquanto a coluna Alterações está oculta. |
| `ui.log_columns_layout` | `"fit"` | `fit`: cada coluna visível cabe no painel e só `message` se ajusta. `scroll`: as colunas mantêm a largura e a tabela rola para o lado quando é mais larga que o painel. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vazio | As colunas do Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) exibidas e sua ordem, gravadas quando você oculta ou arrasta uma coluna. `message` não pode ser ocultada. As larguras ficam em [`ui.column_widths_px`](#colunas-do-log-e-coluna-de-commits). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | vazio | As partes da [coluna de commits](interface-tour.md#a-coluna-de-commits) ao lado de um diff, separadas das do Log: as partes exibidas por nome (vazio: faixas, mensagem, autor e data) e sua ordem. `message` não pode ser ocultada. As larguras ficam em [`ui.commit_column_widths_px`](#colunas-do-log-e-coluna-de-commits). |
| `ui.sidebar_sections_hidden` | vazio | As seções do painel esquerdo que você ocultou (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). O padrão de um repositório sem escolha própria. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (cada repositório guarda a sua escolha) ou `global` (todos os repositórios mostram `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | O idioma da interface: `auto` (o idioma do sistema, senão inglês), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Ao vivo.** `GITPOULPI_LANG` e `--lang` têm prioridade. |
| `ui.translate_git_terms` | `false` | `true`: o vocabulário de git do idioma escolhido em vez das palavras em inglês. **Ao vivo.** |
| `ui.git_terms_english` | `false` | Só ja, ko e zh-CN: as palavras de git em inglês em vez da transcrição. Sem efeito enquanto `ui.translate_git_terms` for `true`. **Ao vivo.** |

**Avatares** (ativá-los envia um hash SHA-256 dos e-mails dos autores ao Gravatar e
consulta sua conta conectada do GitHub/GitLab)

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (no círculo do commit do grafo; também nos commits de merge com `ui.log_node_style = "avatar"`), `author` (na coluna Autor), `both` (os dois: o círculo do commit e a coluna Autor), `off`. O padrão do desktop é `graph`; o da interface de terminal é `off`. O antigo `ui.show_avatars` (`true`) vale como `author` enquanto `ui.avatars` não existir. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (gerado localmente) ou `initials`. |
| `ui.author_tooltip_avatar` | `false` | A dica do autor de uma linha do Log mostra o avatar do autor ao lado do nome e do endereço. Desativado, só o nome e o endereço. Configurações > Aparência > **Mostrar o avatar na dica do autor**. |

**Exibição do diff e do editor**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ou `split`. |
| `ui.diff_hunks_only` | `true` | `false` mostra o arquivo inteiro com as alterações no lugar. |
| `ui.diff_whitespace_glyphs` | `false` | EB: desenha um espaço como `·`, uma tabulação como `→` e o fim de linha como `¬`, numa cor suave. Uma cópia sempre dá o texto real. |
| `ui.diff_ignore_whitespace` | `false` | Ignorar espaços em branco (o menu `...` da barra do diff, `Shift+S`): as alterações que diferem só em espaços em branco aparecem como linhas sem alteração. O antigo `ui.diff_show_whitespace` com `false` é lido aqui como `true` enquanto esta chave não existir; a chave antiga nunca é regravada e nunca liga os símbolos. |
| `ui.diff_word_wrap` | `false` | Quebrar as linhas longas do diff. |
| `ui.diff_intraline` | `true` | Pintar as palavras alteradas de uma linha alterada com um fundo mais forte. |
| `ui.minimap` | `false` | Um minimapa ao lado da barra de rolagem do diff e do editor. |
| `ui.input_color` | `"theme"` | Fundo dos campos de texto: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | A cor `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | O compositor de commits com IA abre com os arquivos de cada proposta `expanded` ou `collapsed`. |
| `ui.blame_side` | `"right"` | Em que lado da visualização Blame fica a coluna de anotações: `right` ou `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request no GitHub, merge request no GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Oculta o chip da barra de ferramentas da solicitação mais recente da branch em checkout quando ela é fechada ou integrada; o chip esmaecido "+ PR" aparece no lugar. |

As opções do diff que você altera dentro de um diff são salvas aqui na hora.

**Datas**: `ui.date_format` (`"YYYY-MM-DD"`, a coluna de data do Blame / Histórico do arquivo),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, a coluna Data do Log) e
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, os detalhes do commit). Os tokens são
os do [`tui.toml`](tui-toml.md#ui-no-tuitoml). `ui.date_locale` (`"system"`, o padrão,
ou `"english"`) mantém os nomes de meses e dias da semana em inglês, seja qual for o
idioma.

**Agentes e janelas**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | A janela aceita `ui show` / `ui propose` dos agentes. Veja [MCP e agentes](mcp-and-agents.md#mostrar-coisas-ao-usuário). |
| `ui.reuse_window` | `true` | **Reutilizar a janela aberta** (Configurações > Lançador). Iniciar o desktop de novo enquanto uma das janelas dele está aberta abre a pasta como aba dessa janela e traz essa janela para a frente. Desativado: cada abertura abre uma nova janela. `gitpoulpi-desktop --add` sempre usa a janela aberta. |

**Imagens**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.image_view` | `true` | Mostrar um arquivo binário que é uma imagem como imagem na visualização Diff e na visualização de Arquivo. |
| `ui.image_view_max_mib` | `32` | Imagens maiores (MiB, de 1 a 1024) não são decodificadas; aparece um cartão informativo no lugar. |
| `ui.image_view_max_unit` | `"auto"` | A unidade em que as Configurações mostram o limite: `mib`, `gib` ou `auto`. Só exibição. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom a partir do qual ampliar mostra pixels quadrados em vez de suavizar: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Os painéis de antes e depois compartilham zoom e posição de rolagem. |

**Mantidas, mas não lidas pela janela desktop**: `ui.graph_colorization` (aceita ao
carregar, nada a lê) e `ui.tab_dir_follow` (seguir a pasta da aba exige um shell em
volta do GitPoulpi, que uma janela desktop não tem).

## Chaves só do desktop

Estas chaves de `[ui]` existem apenas no `desktop.toml`. Tamanhos e posições são em
pixels lógicos (acompanham o zoom). Um valor fora do intervalo no arquivo é trazido de
volta ao intervalo na leitura; `gitpoulpi config set desktop.ui.<chave>` o recusa.

### Barra de menus e zoom

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: sempre visível. `auto`: a barra de menus fica oculta até você pressionar `Alt` ou `F10` (um toque em `Alt` a mostra com o teclado nela). `never`: nunca aparece, `Alt` e `F10` não fazem nada, a paleta de comandos continua alcançando todos os comandos. Configurações > Aparência > **Barra de menus**. |
| `ui.zoom_percent` | `100` | O zoom da janela inteira (escala da interface e tamanho da fonte), de 50 a 300. `Ctrl+Plus`, `Ctrl+Minus` e `Ctrl+0` o alteram. Configurações > Aparência > **Zoom (%)**. |

### Fontes

Cinco partes da janela têm a própria fonte, cada uma com três chaves:
`ui.font_<area>_family`, `ui.font_<area>_size` e `ui.font_<area>_weight`, onde
`<area>` é uma das palavras abaixo. Elas ficam em Configurações > Aparência, em
**Fontes**, e valem na hora. Uma chave ausente é o padrão. Um valor que não pode
ser lido (um peso que não é uma das cinco palavras, um tamanho que não é um
número ou está fora do intervalo, uma família vazia ou em várias linhas) também
é o padrão, sem mexer no resto do arquivo; `gitpoulpi config set` o recusa. Uma
família que não está instalada neste computador é desenhada com a fonte
embutida.

| Área | O que cobre | Tamanho padrão | Tamanhos |
|---|---|---|---|
| `ui` | A barra de ferramentas, os menus, as abas, os diálogos, as Configurações e a linha de status: o texto base da janela, do qual os rótulos menores tiram o tamanho | `16` | 12 a 22 |
| `log` | As linhas do Log (Mensagem, Autor, Data, SHA) e os cabeçalhos de coluna dele | `13` | 10 a 18 |
| `sidebar` | O painel Refs e as listas do painel da direita (o texto base delas) | `16` | 12 a 22 |
| `details` | Os detalhes e a mensagem do commit selecionado (o texto da mensagem) | `13` | 10 a 20 |
| `code` | Diffs, visualizações de arquivo, o editor e o editor de merge (monoespaçada; as linhas crescem com o texto) | `12` | 9 a 24 |

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Uma família de fontes instalada neste computador; vazio é a fonte embutida (Adwaita Sans, JetBrains Mono para `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | veja acima | O tamanho em pixels lógicos com zoom de 100 % (o zoom o escala). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` ou `bold`. Um texto que está em negrito por um motivo (um título, a branch atual) continua em negrito. |

### Aparência do Log

Em Configurações > Log e grafo; valem na hora. Um valor que não pode ser lido é
o padrão.

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | O espaço entre duas linhas do Log: `compact` (linhas de 22 px), `comfortable` (4 px a mais) ou `spacious` (8 px a mais). O texto, as faixas e os círculos do grafo e os conectores de ref ficam centralizados. Configurações > Log e grafo > **Espaçamento das linhas**. |
| `ui.log_node_size` | `"normal"` | O tamanho dos círculos do grafo e dos avatares dentro deles: `small`, `normal` ou `large`. Um círculo nunca fica maior que a linha: um grande recebe o tamanho inteiro com um espaçamento mais folgado. Configurações > Log e grafo > **Tamanho dos círculos do grafo**. |
| `ui.log_node_style` | `"dot"` | Como o grafo desenha um commit de merge: `ringed` (um ponto pequeno cercado por um anel), `dot` (um ponto preenchido com a cor da sua linha, um pouco maior que os círculos pequenos) ou `avatar` (a imagem do autor, como nos outros commits, só enquanto `ui.avatars` for `graph` ou `both`; senão, `dot`). Os outros commits não seguem esta configuração: só `ui.avatars` decide se eles mostram uma imagem. Os valores anteriores ainda são lidos: `dots` e `large_dots` como `dot`, `avatars` como `avatar`. Configurações > Log e grafo > **Aparência dos commits de merge**. |
| `ui.log_commit_style` | `"ring"` | Como o grafo desenha um commit sem avatar, ou seja, todos os commits, menos os de merge, enquanto `ui.avatars` não é `graph` nem `both`: `ring` (um anel pequeno e vazado), `dot` (um ponto pequeno preenchido com a cor da sua linha, da mesma largura do anel) ou `ringed` (um ponto pequeno cercado por um anel). Com `ui.avatars = "graph"` ou `"both"` os commits mostram a imagem do autor no lugar; os de merge seguem `ui.log_node_style`. Configurações > Log e grafo > **Aparência dos commits**. |

### Janela e painéis

Gravadas quando você move, redimensiona ou maximiza a janela, ou arrasta um divisor.

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | O tamanho da janela, de 900 x 560 até 16000 x 16000. **Reiniciar.** |
| `ui.window_x`, `ui.window_y` | ausentes | O canto superior esquerdo da janela, de -32000 a 32000. Ausentes: o gerenciador de janelas a posiciona. **Reiniciar.** |
| `ui.window_maximized` | `false` | A janela abre maximizada. **Reiniciar.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Se a barra lateral Refs e o painel direito aparecem. |
| `ui.left_pane_width` | `260` | A largura da barra lateral Refs, de 180 a 520. |
| `ui.right_pane_width` | `380` | A largura do painel direito, de 280 a 760. |

### Colunas do Log e coluna de commits

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | A coluna Ref do Log, de 64 a 420. |
| `ui.column_widths_px.graph_w` | `180` | A coluna Grafo, de 48 a 700. |
| `ui.column_widths_px.author_w` | `130` | A coluna Autor, de 72 a 400. |
| `ui.column_widths_px.date_w` | `132` | A coluna Data, de 124 a 240. |
| `ui.column_widths_px.sha_w` | `72` | A coluna SHA, de 72 a 160. |
| `ui.column_widths_px.message_w` | ausente | A coluna Mensagem no layout `scroll` do Log, de 80 a 4000, depois de arrastada ou ajustada ali; ausente, ela fica com o que as outras deixam. O layout `fit` a ignora. |
| `ui.commit_column` | `"auto"` | A coluna de commits ao lado de uma visualização de diff, de arquivo ou de blame: `auto` (aparece quando a janela é larga o bastante), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Qual lista ela mostra: `file` (os commits do arquivo aberto) ou `all` (todos os commits, com o grafo). |
| `ui.commit_column_widths_px` | vazio | As larguras arrastadas das partes da coluna de commits, por nome (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), de 24 a 800; uma parte omitida é automática e um nome desconhecido é descartado. |

A coluna Mensagem fica com o que as outras deixam, exceto no layout `scroll`
depois de dimensionada. `ui.column_widths_px` guarda as larguras de um
repositório que não tem as próprias (veja abaixo).

## `[repos."<path>"]`

O que a janela lembra por repositório, sob o caminho do repositório: `column_widths_px`
(as mesmas cinco chaves de [`ui.column_widths_px`](#colunas-do-log-e-coluna-de-commits),
com os mesmos limites), as larguras de coluna do Log próprias do repositório. Sem elas, o
repositório usa `ui.column_widths_px`. Não acessível pelo `gitpoulpi config get|set`.

## `[keybindings]`

Os atalhos próprios da janela desktop; Configurações > Teclado e mouse (a aba **Atalhos
de teclado**) os edita. A sintaxe e as regras são as do `tui.toml`:
`[keybindings.<context>] <action> = "<chord>"`, uma lista para alternativas, `[]`
para desatribuir, e remover uma linha restaura os padrões.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Contextos, ids de ações, padrões e conflitos: [Atalhos de teclado](keybindings.md#reatribuindo-atalhos).
