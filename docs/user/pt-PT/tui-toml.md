[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · **Português (Portugal)** · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Referência de `tui.toml`

Todas as chaves de `tui.toml`, a sua predefinição e o que fazem: as definições de interface da UI de terminal. Onde está o ficheiro, como aparece e como é escolhido um valor: [Referência de configuração](config-reference.md). As definições comuns estão em [`config.toml`](config-toml.md).

Nas tabelas, **Reiniciar** significa que o valor é lido no arranque; tudo o resto
aplica-se de imediato (ou no próxima atualização, fetch ou fecho das
Definições).

## `[ui]` em `tui.toml`

**Log e grafo**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (uma imagem onde o terminal a consiga desenhar, caracteres nos outros), `image`, `text`. **Reiniciar.** |
| `ui.image_protocol` | `"auto"` | Como as imagens (grafo, avatares) chegam ao terminal: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = protocolo Kitty no kitty, no Ghostty, no iTerm2 3.7.7 ou posterior e num herdr com `kitty_graphics = true`; o protocolo iTerm2 no WezTerm e no Rio (transparência misturada), no iTerm2 mais antigo e no mintty (fundo opaco); sixel (a coluna do grafo e os avatares) no Windows Terminal, foot, Tabby, Konsole, mlterm, no tmux quando o terminal por trás aceita sixel, e em qualquer terminal cujas respostas no arranque mencionem sixel (um xterm iniciado com `-ti vt340`, um terminal do VS Code com imagens ativadas); carateres no zellij, screen e terminais desconhecidos. No tmux, as imagens kitty precisam de `kitty` aqui mais `allow-passthrough on` ([Multiplexadores](multiplexers.md)). Onde a pseudo-consola do terminal perde ou desloca imagens (WezTerm 20240203, Rio e mintty no Windows) use `ui.graph_renderer = "text"` ([Escolher um terminal](terminals.md#windows)). **Reiniciar.** |
| `ui.theme` | `"system"` | O tema de cores: um slug integrado (`gitpoulpi theme list` lista-os todos), o slug de um ficheiro em `<config>/themes/`, ou `system` (acompanha o fundo claro ou escuro do terminal, detetado no arranque; o valor antigo `default` significa o mesmo). `config set` rejeita nomes desconhecidos. Veja [Temas](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Paleta de faixas: `theme` (acompanha o tema) ou qualquer nome de paleta de faixas: `gitpoulpi`, `light`, `material`, `serie`, e as paletas dos outros temas. |
| `ui.graph_lane_background` | `"off"` | `off` ou `row_tint` (uma faixa ténue da cor da faixa atrás do grafo, mais uma barra na sua margem). **Aplicação: alternar tom das linhas do grafo** (`Ctrl+N Shift+Y`) alterna-o; **Aplicação: mudar tema de cores do grafo...** (`Ctrl+N Shift+T`) escolhe `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (só com `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` e `right` desenham uma coluna; uma janela com menos de 80 colunas volta a `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: se uma janela que moveu ou redimensionou (arraste a barra de título ou as margens, ou `Ctrl+N m`) mantém o seu lugar. Uma única definição para todas as janelas (cada uma memoriza o seu próprio lugar e tamanho): até o GitPoulpi fechar (predefinição), em disco para o próximo arranque (todas as janelas no mesmo `dialog_geometry.txt` na pasta de dados) ou de todo (cada janela abre no lugar e com o tamanho predefinidos). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: onde ficam os botões ao longo da barra (esquerda, meio, direita de uma linha; topo, meio, fundo de uma coluna). |
| `ui.toolbar_pr_pinned` | `true` | O botão de pull request fica fixo na extremidade da barra de ferramentas; `false` deixa-o seguir os outros botões. |
| `ui.statusbar_position` | `"bottom"` | `top` (acima dos separadores de repositório) ou `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (a última linha da janela, abaixo da barra de estado) ou `left` (uma coluna na margem esquerda; com menos de 80 colunas fica no topo). |
| `ui.graph_show_stashes` | `true` | Uma linha por stash no Log. |
| `ui.ref_connector` | `true` | Uma linha fina da etiqueta de uma ref até ao seu commit. |
| `ui.column_resize` | `"line"` | Como se agarra a fronteira de uma coluna no Log, no Radar e na coluna de commits das vistas de diff, de ficheiro e de blame. `line`: cada fronteira é um espaço de uma célula com uma pequena marca no cabeçalho; enquanto o ponteiro está na fronteira, no cabeçalho ou em qualquer ponto da tabela, é desenhada uma linha fina de destaque em toda a altura e um arrastamento a partir de qualquer ponto dela redimensiona. `header`: sem espaço nem marca; o primeiro carácter da célula de cabeçalho a seguir à fronteira acende-se e um arrastamento a partir daí redimensiona (só no cabeçalho). As teclas de dimensionamento e as linhas da paleta são as mesmas nos dois modos. |
| `ui.ref_tree` | `true` | Agrupar as branches e as tags em `/` em pastas na barra lateral Refs (`y` alterna). |
| `ui.tree_folders_first` | `true` | Na vista em árvore dos painéis de ficheiros (Alterações, detalhes, comparação), uma pasta lista as suas subpastas antes dos seus ficheiros; `false` mantém a ordem simples dos caminhos. A lista plana não muda (Definições > Log e grafo). |
| `ui.graph_ghost_ref` | `true` | A coluna Ref do Log mostra uma pílula esbatida com o nome da branch (senão a branch remota) a que pertence um commit sob o rato, quando o commit não tem ref própria e a coluna tem espaço; nunca uma tag. Uma branch eliminada é deduzida do assunto do commit de merge que a integrou e desenhada riscada. Passar o rato na pílula mostra o tipo. |
| `ui.reveal_on_ref_click` | `true` | Um único clique numa ref (branch, tag, branch remota, stash) no painel Refs desloca o Log até ao commit dela e faz a linha piscar; a seleção de commits não se move. |
| `ui.log_wip_counts_in_message` | `true` | Contagens das alterações WIP na mensagem WIP enquanto a coluna Alterações está oculta. |
| `ui.log_columns_layout` | `"fit"` | Como o Log dispõe as suas colunas. `fit`: cada coluna visível cabe exatamente no painel e só `message` se adapta; quando o painel é estreito, colunas inteiras cedem. `scroll`: as colunas mantêm a largura (`message` também), nenhuma cede, e a tabela desloca-se lateralmente quando é mais larga do que o painel. |
| `ui.log_column_widths_scroll` | vazio | Legado: as larguras das colunas do Log são agora por repositório, no seu `repo-state.toml` (`[log_columns]`, mapas `fit` e `scroll`, nome -> células; `scroll` pode conter `message`, `fit` nunca). Um repositório sem larguras guardadas usa as antigas `ui.log_column_widths` / `ui.log_column_widths_scroll`, se as tiver, senão é ajustado ao seu conteúdo na primeira abertura. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vazio | As colunas do Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) mostradas e a sua ordem, escritas quando oculta ou arrasta uma coluna; partilhadas por todos os repositórios. `message` não pode ser ocultada. `ui.log_column_widths` é legado (ver acima). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | vazio | As partes da [coluna de commits](interface-tour.md#a-coluna-de-commits) ao lado de um diff, só dela e à parte das do Log: as partes mostradas pelo nome (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; vazio é faixas, mensagem, autor e data), a sua ordem da esquerda para a direita pelos mesmos nomes (vazio é a ordem que acabou de ler; um nome omitido segue nessa ordem) e as larguras arrastadas, em células por parte (uma parte omitida é automática), gravadas quando escolhe, move ou dimensiona as partes. `message` não pode ser ocultada. Um ficheiro de sessão escrito antes de estas chaves existirem é lido uma vez para elas. |
| `ui.sidebar_sections_hidden` | vazio | As secções do painel esquerdo que ocultou (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), escritas a partir do menu de clique com o botão direito do painel ou da paleta. Pelo menos uma secção existente fica sempre visível. Esta é a predefinição: cada repositório pode ocultar as suas próprias secções (guardadas no seu ficheiro de estado) e esta chave vale para um repositório sem escolha própria; *Usar em todos os repositórios* grava-a. |
| `ui.sidebar_sections_scope` | `"repository"` | A quem pertence a escolha das secções do painel esquerdo: `repository` (cada repositório guarda a sua, sendo `ui.sidebar_sections_hidden` a predefinição) ou `global` (todos os repositórios mostram `ui.sidebar_sections_hidden`, e uma alteração é escrita aí). Mudar de uma para a outra nunca perde nenhum dos conjuntos: as escolhas por repositório ficam nos respetivos ficheiros de estado enquanto `global` estiver ativo. Definições: *Secções do painel esquerdo*. |
| `ui.language` | `"auto"` | O idioma da interface: `auto` (o locale do sistema, senão inglês), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Em direto.** `GITPOULPI_LANG` sobrepõe-se-lhe. Um idioma que não está nesta compilação mostra inglês. **Aplicação: mudar idioma...** (`Ctrl+N l`) também o define, com pré-visualização em direto. A saída da CLI e do MCP continua em inglês. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... continuam em inglês em todos os idiomas. `true`: o vocabulário git do idioma escolhido (em português "enviar", "puxar", "integrar", "etiqueta"...). **Em direto.** |
| `ui.git_terms_english` | `false` | Só ja, ko e zh-CN: mostrar as palavras git em inglês (stage, unstage, staged, unstaged...) em vez da sua transcrição. Sem efeito enquanto `ui.translate_git_terms` for `true`. **Em direto.** |
| `ui.mouse_enabled` | `true` | `false` deixa o rato (e a seleção de texto) ao terminal. **Reiniciar.** |
| `ui.mouse_scroll_lines` | `3` | Linhas do Log por passo da roda, de 1 a 20. **Reiniciar.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` pede ao terminal o protocolo de teclado kitty (para que `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` cheguem; só em Unix, o tmux nunca responde: veja [Multiplexadores](multiplexers.md#tmux)); `off` nunca pede. **Reiniciar.** |

**Avatares** (desativados por predefinição; ativá-los envia um hash SHA-256 dos
e-mails dos autores ao Gravatar, e consulta a sua conta GitHub/GitLab ligada)

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (no círculo do commit do grafo em imagem), `author` (na coluna Autor), `both` (os dois: o círculo do commit e a coluna Autor), `off`. O antigo `ui.show_avatars` (`true`) continua a ser lido como `author` enquanto `ui.avatars` estiver em falta. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (gerado localmente) ou `initials`. Num terminal sem protocolo de imagens usa-se sempre o emblema com as iniciais. |
| `ui.author_tooltip_avatar` | `false` | `true` mostra o avatar do autor na dica da célula Autor do Log (e da imagem no grafo), ao lado do nome e do e-mail; onde o terminal não desenha imagens, o avatar alternativo em vez disso. Sem efeito enquanto `ui.avatars` for `off`. |

**Apresentação do diff e do editor**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ou `split` (`m` num diff). |
| `ui.diff_hunks_only` | `true` | `false` mostra o ficheiro inteiro com as alterações no sítio (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | EB (`s`): desenha um espaço como `·`, uma tabulação como `→` e o fim de linha como `¬`, numa cor suave, nas linhas do diff e da vista Ficheiro. Uma cópia dá sempre o texto real. |
| `ui.diff_ignore_whitespace` | `false` | Ignorar espaços em branco (o menu `⋯` da barra do diff, `Shift+S`): uma linha removida e a linha adicionada em que se tornou, iguais depois de retirados os espaços em branco, aparecem como uma única linha inalterada, e um hunk sem outra alteração desaparece. Desativado: as alterações só de espaços em branco aparecem. |
| `ui.diff_word_wrap` | `false` | Quebrar as linhas longas do diff (`w`; Definições > Diff e editor). |
| `ui.diff_intraline` | `true` | Pinta as palavras alteradas de uma linha alterada com um fundo mais forte (paleta `Diff: alternar o destaque das palavras alteradas`; Definições > Diff e editor). |
| `ui.minimap` | `false` | Um minimapa ao lado da barra de deslocação do diff e do editor (`M`). |
| `ui.text_cursor` | `"terminal"` | Onde se mostra o cursor de texto de um campo em foco: `terminal` põe aí o cursor do próprio terminal (uma barra intermitente, pelo que as definições de cursor do terminal e a janela de candidatos de um método de entrada o acompanham; oculto quando nenhum campo tem o teclado e reposto no seu próprio estilo de cursor ao sair), `drawn` desenha o glifo de cursor próprio do GitPoulpi e mantém o cursor do terminal oculto. Em direto. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` ou `16`: com quantas cores desenhar. `auto` é truecolor exceto no Terminal da Apple (256), na consola Linux (16) e em terminais `*-256color` sem `COLORTERM` (256). Em direto. Veja [Temas](themes.md). |
| `ui.input_color` | `"theme"` | Fundo dos campos de texto: `theme` (o do próprio tema), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | A cor `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | O compositor de commits de IA abre com os ficheiros de cada proposta `expanded` ou `collapsed`. |
| `ui.blame_side` | `"right"` | Que lado da vista Blame tem a coluna de anotações (avatar, autor, idade, resumo): `right` (por omissão) ou `left`. |
| `ui.blame_width` | `46` | Largura da coluna de anotações do Blame em células (24 a 90). Arraste a sua margem ou prima `<` / `>` na vista; a nova largura é guardada aqui. |
| `ui.pr_terminology` | `"auto"` | `auto` (Pull Request no GitHub, Merge Request no GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Oculta o chip da barra de ferramentas com o último pull request ou merge request da branch em checkout quando este é fechado ou o merge é feito; aparece em seu lugar o chip esbatido "+ PR" (iniciar um novo pedido), como se a branch não tivesse nenhum. `false`: o chip mostra sempre o último pedido, seja qual for o estado. |

As opções do diff que altera dentro de um diff são guardadas aqui de imediato e
usadas por todos os diffs abertos depois.

**Datas**: `ui.date_format` (`"YYYY-MM-DD"`, a coluna de data do Blame / Histórico do ficheiro),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, a coluna Data do Log) e
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, os detalhes do commit, a dica da
coluna Data e *Copiar > Data*). Marcadores: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (dia da semana, completo / abreviado) `HH` `mm` `ss`; qualquer outra
coisa é copiada tal como está. Os nomes dos meses e dos dias da semana seguem
`ui.language`, e um mês escrito depois de um número de dia está no genitivo
quando o idioma o tem (russo, ucraniano, polaco, checo). Uma sequência
`D MMMM YYYY` é escrita com o ano primeiro em japonês, chinês e coreano
(`2024年3月5日`). `ui.date_locale` (`"system"`, a predefinição, ou `"english"`)
mantém os nomes em inglês seja qual for o idioma.

**Agentes, terminais e a pasta do separador**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | A janela aceita sequer `ui show` / `ui propose` de agentes (Definições > Agentes e MCP > *Permitir que agentes de IA controlem a vista*). Desativado, nenhum agente a alcança. Veja [MCP e agentes](mcp-and-agents.md#mostrar-coisas-ao-utilizador). |
| `ui.launch` | `"off"` | Se um agente pode abrir uma janela do GitPoulpi quando não há nenhuma aberta: `off`, uma predefinição (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) ou `custom`. |
| `ui.launch_command` | `""` | O modelo `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. Dividido em argumentos, sem shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (a linha de separadores oferece *Sair e cd aqui*) ou `auto` (cada saída muda a pasta da shell, e um novo separador executa a entrada predefinida de *Abrir em*). Veja [Seguir a pasta do separador ativo](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | O terminal em que os atalhos do ambiente de trabalho (Definições > Lançador) e o relançamento no Windows iniciam o GitPoulpi. `auto` escolhe entre os instalados (Windows: Windows Terminal, senão WezTerm, Alacritty, a consola simples; Linux: `xdg-terminal-exec`, senão o primeiro terminal encontrado; macOS: iTerm2, Ghostty, WezTerm ou kitty se instalados, senão Terminal), `default` é o do sistema operativo, ou um id de terminal como `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Apenas Windows: quando o exe é iniciado com clique duplo numa consola própria, o GitPoulpi reabre-se em `ui.launch_terminal` e termina. Um terminal que executa o exe diretamente (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) também é uma consola própria, mas não uma janela de consola clássica: nunca é relançado. Desativado: fica nessa consola. |
| `ui.reuse_window` | `true` | Um clique num atalho do GitPoulpi (`gitpoulpi launch`) mostra a janela de um GitPoulpi que já está aberto, em vez de iniciar outro. Desativado: cada clique inicia uma nova janela. |

### Imagens

| Chave | Predefinição | Significado |
|---|---|---|
| `ui.image_view` | `true` | Mostrar um ficheiro binário que é uma imagem (PNG, JPEG, GIF, WebP, BMP, ...) como imagem na vista Diff e na vista de ficheiro. Desativado: o aviso binário habitual. |
| `ui.image_view_max_mib` | `32` | As imagens maiores que isto (MiB) não são descodificadas; aparece uma ficha de informações. |
| `ui.image_view_max_unit` | `"auto"` | A unidade em que as Definições mostram o limite: `mib`, `gib` (1024 MiB) ou `auto`. Só de apresentação: o limite é sempre `image_view_max_mib` MiB, de 1 a 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | Num terminal sem protocolo de imagem: `halfblock` (caracteres de meio bloco coloridos) ou `card` (só a ficha de informações). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom a partir do qual ampliar mostra píxeis quadrados em vez de suavizar: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Os painéis antes e depois partilham o mesmo zoom e posição de deslocação. |

**Ainda não usadas** (aceites, guardadas, mas nada as lê):
`ui.graph_colorization` (removidas das Definições;
ainda aceites ao carregar), `ui.date_word_format` (removida das Definições; ainda
aceite ao carregar). O antigo
`ui.diff_view_mode` é lido uma vez como `diff_layout` / `diff_hunks_only`.
O antigo `ui.diff_show_whitespace` (que significava "mostrar as alterações só de
espaços em branco") é lido como `diff_ignore_whitespace = true` quando vale
`false` e o ficheiro não define ele próprio `diff_ignore_whitespace`; nunca ativa
os símbolos e nunca é reescrito. A sua variável de ambiente
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE` é lida da mesma forma.

## `[merge]`

Ficheiro: `tui.toml`.

O editor de conflitos de merge ([Resolver conflitos de merge](merge-conflicts.md)). As Definições > Diff e editor mostram-no.

| Chave | Predefinição | Significado |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | A largura, em colunas, da área do editor a partir da qual A e B são mostrados lado a lado (as linhas longas deslocam-se na horizontal: Shift+roda, Shift+setas). Mais estreito, mostra um lado de cada vez atrás de separadores. `40` é o valor mais baixo, `0` significa sempre lado a lado (o aviso abaixo de 40 colunas mantém-se). O editor oculta os painéis Refs e Status enquanto está aberto, por isso a sua área é normalmente a janela inteira. |

## `[keybindings]`

Ficheiro: `tui.toml`.

Reatribui os atalhos da TUI; as Definições > Teclado e rato editam-no.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # predefinição Ctrl+G
nav_prefix = "Alt+n"             # predefinição Ctrl+N
settings   = ["Ctrl+,", "F2"]    # uma lista = alternativas
tab_menu   = []                  # sem tecla

[keybindings.git_prefix]         # a tecla premida depois do prefixo git
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; um valor substitui as
predefinições dessa ação, remover a linha restaura-as. Acordes: `Ctrl+Shift+N`,
`Alt+n`, `F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Uma entrada incorreta
nunca bloqueia nada: a TUI ignora-a, mantém a predefinição e di-lo na linha de
estado.
`[keybindings.sequence]` associa as suas [`[[sequences]]`](config-toml.md#sequences) por id.
Contextos, ids de ações, predefinições e as regras de conflito:
[Atalhos de teclado](keybindings.md).
