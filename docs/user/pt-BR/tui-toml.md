[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · **Português (Brasil)** · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Referência do `tui.toml`

Cada chave do `tui.toml`, seu valor padrão e o que ela faz: as configurações da interface de terminal. Onde fica o arquivo, como ele aparece e como um valor é escolhido: [Referência de configuração](config-reference.md). As configurações comuns ficam no [`config.toml`](config-toml.md).

Nas tabelas, **Reiniciar** significa que o valor é lido na inicialização; todo o
resto vale na hora (ou na próxima atualização, fetch ou fechamento das
Configurações).

## `[ui]` no `tui.toml`

**Log e grafo**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (uma imagem onde o terminal pode desenhar uma, caracteres nos demais), `image`, `text`. **Reiniciar.** |
| `ui.image_protocol` | `"auto"` | Como as imagens (grafo, avatares) chegam ao terminal: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = protocolo Kitty no kitty, no Ghostty, no iTerm2 3.7.7 ou mais recente e em um herdr com `kitty_graphics = true`; o protocolo do iTerm2 no WezTerm e no Rio (transparência misturada), no iTerm2 mais antigo e no mintty (fundo opaco); sixel (a coluna do grafo e os avatares) no Windows Terminal, foot, Tabby, Konsole, mlterm, no tmux quando o terminal por trás dele aceita sixel e em qualquer terminal cujas respostas na inicialização citem sixel (um xterm iniciado com `-ti vt340`, um terminal do VS Code com imagens ativadas); caracteres no zellij, no screen e em terminais desconhecidos. No tmux, as imagens do kitty exigem `kitty` aqui mais `allow-passthrough on` ([Multiplexadores](multiplexers.md)). Onde o pseudoconsole do terminal descarta ou desloca as imagens (WezTerm 20240203, Rio e mintty no Windows), use `ui.graph_renderer = "text"` ([Escolhendo um terminal](terminals.md#windows)). **Reiniciar.** |
| `ui.theme` | `"system"` | O tema de cores: um slug embutido (`gitpoulpi theme list` lista todos), o slug de um arquivo em `<config>/themes/`, ou `system` (segue o fundo claro ou escuro do terminal, detectado na inicialização; o valor antigo `default` significa o mesmo). `config set` rejeita nomes desconhecidos. Veja [Temas](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta das faixas: `theme` (segue o tema) ou qualquer nome de paleta de faixas: `gitpoulpi`, `light`, `material`, `serie`, e as paletas dos outros temas. |
| `ui.graph_lane_background` | `"off"` | `off` ou `row_tint` (uma faixa tênue da cor da faixa atrás do grafo, mais uma barra na borda dele). **App: alternar tom das linhas do grafo** (`Ctrl+N Shift+Y`) a alterna; **App: mudar tema de cores do grafo...** (`Ctrl+N Shift+T`) escolhe `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (só com `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` e `right` desenham uma coluna; uma janela com menos de 80 colunas volta para `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: se um diálogo que você moveu ou redimensionou (arraste a barra de título ou as bordas, ou `Ctrl+N m`) mantém o lugar. Uma só configuração para todos os diálogos (cada um mantém a própria posição e o próprio tamanho): até o GitPoulpi fechar (padrão), em disco para a próxima abertura (todos os diálogos no único `dialog_geometry.txt` na pasta de dados) ou de forma alguma (todo diálogo abre na posição e no tamanho padrão). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: onde os botões ficam ao longo da barra (esquerda, meio, direita de uma linha; topo, meio, base de uma coluna). |
| `ui.toolbar_pr_pinned` | `true` | O botão de pull request fica fixado na extremidade da barra de ferramentas; `false` o deixa fluir com os outros botões. |
| `ui.statusbar_position` | `"bottom"` | `top` (acima das abas de repositório) ou `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (a última linha da janela, abaixo da linha de status) ou `left` (uma coluna na borda esquerda; com menos de 80 colunas fica no topo). |
| `ui.graph_show_stashes` | `true` | Uma linha por stash no Log. |
| `ui.ref_connector` | `true` | Uma linha fina da pílula de uma ref até o commit dela. |
| `ui.column_resize` | `"line"` | Como se pega o limite de uma coluna no Log, no Radar e na coluna de commits das visões de diff, arquivo e blame. `line`: cada limite é um espaço de uma célula com uma pequena marca no cabeçalho; enquanto o ponteiro está sobre o limite, no cabeçalho ou em qualquer ponto da tabela, uma linha fina de destaque é desenhada em toda a altura e um arrasto a partir de qualquer ponto dela redimensiona. `header`: sem espaço nem marca; o primeiro caractere da célula do cabeçalho depois do limite se acende e um arrasto a partir dele redimensiona (só no cabeçalho). As teclas de dimensionamento e as linhas da paleta são as mesmas nos dois modos. |
| `ui.ref_tree` | `true` | Agrupa as branches e as tags em `/` em pastas na barra lateral Refs (`y` alterna). |
| `ui.tree_folders_first` | `true` | Na visão em árvore dos painéis de arquivos (Alterações, detalhes, comparação), uma pasta lista as suas subpastas antes dos seus arquivos; `false` mantém a ordem simples dos caminhos. A lista plana não muda (Configurações > Log e grafo). |
| `ui.graph_ghost_ref` | `true` | A coluna Ref do Log mostra uma pílula esmaecida com o nome da branch (senão a branch remota) a que pertence um commit sob o mouse, quando o commit não tem ref própria e a coluna tem espaço; nunca uma tag. Uma branch excluída é deduzida do assunto do commit de merge que a mesclou e desenhada riscada. Passar o mouse na pílula mostra o tipo. |
| `ui.reveal_on_ref_click` | `true` | Um único clique em uma ref (branch, tag, branch remota, stash) no painel Refs rola o Log até o commit dela e faz a linha piscar; a seleção de commits não se move. |
| `ui.log_wip_counts_in_message` | `true` | Contagens de alterações do WIP na mensagem do WIP enquanto a coluna Alterações está oculta. |
| `ui.log_columns_layout` | `"fit"` | Como o Log organiza suas colunas. `fit`: cada coluna visível cabe exatamente no painel e só `message` se ajusta; quando o painel é estreito, colunas inteiras cedem. `scroll`: as colunas mantêm suas larguras (`message` também), nada cede, e a tabela rola para os lados quando é mais larga que o painel. |
| `ui.log_column_widths_scroll` | vazio | Legado: as larguras das colunas do Log agora são por repositório, no `repo-state.toml` dele (`[log_columns]`, mapas `fit` e `scroll`, nome -> células; `scroll` pode conter `message`, `fit` nunca). Um repositório sem nenhuma salva usa o `ui.log_column_widths` / `ui.log_column_widths_scroll` legado, se você os tem, senão é ajustado ao seu conteúdo na primeira abertura. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vazio | As colunas do Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) exibidas e a ordem delas, gravadas quando você oculta ou arrasta uma coluna; compartilhadas por todos os repositórios. `message` não pode ser ocultada. `ui.log_column_widths` é legado (veja acima). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | vazio | As partes da [coluna de commits](interface-tour.md#a-coluna-de-commits) ao lado de um diff, por conta própria e à parte das do Log: as partes exibidas pelo nome (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; vazio é faixas, mensagem, autor e data), a ordem delas da esquerda para a direita pelos mesmos nomes (vazio é a ordem que acabou de ser listada; um nome omitido vem depois, nessa ordem) e as larguras arrastadas, em células por parte (uma parte omitida é automática), gravadas quando você escolhe, move ou dimensiona as partes. `message` não pode ser ocultada. Um arquivo de sessão gravado antes da existência dessas chaves é lido uma vez para elas. |
| `ui.sidebar_sections_hidden` | vazio | As seções do painel esquerdo que você ocultou (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), gravadas pelo menu do botão direito do painel ou pela paleta. Pelo menos uma seção existente sempre continua visível. Este é o padrão: cada repositório pode ocultar suas próprias seções (guardadas no arquivo de estado dele) e esta chave vale para um repositório sem escolha própria; *Usar em todos os repositórios* a grava. |
| `ui.sidebar_sections_scope` | `"repository"` | De quem é a escolha das seções do painel esquerdo: `repository` (cada repositório guarda a sua, e `ui.sidebar_sections_hidden` é o padrão) ou `global` (todos os repositórios mostram `ui.sidebar_sections_hidden`, e uma alteração é gravada ali). Alternar nunca perde nenhum dos dois conjuntos: as escolhas por repositório continuam nos arquivos de estado enquanto `global` está ativo. Nas Configurações: *Seções do painel esquerdo*. |
| `ui.language` | `"auto"` | O idioma da interface: `auto` (o locale do sistema, senão inglês), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Ao vivo.** `GITPOULPI_LANG` o substitui. Um idioma que não está nesta compilação mostra inglês. **App: mudar idioma...** (`Ctrl+N l`) também o define, com pré-visualização ao vivo. A saída da CLI e do MCP continua em inglês. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... continuam em inglês em todos os idiomas. `true`: o vocabulário git do idioma escolhido (em francês “remiser”, “étiquette”, “valider”...; em português do Brasil “enviar”, “puxar”, “mesclar”, “etiqueta”...). **Ao vivo.** |
| `ui.git_terms_english` | `false` | Só ja, ko e zh-CN: mostra as palavras git em inglês (stage, unstage, staged, unstaged...) em vez da transcrição. Sem efeito enquanto `ui.translate_git_terms` for `true`. **Ao vivo.** |
| `ui.mouse_enabled` | `true` | `false` deixa o mouse (e a seleção de texto) para o terminal. **Reiniciar.** |
| `ui.mouse_scroll_lines` | `3` | Linhas do Log por clique da roda, de 1 a 20. **Reiniciar.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` pede ao terminal o protocolo de teclado do kitty (para que `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` cheguem; só em Unix, o tmux nunca responde: veja [Multiplexadores](multiplexers.md#tmux)); `off` nunca pede. **Reiniciar.** |

**Avatares** (desativados por padrão; ativá-los envia um hash SHA-256 dos e-mails
dos autores ao Gravatar, e consulta a sua conta conectada do GitHub/GitLab)

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (no círculo do commit do grafo de imagem), `author` (na coluna Autor), `both` (os dois: o círculo do commit e a coluna Autor), `off`. O antigo `ui.show_avatars` (`true`) ainda é lido como `author` enquanto `ui.avatars` estiver ausente. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (gerado localmente) ou `initials`. Em um terminal sem protocolo de imagem, o selo de iniciais é sempre usado. |
| `ui.author_tooltip_avatar` | `false` | `true` mostra o avatar do autor na dica da célula Autor do Log (e da imagem no grafo), ao lado do nome e do e-mail; onde o terminal não desenha imagens, o avatar alternativo no lugar. Sem efeito enquanto `ui.avatars` for `off`. |

**Exibição do diff e do editor**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ou `split` (`m` em um diff). |
| `ui.diff_hunks_only` | `true` | `false` mostra o arquivo inteiro com as alterações no lugar (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | EB (`s`): desenha um espaço como `·`, uma tabulação como `→` e o fim de linha como `¬`, numa cor suave, nas linhas do diff e da visualização Arquivo. Uma cópia sempre dá o texto real. |
| `ui.diff_ignore_whitespace` | `false` | Ignorar espaços em branco (o menu `⋯` da barra do diff, `Shift+S`): uma linha removida e a linha adicionada em que ela se transformou, iguais depois de tirados os espaços em branco, aparecem como uma única linha sem alteração, e um hunk sem outra alteração some. Desativado: as alterações só de espaços em branco aparecem. |
| `ui.diff_word_wrap` | `false` | Quebra linhas longas do diff (`w`; Configurações > Diff e editor). |
| `ui.diff_intraline` | `true` | Pinta as palavras alteradas de uma linha alterada com um fundo mais forte (paleta `Diff: alternar destaque das palavras alteradas`; Configurações > Diff e editor). |
| `ui.minimap` | `false` | Um minimapa ao lado da barra de rolagem do diff e do editor (`M`). |
| `ui.text_cursor` | `"terminal"` | Onde o ponto de inserção de um campo de texto em foco aparece: `terminal` coloca ali o cursor do próprio terminal (uma barra piscante, então as configurações de cursor do terminal e a janela de candidatos de um método de entrada o acompanham; oculto quando nenhum campo tem o teclado e restaurado ao seu estilo de cursor ao sair), `drawn` desenha o glifo de cursor do próprio GitPoulpi e mantém o cursor do terminal oculto. Ao vivo. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` ou `16`: com quantas cores desenhar. `auto` é truecolor, exceto no Apple Terminal (256), no console do Linux (16) e em terminais `*-256color` sem `COLORTERM` (256). Ao vivo. Veja [Temas](themes.md). |
| `ui.input_color` | `"theme"` | Fundo dos campos de texto: `theme` (o do próprio tema), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | A cor `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | O compositor de commits com IA abre com os arquivos de cada proposta `expanded` ou `collapsed`. |
| `ui.blame_side` | `"right"` | Qual lado da visão Blame tem a coluna de anotações (avatar, autor, idade, resumo): `right` (padrão) ou `left`. |
| `ui.blame_width` | `46` | Largura da coluna de anotações do Blame em células (24 a 90). Arraste sua borda ou pressione `<` / `>` na visão; a nova largura é salva aqui. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request no GitHub, merge request no GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Oculta o chip da barra de ferramentas da pull ou merge request mais recente da branch em checkout quando ela é fechada ou integrada; o chip esmaecido "+ PR" (iniciar uma nova) aparece no lugar, como se a branch não tivesse nenhuma. `false`: o chip sempre mostra a solicitação mais recente, seja qual for o estado. |

Os alternadores do diff que você muda dentro de um diff são salvos aqui na hora
e usados por todo diff aberto depois.

**Datas**: `ui.date_format` (`"YYYY-MM-DD"`, a coluna de data do Blame / Histórico do arquivo),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, a coluna Data do Log) e
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, os detalhes do commit, a dica
da Data e *Copiar > Data*). Tokens: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (dia da semana, completo / abreviado) `HH` `mm` `ss`; qualquer outra
coisa é copiada como está. Os nomes de mês e de dia da semana seguem
`ui.language`, e um mês escrito depois de um número de dia fica no genitivo
onde o idioma o tem (russo, ucraniano, polonês, tcheco). Uma sequência
`D MMMM YYYY` é escrita com o ano primeiro em japonês, chinês e coreano
(`2024年3月5日`). `ui.date_locale` (`"system"`, o padrão, ou `"english"`) mantém
os nomes em inglês seja qual for o idioma.

**Agentes, terminais e a pasta da aba**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | A janela aceita `ui show` / `ui propose` de agentes (Configurações > Agentes e MCP > *Permitir que agentes de IA controlem a visualização*). Desativado, nenhum agente a alcança. Veja [MCP e agentes](mcp-and-agents.md#mostrar-coisas-ao-usuário). |
| `ui.launch` | `"off"` | Se um agente pode abrir uma janela do GitPoulpi quando nenhuma está aberta: `off`, uma predefinição (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) ou `custom`. |
| `ui.launch_command` | `""` | O modelo `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. Dividido em argumentos, sem shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (a fileira de abas oferece *Sair e cd aqui*) ou `auto` (toda saída muda a pasta do shell, e uma nova aba executa a entrada *Abrir em* padrão). Veja [Seguindo a pasta da aba ativa](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | O terminal em que os atalhos da área de trabalho (Configurações > Lançador) e a reabertura no Windows iniciam o GitPoulpi. `auto` escolhe entre os instalados (Windows: Windows Terminal, senão WezTerm, Alacritty, o console simples; Linux: `xdg-terminal-exec`, senão o primeiro terminal encontrado; macOS: iTerm2, Ghostty, WezTerm ou kitty se instalados, senão Terminal), `default` é o do sistema operacional, ou um id de terminal como `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Somente Windows: quando o exe é iniciado com clique duplo em um console próprio, o GitPoulpi se reabre em `ui.launch_terminal` e encerra. Um terminal que executa o exe diretamente (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) também é um console próprio, mas não uma janela de console clássica: ele nunca é relançado. Desativado: ele fica nesse console. |
| `ui.reuse_window` | `true` | Um clique em um atalho do GitPoulpi (`gitpoulpi launch`) mostra a janela de um GitPoulpi que já está aberto, em vez de iniciar outro. Desativado: cada clique inicia uma nova janela. |

### Imagens

| Chave | Padrão | Significado |
|---|---|---|
| `ui.image_view` | `true` | Mostra um arquivo binário que é uma imagem (PNG, JPEG, GIF, WebP, BMP, ...) como imagem na visualização de Diff e na Visualização de arquivo. Desativado: o aviso binário simples. |
| `ui.image_view_max_mib` | `32` | Imagens maiores que isto (MiB) não são decodificadas; uma ficha de informações aparece no lugar. |
| `ui.image_view_max_unit` | `"auto"` | A unidade em que as Configurações mostram o limite: `mib`, `gib` (1024 MiB) ou `auto`. Só de exibição: o limite é sempre `image_view_max_mib` MiB, de 1 a 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | Em um terminal sem protocolo de imagem: `halfblock` (caracteres de meio bloco coloridos) ou `card` (só a ficha de informações). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom a partir do qual a ampliação mostra pixels quadrados em vez de suavização: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Os painéis antes e depois compartilham um zoom e uma posição de rolagem. |

**Ainda não usadas** (aceitas, salvas, mas nada as lê):
`ui.graph_colorization` (removidas das Configurações;
ainda aceitas ao carregar), `ui.date_word_format` (removida das Configurações;
ainda aceita ao carregar). O antigo
`ui.diff_view_mode` é lido uma vez como `diff_layout` / `diff_hunks_only`.
O antigo `ui.diff_show_whitespace` (que queria dizer "mostrar as alterações só de
espaços em branco") é lido como `diff_ignore_whitespace = true` quando vale
`false` e o arquivo não define ele mesmo `diff_ignore_whitespace`; ele nunca liga
os símbolos e nunca é regravado. A variável de ambiente dele,
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE`, é lida do mesmo jeito.

## `[merge]`

Arquivo: `tui.toml`.

O editor de conflitos de merge ([Resolvendo conflitos de merge](merge-conflicts.md)). Configurações > Diff e editor o mostra.

| Chave | Padrão | Significado |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | A largura, em colunas, da área do editor a partir da qual A e B são mostrados lado a lado (linhas longas rolam para o lado: Shift+roda, Shift+setas). Mais estreito, ele mostra um lado de cada vez atrás de abas. `40` é o menor valor, `0` significa sempre lado a lado (o aviso abaixo de 40 colunas permanece). O editor oculta os painéis Refs e Status enquanto está aberto, então a área dele costuma ser a janela inteira. |

## `[keybindings]`

Arquivo: `tui.toml`.

Remapeia os atalhos da TUI; Configurações > Teclado e mouse o edita.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # padrão Ctrl+G
nav_prefix = "Alt+n"             # padrão Ctrl+N
settings   = ["Ctrl+,", "F2"]    # uma lista = alternativas
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # a tecla pressionada depois do prefixo git
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; um valor substitui os padrões
dessa ação, remover a linha os restaura. Acordes: `Ctrl+Shift+N`, `Alt+n`, `F2`,
`PageDown`, `Space`, `,`, `P` (= `Shift+p`). Uma entrada inválida nunca bloqueia
nada: a TUI a ignora, mantém o padrão e avisa na linha de status.
`[keybindings.sequence]` vincula as suas [`[[sequences]]`](config-toml.md#sequences) pelo id. Contextos, ids
de ação, padrões e as regras de conflito: [Atalhos de teclado](keybindings.md).
