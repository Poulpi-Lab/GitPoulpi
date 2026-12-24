[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · **Português (Portugal)** · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Referência de `config.toml`

Todas as chaves de `config.toml`, a sua predefinição e o que fazem: as definições comuns a todas as formas de usar o GitPoulpi. Onde está o ficheiro e como é escolhido um valor: [Referência de configuração](config-reference.md). As definições de interface da UI de terminal estão em [`tui.toml`](tui-toml.md).

Nas tabelas, **Reiniciar** significa que o valor é lido no arranque; tudo o resto
aplica-se de imediato (ou no próxima atualização, fetch ou fecho das
Definições).

## `[general]`

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `general.default_backend` | `"git2"` | A grafia antiga do backend principal do git: `git2` ou `system`. Continua a ser lida quando `git_backend.main` não está definido (e a sua variável ou `--backend` continuam a sobrepor-se a um `git_backend.main` no ficheiro). As Definições escrevem `git_backend.main` e removem esta chave. Veja [`[git_backend]`](#git_backend-que-implementação-faz-o-trabalho-do-git). |
| `general.auto_stash` | `"ask"` | Quando alterações locais bloqueiam um checkout (incluindo o de uma nova branch), pull, merge, rebase, cherry-pick, revert ou pop/apply de stash: `ask` (uma caixa de diálogo na TUI; a CLI e o MCP falham e indicam `--autostash`), `always` (stash, executar, pop) ou `never` (recusar). Veja [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | O auto-stash leva também os ficheiros não acompanhados. |
| `general.initial_commits_in_graph` | `5000` | Commits que o Log carrega primeiro (pelo menos 500). Mais custa memória e tempo de desenho em repositórios enormes. |
| `general.lazy_load_commits_in_graph` | `true` | Carregar commits mais antigos à medida que se desloca perto do fim. Desativado: o Log pára na contagem inicial. |
| `general.commits_per_lazy_page` | `1000` | Commits por página em segundo plano (pelo menos 50). |
| `general.max_commits_in_graph` | `100000` | Onde o carregamento progressivo pára (cerca de 300 bytes por commit); `0` = sem limite. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch All em segundo plano a cada N minutos, de 0 a 60; `0` = desativado. **Reiniciar.** |
| `general.auto_fetch_interval_unit` | `"auto"` | A unidade em que as Definições mostram o intervalo: `minutes`, `hours` ou `auto`. Só de apresentação: o intervalo é sempre `auto_fetch_interval_minutes` minutos. `auto` (e uma configuração sem a chave) escolhe a maior unidade que divide os minutos exatamente (60 lê-se "1 hora", 45 "45 minutos"); uma unidade que não serve é ignorada. As Definições escrevem as duas chaves; um GitPoulpi mais antigo ignora a unidade e continua a ler os minutos. |
| `general.fetch_on_tab_open` | `true` | Fetch All quando um separador abre (ignorado se o GitPoulpi fez fetch desse repositório há menos de 60 s). |
| `general.post_quantum_tls` | `true` | Oferece a troca de chaves híbrida pós-quântica X25519MLKEM768 nas ligações seguras do próprio GitPoulpi: alojamento e gestores de issues, fornecedores de IA, avatares, tipos de letra e transferências de atualizações. Ativada por predefinição. Desative se um proxy ou um servidor antigo recusar a ligação. O tráfego do próprio git (incluindo SSH) não é afetado. Uma alteração aplica-se a partir da ligação seguinte. O passo de uma atualização executado como administrador não lê este ficheiro e oferece sempre o grupo híbrido. |
| `general.auto_prune` | `true` | Os fetches também fazem prune das branches de acompanhamento remoto que já não existem. Não pode ser desfeito: uma ref removida pelo prune volta no fetch seguinte se a branch reaparecer. Defina `false` para as manter. |
| `general.auto_prune_tags` | `false` | Um fetch também elimina as tags locais que o remoto eliminou (só as que estavam nele; uma tag que nunca enviou é mantida). Git 2.41+. |
| `general.hosting_post_as` | `""` | O nome com que as mensagens a um host são publicadas quando o token do repositório é o de um bot (um token de GitHub App), por exemplo `my-app[bot]`: aparece em todas as caixas de texto e serve para reconhecer os seus próprios comentários. Vazio: pedido ao host, senão aprendido com a primeira publicação. Um repositório pode substituí-lo (Definições, SSH e credenciais do repositório). |
| `general.hosting_refresh_minutes` | `5` | Atualização das listas de pull requests / issues e do chip da barra de ferramentas, de 0 a 120; `0` = só a pedido e por eventos. |
| `general.hosting_refresh_unit` | `"auto"` | A unidade em que as Definições mostram a atualização: `minutes`, `hours` ou `auto`, lida como `general.auto_fetch_interval_unit`. Só de apresentação. |
| `general.keep_submodules_up_to_date` | `false` | Depois de um checkout ou pull, `git submodule update --init --recursive` quando um submódulo está fora de sintonia. Veja [Submódulos](submodules.md). |
| `general.default_branch_name` | `"main"` | Primeira branch de um repositório criado com Init; vazio deixa o git decidir. Não renomeia nada. |
| `general.delete_orig_files_after_merge` | `false` | Depois de um merge concluído, apagar os ficheiros de cópia `*.orig`. |
| `general.optimistic_display` | `false` | «Mostrar de imediato as alterações de refs»: apagar, mudar o nome, criar ou fazer fast-forward de uma branch e criar, mover ou apagar uma tag mostram de imediato o resultado esperado (a pílula retirada, movida ou acrescentada, em itálico como pendente) até chegarem as refs reais; uma ação que falha é revertida e a barra de estado indica-o. Até lá, uma ação sobre uma ref pendente é recusada, com o motivo. Aplica-se em direto. |
| `general.remember_tabs` | `true` | Reabrir os separadores da última sessão. Desativado, um arranque dentro de um repositório abre apenas esse repositório, e um arranque fora de um repositório abre apenas o Início. **Reiniciar.** |
| `general.radar_enabled` | `true` | O [Radar](radar.md): o seu separador, os comandos da paleta, `Alt+R` e a sua obtenção em segundo plano. Desativado, oculta tudo isto e nada é obtido para ele. Aplica-se de imediato; não aparece numa compilação sem a funcionalidade `radar`. |
| `general.startup_tab_in_repo` | `"current-repo"` | O separador em que um arranque abre quando a pasta de onde parte está dentro de um repositório: `"current-repo"` (o separador desse repositório, aberto se necessário), `"last"` (o separador ativo no último encerramento), `"home"` ou `"radar"`. Um repositório indicado com `--repo` abre sempre o próprio separador. `"last"` passa a Início com `remember_tabs` desativado ou se não houver nada lembrado; `"radar"` passa a Início se o Radar estiver desativado ou fora da compilação. Lido uma vez no arranque; exige reinício. |
| `general.startup_tab_outside_repo` | `"home"` | O separador em que um arranque abre quando a pasta de onde parte não é um repositório (uma pasta de utilizador, por exemplo): `"home"`, `"last"` ou `"radar"`. `"last"` passa a Início com `remember_tabs` desativado ou se não houver nada lembrado; `"radar"` passa a Início se o Radar estiver desativado ou fora da compilação. Lido uma vez no arranque; exige reinício. |
| `general.startup_tab_launcher` | `"last"` | O separador em que um arranque abre quando o GitPoulpi é iniciado pelo atalho do ambiente de trabalho ou do menu Iniciar que ele criou (passam `--launcher`), seja qual for a pasta: `"home"`, `"last"` ou `"radar"`. Tem prioridade sobre as duas definições acima. `"last"` passa a Início com `remember_tabs` desativado ou se não houver nada lembrado; `"radar"` passa a Início se o Radar estiver desativado ou fora da compilação. Lido uma vez no arranque; exige reinício. |
| `general.group_worktree_tabs` | `true` | Mantém os separadores dos worktrees associados a um repositório logo a seguir ao separador desse repositório: quando um worktree abre, quando um separador de worktree é arrastado para longe (volta a colar-se ao seu grupo; o separador do repositório é a cabeça do grupo e os seus worktrees seguem-no) e quando a opção é ativada. Desativado, os separadores ficam onde os pôr. |
| `general.undo_depth` | `100` | Quantas operações o Desfazer consegue recuar; `0` = ilimitado. |
| `general.conflict_detection` | `true` | Deteção proativa de conflitos: um selo no Log quando a integração da branch atual na branch de que partiu daria conflito, calculado em segundo plano (um merge em memória: nada muda nos seus ficheiros, no índice nem nas refs). Um repositório pode desativá-la para si (`[preferences] conflict_detection`). As branches base com que compara têm listas próprias: [`[conflict_prevention]`](#conflict_prevention-listas-de-branches-base). Veja [Resolver conflitos de merge](merge-conflicts.md#prevenção-de-conflitos). |
| `general.dev_mode` | ausente (automático) | Para quem compila o GitPoulpi a partir de um clone do código; nunca aparece nas Definições. Ausente: ativado quando o executável em uso está em `<checkout>/target/<profile>/` (`Cargo.toml` e `crates/gitpoulpi-tui` ao lado de `target`). `true` / `false` força-o. O modo de programador só desbloqueia `ui.launcher_build`. A compilação do workspace do ambiente de trabalho também conta: `<checkout>/desktop/target/<profile>/`. |
| `general.undo_enabled` | `true` | `false`: sem qualquer registo de desfazer (o mais rápido), o histórico de desfazer é apagado, os botões Desfazer/Refazer desaparecem. Veja [Desfazer e refazer](undo-redo.md). |
| `general.journal_outside` | `true` | Regista o que uma shell ou um agente de IA faz a branches, tags, stashes e HEAD como entradas do histórico de desfazer, marcadas como externas, para que `Ctrl+Z` as possa desfazer. As edições a ficheiros nunca são capturadas. Requer `undo_enabled`. Veja [Desfazer e refazer](undo-redo.md#alterações-feitas-fora-do-gitpoulpi). |
| `general.active_profile` | `""` | Id da identidade `[[profiles]]` com que os commits são feitos. Vazio, ou um perfil com nome ou e-mail em branco: `user.name` / `user.email` do git. |
| `general.external_editor` | `""` | Comando para *Abrir no editor externo* de um ficheiro, por ex. `code -r {file}`. Vazio: o VS Code quando instalado, senão o predefinido do sistema. |
| `general.external_diff_tool` | `""` | Comando para *Abrir na ferramenta de diff externa*: `{local}` (versão commitada / HEAD), `{remote}` (versão da árvore de trabalho / índice). Vazio: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Comando para *Abrir na ferramenta de merge externa* numa ficha de conflito (um ficheiro binário, LFS ou demasiado grande): `{base}`, `{local}` (A, atual), `{remote}` (B, recebido) e `{merged}` (o ficheiro onde a ferramenta escreve o resultado; o GitPoulpi faz stage dele quando a ferramenta termina com êxito). Vazio: `git mergetool --no-prompt`. |
| `general.file_explorer` | por SO | Comando para *Mostrar na pasta*: `{path}` (o ficheiro), `{dir}` (a sua pasta). Predefinições: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Os três modelos de comando são primeiro divididos em argumentos (`"..."` agrupa
uma palavra), depois os marcadores são preenchidos, de modo que caminhos com
espaços continuam a ser um só argumento. Nenhuma shell está envolvida.

```toml
[[profiles]]                # identidades de commit (Definições > Perfis)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` em `config.toml`

As poucas chaves de `[ui]` que são iguais seja qual for a interface que usa: as ferramentas externas desta máquina, a identidade desta instalação, os serviços de rede consultados para os avatares e as predefinições de `log --format mermaid`. São lidas apenas de `config.toml`; as outras chaves de `[ui]` estão em [`tui.toml`](tui-toml.md#ui-em-tuitoml).

**Abrir uma pasta noutro sítio**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.terminal_launch` | `"auto"` | Antigo, veja abaixo e [Abrir em](open-in.md). Como o antigo *Terminal aqui* abria um terminal: `auto` (a predefinição `ui.launch`, senão `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), uma predefinição, ou `custom`. |
| `ui.terminal_launch_command` | `""` | O modelo `custom`; `{repo}` é a pasta. |
| `ui.open_in` | *(em falta)* | A lista [Abrir em](open-in.md), um array de tabelas `[[ui.open_in]]` com `label` e `command`. Em falta significa "ainda não configurada": a lista é calculada a partir das chaves antigas `ui.terminal_launch*` (um valor diferente de `auto` passa a ser a primeira entrada), do explorador de ficheiros do SO, dos multiplexadores e terminais detetados no ambiente (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) e dos editores encontrados no `PATH`. A primeira gravação a partir das Definições escreve a lista. `open_in = []` é uma lista vazia. Não se define com `config set` (edite o ficheiro). |
| `ui.open_in_default` | `""` | Etiqueta da entrada que "Abrir no predefinido" executa; vazio ou desconhecido significa a primeira entrada. |

Os comandos de **`ui.open_in`** são primeiro divididos em argumentos (espaços em branco, `'...'`, `"..."`), depois as variáveis são substituídas dentro de cada argumento, de modo que uma pasta com espaços continua a ser um só argumento; nenhuma shell está envolvida a menos que o comando inicie uma (`sh -c '... "$GITPOULPI_CWD"'`). Variáveis: `${cwd}` (a pasta do separador), `${repo}` (raiz do repositório), `${name}` (nome base da pasta), `${branch}` (vazio em detached), `${web_url}` (a página web do remoto `origin` quando é um projeto GitHub ou GitLab, senão vazio; uma entrada que o use recusa-se a executar quando está vazio), `${env:NAME}` (vazio quando não definida). O antigo `{repo}` continua a significar `${cwd}`. Qualquer outro `${...}` é um erro que o nomeia. Exemplo:

```toml
[ui]
open_in_default = "Herdr: new tab"

[[ui.open_in]]
label = "Herdr: new tab"
command = "herdr tab create --workspace ${env:HERDR_WORKSPACE_ID} --cwd ${cwd} --focus"

[[ui.open_in]]
label = "VS Code"
command = "code ${cwd}"
```

Antigo: `ui.terminal_launch` e `ui.terminal_launch_command` continuam a ser lidos (semeiam a lista enquanto `ui.open_in` estiver em falta: `custom` passa a "Terminal (custom)" com `{repo}` reescrito para `${cwd}`, o id de uma predefinição passa a essa predefinição) mas foram substituídos por `ui.open_in`.

**Editores de imagem**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.image_editors` | *(em falta)* | Os editores de imagem de "Editar em", um array de tabelas `[[ui.image_editors]]` com `label` e `command`. Em falta significa "ainda não configurada": a lista são os editores detetados nesta máquina (programas no `PATH`, instalações Flatpak, pastas de instalação conhecidas no Windows, `/Applications` no macOS), depois a aplicação predefinida do SO. A primeira gravação a partir das Definições escreve a lista. `image_editors = []` é uma lista vazia. Não se define com `config set` (edite o ficheiro). |
| `ui.image_editor_default` | `""` | Etiqueta do editor que "Editar em predefinido" executa; vazio ou desconhecido significa a primeira entrada. |

Os comandos de **`ui.image_editors`** são primeiro divididos em argumentos (espaços em branco, `'...'`, `"..."`), depois as variáveis são substituídas dentro de cada argumento, de modo que um caminho com espaços continua a ser um só argumento; nenhuma shell está envolvida. Variáveis: `${file}` (o caminho absoluto da imagem), `${dir}` (a sua pasta), `${name}` (o seu nome de ficheiro), `${repo}` (a raiz do repositório, vazio numa cópia temporária), `${env:NAME}` (vazio quando não definida). Qualquer outro `${...}` é um erro que o nomeia. Uma imagem que não é o ficheiro da árvore de trabalho (a versão de um commit, o índice, um ficheiro eliminado) é aberta como uma **cópia temporária só de leitura**, para que um editor não possa tocar no repositório. Os editores sem linha de comandos (Affinity Photo da Microsoft Store, algumas instalações do Photoshop) não estão nas predefinições: escreva uma entrada personalizada. Exemplo:

```toml
[ui]
image_editor_default = "GIMP"

[[ui.image_editors]]
label = "GIMP"
command = "gimp ${file}"

[[ui.image_editors]]
label = "Paint.NET"
command = "\"C:\\Program Files\\paint.net\\paintdotnet.exe\" ${file}"
```

**Lançador e identidade**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.logo_color` | `""` | Combinação de cores do logótipo na janela Acerca do GitPoulpi, um slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); vazio ou desconhecido significa a predefinição da compilação (`lavender`). Escrita quando clica no logótipo ou escolhe uma cor no Acerca. |
| `ui.command_alias` | `""` | O nome do comando que inicia o GitPoulpi a partir de um terminal, por exemplo `gp` (Definições > Lançador, `gitpoulpi alias create`). Vazio: nenhum. Apenas letras, dígitos, `-`, `_` e `.`. É só o nome que o botão **Criar: alias de comando** usa; nada existe até o criar. |
| `ui.command_alias_add` | `""` | O nome do segundo comando, por exemplo `gpa`, que executa `gitpoulpi --add`: abre a pasta atual num novo separador do GitPoulpi que já está aberto (Definições > Lançador, `gitpoulpi alias create gpa --add`). Vazio: nenhum. Mesmas regras de nome; criado em conjunto com `ui.command_alias` pelo botão **Criar**. |
| `ui.launcher_build` | `"current"` | Só no modo de programador (veja `general.dev_mode`; só então aparece em Definições > Lançador, ignorado nos outros casos). `"current"`: os atalhos e o alias de comando iniciam a compilação que os criou. `"newest"`: iniciam a compilação mais recente entre `target/dist` e `target/release` do clone, decidida a cada clique, e iniciar uma ou outra nunca os reescreve. Para o programa de ambiente de trabalho, `"newest"` escolhe entre `desktop/target/dist` e `desktop/target/release`, nunca uma compilação do terminal. |

**Pesquisa de avatares**

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Ordem de pesquisa: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Um host GitLab só é consultado através de um perfil ligado. |

**Predefinições do Mermaid** (`log --format mermaid`; o Copiar como Mermaid gitGraph do Log lembra as suas escolhas a partir da janela)

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Detalhe do Copiar como Mermaid gitGraph do Log: `structure`, `refs`, `subjects`, `full` (memorizado a partir do popup; o valor por omissão de `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Direção desse grafo: `lr` (da esquerda para a direita) ou `tb` (de cima para baixo). |
| `ui.mermaid_fence` | `false` | Envolve o script Mermaid copiado num bloco de código `mermaid`. |
| `ui.mermaid_subject_width` | `40` | Os assuntos dos commits são cortados neste número de carateres nos ids do Mermaid (`subjects`, `full`). |

## `[editor]`

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `editor.tab_size` | `4` | Colunas por paragem de tabulação, de 1 a 8 (editor e diffs). |
| `editor.eol` | `"auto"` | Fim de linha que o editor integrado escreve: `auto` (mantém o do ficheiro), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Cores da linguagem no editor. |
| `editor.line_numbers` | `true` | Números de linha no editor e nos diffs. |
| `editor.follow_selection` | `true` | Com o editor aberto, selecionar outro ficheiro no painel direito também o abre no editor, depois de perguntar se as alterações por guardar devem ser guardadas. Um ficheiro que não pode ser editado abre na vista habitual; um ficheiro de um commit sai do editor para o seu diff. |

## `[git]`, `[credentials]`, `[ssh]`

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `git.pull_mode` | `"merge"` | O que o Pull faz (botão, `Ctrl+G p`, `Git: pull`): `merge` (fast-forward quando possível), `ff_only`, `rebase`. Sempre passado explicitamente ao git. O antigo `fetch_all` é lido como `merge`. |
| `git.push_behavior` | `"direct"` | `direct` faz push para o remoto predefinido; `ask` mostra primeiro o menu de remotos. |
| `git.push_group_preflight` | `true` | Antes de fazer push de uma branch para vários remotos, verifica primeiro cada destino (`ls-remote`, mais um fetch desse remoto apenas se diferir), para que um problema num remoto posterior seja encontrado antes do primeiro push. |
| `git.commit_graph_maintenance` | `true` | Mantém atualizado o ficheiro commit-graph do git (`objects/info/commit-graph`, o único ficheiro que a libgit2 também lê) de cada repositório aberto: o daemon escreve-o com `git commit-graph write --reachable --changed-paths` quando falta ou quando a ponta de uma branch não está nele (commits novos, um fetch), alguns segundos depois de um pedido para o repositório, com prioridade baixa, uma escrita de cada vez, nunca por cima do bloqueio de outro programa. Respeita `core.commitGraph = false`. `false`: o GitPoulpi nunca o escreve. Ligado por predefinição porque o próprio git mantém o ficheiro por predefinição (`gc.writeCommitGraph`) e é uma cache, não uma definição: nada muda na sua configuração. Aplica-se em direto. |
| `git.merge_fast_forward` | `"never"` | O que um merge que inicia (menu da branch, arrastar e largar, paleta, `gitpoulpi merge`) faz quando a branch podia avançar por fast-forward: `never` faz sempre um commit de merge (`--no-ff`), `allowed` faz fast-forward quando possível (a predefinição do git, aplica-se `merge.ff`), `only` faz fast-forward ou recusa. A escolha própria de um repositório (Definições > Opções de merge, `merge_fast_forward` no seu `repo-state.toml`) prevalece; as opções `--ff`, `--no-ff` e `--ff-only` da CLI prevalecem sobre ambas. Em direto. |
| `git.default_encoding` | `"utf-8"` | Codificação para texto que **não** é UTF-8 válido (conteúdo de ficheiros, blame, diffs, mensagens de commit sem cabeçalho `encoding`): qualquer etiqueta WHATWG (`windows-1252`, `shift_jis`, ...). Apenas visualização; o stage nunca recodifica. Um repositório pode sobrepor-se-lhe. |
| `git.lfs_enabled` | `true` | Mostrar e controlar o Git LFS. Um repositório pode sobrepor-se-lhe. Veja [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Antes de um pull ou push de um repositório que usa LFS, instalar os seus filtros LFS / hook pre-push (`git lfs install --local`, só este repositório) quando em falta. Veja [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Não usadas*: o `core.autocrlf` / `core.eol` de um repositório são definições do próprio git, editadas em Definições > Git e codificação (ou `gitpoulpi repo-config`). O mesmo vale para `core.fsmonitor` e `core.untrackedCache` (os interruptores da página escrevem `true` ou removem a chave). |
| `credentials.https_mode` | `"credential_helper"` | Autenticação HTTPS para fetch, pull, push, clone: `credential_helper` (o do git), `prompt` (ignora os helpers; o git pergunta num terminal, por isso falha no daemon em segundo plano), `none` (apenas remotos públicos). Os antigos valores `encrypted_file` são lidos como `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Tipo criado por *Gerar par de chaves*: `ed25519`, `rsa` (4096 bits), `ecdsa` (NIST P-256); o ficheiro é `gitpoulpi_<type>`. O próprio SSH usa sempre o seu ssh-agent e a sua configuração ssh. |
| `ssh.private_key_path`, `ssh.public_key_path` | não definidas | Registadas por *Gerar par de chaves*. Quando `ssh.private_key_path` está definida, fetch, pull, push e clone executam o git com `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` faz o mesmo (o ssh escolhe a chave correspondente do agente) quando o caminho privado está vazio. Um `GIT_SSH_COMMAND`/`GIT_SSH` no ambiente ou um `core.sshCommand` na configuração do git (a fixação por repositório, `gitpoulpi ssh-command set --key`) tem prioridade. Lidas antes de cada transferência, por isso as alterações aplicam-se à seguinte. |

## `[git_backend]` (que implementação faz o trabalho do git)

Definições > **Backend do git**. Em direto: o daemon lê-as a cada pedido, por isso uma
alteração aplica-se à operação seguinte sem reiniciar (um `--backend` com que o daemon
foi iniciado continua a prevalecer para o backend principal).

```toml
[git_backend]
main = "system-git"           # absent: general.default_backend, else libgit2

[git_backend.operations]
status = "libgit2"            # absent or "inherit": the main backend
```

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `git_backend.main` | não definido (libgit2) | `libgit2` (no processo, sem processo para a maior parte das leituras; o que não consegue fazer exatamente como o git continua a passar ao programa `git`), `system-git` (o `git` instalado) ou `wsl` (git dentro de uma distribuição do WSL, só Windows, veja [git no WSL](#git-no-wsl)). As palavras antigas `git2` e `system` são aceites. |
| `git_backend.wsl_distro` | `""` | A distribuição do WSL em que `wsl` executa o git, tal como `wsl --list` a nomeia; vazio: a distribuição predefinida do WSL. O valor próprio de um repositório prevalece. |
| `git_backend.operations.repository` | `"inherit"` | Abrir e criar repositórios (ainda não há repositório, por isso a escolha própria de um repositório não se aplica). |
| `git_backend.operations.status` | `"inherit"` | O estado e o estado do rebase. A libgit2 continua a usar `git` num repositório LFS e durante um rebase em curso. |
| `git_backend.operations.log` | `"inherit"` | O Log, as mensagens e estatísticas dos commits, o reflog, os nomes do mailmap. A libgit2 continua a usar `git` para um log filtrado por caminho. A contagem total de commits é `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Os diffs. A libgit2 continua a usar `git` para os diffs da árvore de trabalho e do índice num repositório LFS. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Conteúdo de ficheiros, listagens de árvores, pesquisa na árvore, listas de ponteiros LFS. |
| `git_backend.operations.refs` | `"inherit"` | Listas de branches, tags, remotos, stashes, worktrees e submódulos; resolução de revisões, bases de merge, à frente/atrás. |
| `git_backend.operations.conflicts` | `"inherit"` | Listas e estágios de conflitos, previsão de conflitos. Quando há conflitos, a sua listagem e o merge a 3 vias de um ficheiro usam `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, descartar. Hunks e linhas, e tudo num repositório LFS, usam `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Com hooks de commit, ou ao concluir um merge, um cherry-pick ou um revert, a libgit2 passa o commit ao `git`. |
| `git_backend.operations.branches` | `"inherit"` | Criar, mudar o nome, apagar, definir o upstream, fast-forward. O fast-forward da branch atual, e tudo num repositório LFS, usam `git`. |
| `git_backend.operations.tags` | `"inherit"` | Criar, apagar, anotar e mover tags. |
| `git_backend.operations.reset` | `"inherit"` | Reset: só o `soft` é feito pela libgit2; `mixed` e `hard` usam sempre `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword e amend. |
| `git_backend.operations.config` | `"inherit"` | A configuração git do repositório, o seu comando SSH, os URL dos remotos (um remoto ainda sem URL usa `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Os instantâneos do histórico de desfazer; o próprio histórico de desfazer tenta primeiro a libgit2, seja qual for a escolha. |

Cada chave `git_backend.operations.*` acima aceita `inherit`, `libgit2`, `system-git` ou `wsl` (só Windows).

As famílias que só um programa git faz aceitam `inherit`, `system-git` ou `wsl` (só Windows); `libgit2` é aceite, mas nunca responde por elas. `inherit` usa o backend principal quando é um programa git (`system-git` ou `wsl`); caso contrário, `system-git`.

| Chave | Predefinição | O que cobre |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, verificações de remotos e refs remotas. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, o checkout de uma branch de acompanhamento, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick e revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktrees. |
| `git_backend.operations.submodules` | `"inherit"` | Submódulos. |
| `git_backend.operations.rewrite` | `"inherit"` | Reescrita do histórico, divisão de commits, edições do mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Ficheiros de patch, `git am`, descartes de hunks. |
| `git_backend.operations.file_history` | `"inherit"` | O histórico de um ficheiro. |
| `git_backend.operations.patch_ids` | `"inherit"` | Equivalência por patch-id (`git cherry`). O patch-id da libgit2 não é o que o git compara. |
| `git_backend.operations.remotes` | `"inherit"` | Adicionar, mudar o nome e remover remotos. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Resolução de conflitos. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Checkout parcial (sparse checkout). |
| `git_backend.operations.file_edits` | `"inherit"` | Edições de ignore, atributos e fins de linha, eliminação de ficheiros. |
| `git_backend.operations.recovery` | `"inherit"` | Operações interrompidas, o bloqueio do índice, commits perdidos. |

`gitpoulpi config set` recusa `wsl` fora do Windows; um ficheiro que o nomeia (sincronizado a partir de uma máquina Windows) continua a ser carregado, e aí o git do sistema faz esse trabalho. A opção `--backend` só conhece `git2` e `system`.

Um repositório sobrepõe-se a elas no seu `repo-state.toml` (`[preferences.git_backend]`,
mesma forma). Da mais forte para a mais fraca: a escolha do repositório para a operação, o `main` do
repositório, a escolha global para a operação, o `main` global.

### git no WSL

`wsl` executa o git dentro de uma distribuição Linux do Subsistema Windows para Linux. Precisa de WSL, de uma distribuição e do git 2.34 ou mais recente nela; caso contrário, cada operação enviada para lá falha com uma mensagem a dizer o que falta, e as Definições não oferecem a escolha. O GitPoulpi inicia um único `wsl.exe` por distribuição para todos os seus comandos git (iniciar o `wsl.exe` custa bem mais do que a maior parte dos comandos git), que executa um pequeno auxiliar copiado para `~/.cache/gitpoulpi/` na distribuição na primeira utilização. Funcionam distribuições WSL 1 e WSL 2: o GitPoulpi só fala com o `wsl.exe`. Para um repositório numa unidade do Windows, o WSL 1 costuma ser o mais rápido para o git (lê a unidade diretamente, enquanto o WSL 2 passa por uma camada de partilha de ficheiros); para um repositório no sistema de ficheiros da própria distribuição, é o WSL 2.

| Assunto | O que acontece |
|---|---|
| Caminhos | Os caminhos do Windows passam a caminhos do WSL e vice-versa: `C:\x` é `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (ou `\\wsl$\...`) é `/x` nessa distribuição. Um repositório dentro de outra distribuição, ou numa partilha de rede, não pode ser alcançado. |
| Fins de linha | O Git for Windows costuma definir `core.autocrlf` na sua própria configuração, que o git no WSL não lê. Para uma árvore de trabalho numa unidade do Windows, o GitPoulpi entrega ao git no WSL os `core.autocrlf` e `core.eol` do Windows como a sua configuração de sistema, para que ambos vejam os mesmos ficheiros; o seu `~/.gitconfig` do WSL e a configuração do próprio repositório continuam a prevalecer. |
| Modos de ficheiro | Numa unidade do Windows os ficheiros aparecem como executáveis para o Linux; os repositórios criados pelo Git for Windows têm `core.filemode = false`, que o git no WSL respeita. Um repositório criado pelo git no WSL numa unidade do Windows recebe a mesma resposta do próprio git. |
| Um lado por repositório | O Git for Windows e o git no WSL registam detalhes de ficheiro diferentes no índice, por isso, depois de um o atualizar, o outro volta a ler todos os ficheiros. Mantenha cada repositório de um só lado: as Definições e o log avisam quando as operações de índice de um repositório estão divididas entre os dois. |
| Remotos e configuração | Os valores escritos na configuração do repositório mantêm a grafia, para que as ferramentas do Windows ainda os possam usar: um remoto adicionado como `C:\x\repo.git` continua assim, e o git no WSL chega lá através de uma reescrita de URL que o GitPoulpi lhe entrega em cada comando de rede (a forma `file:///C:/...` do Git LFS também). Os outros valores de configuração com caminhos do Windows (um credential helper ou comando de hook, uma chave de assinatura, um `lfs.url`) não são traduzidos. |
| Atualização do índice | Antes dos comandos que confiam nos detalhes de ficheiro do índice sem os verificar (`reset`, `read-tree`, `sparse-checkout`), o GitPoulpi atualiza o índice para o git no WSL, para que os detalhes registados pelo Git for Windows não o façam recusar um ficheiro como modificado. |
| Worktrees | Um worktree criado pelo git no WSL regista caminhos do Linux no seu ficheiro `.git`, que as ferramentas do Windows não conseguem seguir (e vice-versa). |
| Reftable | Um repositório no formato reftable precisa do git 2.45 ou mais recente na distribuição. |
| Credenciais | O git no WSL usa o credential helper da sua própria configuração. Para partilhar o Git Credential Manager do Git for Windows, defina no WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. O início de sessão próprio de um repositório definido no GitPoulpi continua a aplicar-se, com os caminhos dos programas traduzidos. |
| SSH | O `ssh`, as chaves e o agente da própria distribuição. Um ficheiro de chave numa unidade do Windows costuma ser recusado pelo ssh aí (as permissões parecem demasiado abertas). |
| Hooks, LFS, assinatura | Os hooks correm no Linux (com ferramentas do Linux); o Git LFS precisa do `git-lfs` instalado na distribuição; a assinatura usa o `gpg` ou o ssh da distribuição. |

## `[[integrations]]` (alojamento e gestores de issues)

Escrito pelas Definições > Integrações ou por `gitpoulpi hosting integrations add`.
Cada tipo tem um cliente (apenas tokens pessoais, sem OAuth).

```toml
[[integrations]]
id = "corp"                         # o que --id aceita; o token fica guardado em integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # a raiz da API deriva dele
token_ref = "integration:corp"      # uma referência, nunca o token
name = "Corp GitLab"                # nome a mostrar, opcional
account = "me@example.com"          # opcional, veja abaixo
enabled = true                      # false: ignorado na correspondência de hosts
```

Um servidor autoalojado pode ser http simples: `url = "http://localhost:3000"` é
mantido tal como foi escrito (o esquema e a porta chegam a cada pedido, e um remoto
nesse host corresponde ao perfil). Um token enviado por http simples viaja sem
cifragem, por isso use http apenas numa rede local ou de confiança.

`kind` aceita também `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` e `gerrit`
(o Gitea e o Forgejo partilham um só cliente; um perfil Forgejo assume `https://codeberg.org`). O Jira, o
Trello, o Linear, o YouTrack e o Redmine são apenas gestores de issues; o Gerrit é só de revisão (as suas alterações são os
pull requests, não tem issues). O Bitbucket Cloud não tem gestor de issues.

`account` é a identidade não secreta ao lado do token, vazia e omitida na maioria
dos tipos: o e-mail da conta Atlassian para `jira_cloud` e `bitbucket` (uma conta
Bitbucket vazia significa um token de acesso de workspace ou de repositório,
enviado como Bearer), a chave de API para `trello`, o nome de utilizador para `gerrit` (o token é a sua palavra-passe
HTTP, enviada como HTTP basic). O próprio token continua a ser
o único segredo. Para `azure_devops` o `url` é
`https://dev.azure.com/<organization>`; um URL
`https://<organization>.visualstudio.com` é lido como a mesma organização. Para
`azure_devops_server` é a raiz da coleção, como
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (a conta ligada) e `ssh` (a escolha de chave do perfil) são escritos por
si. O token vem de `GITPOULPI_TOKEN_<ID>` (id em maiúsculas, caracteres não
alfanuméricos como `_`), senão do token guardado, senão do seu credential helper
para esse host quando só um perfil o usa (apenas perfis GitHub e GitLab: os
outros tipos nunca leem o credential helper). Detalhes: [Integrações de
alojamento e de gestores de issues](hosting-integration.md). A antiga tabela
`[[hosting]]` *não é usada*.

Para `local_markdown` (uma pasta de notas Markdown como origem das issues) o `url` é a
pasta, relativa a cada repositório ou absoluta, e não há token. A sua tabela opcional
`[integrations.local]` define `statuses` (a ordem das colunas do quadro, por omissão
`todo`, `doing`, `done`), `done_status` (por omissão `done`), `reference_prefix`
(`LOC` mostra `LOC-12`) e `me` (o que significa «atribuídas a mim»).
Ver [Issues locais e Obsidian](local-issues.md).

### `git_https` (usar esta conta para o git sobre HTTPS)

Chave opcional de um perfil de host de código, `false` (e omitida) por predefinição:

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull e push de remotos https:// em gitlab.example.com autenticam-se com este token
```

Ativa, cada repositório com um remoto `https://` no host do perfil usa o
token do perfil para o git em vez do assistente de credenciais do sistema
(sem janela do Git Credential Manager). Precedência, da mais alta para a mais
baixa: a definição HTTPS `repo-auth` do próprio repositório, depois esta
predefinição, depois os assistentes do sistema. `gitpoulpi repo-auth show` indica
a origem efetiva (`https_source`: `repository`, `integration_default` ou
`system`, e `https_source_text`, por exemplo `integration default: gitlab`).
Aplicam-se as mesmas recusas de um `repo-auth set --https integration:<id>`
explícito: o token só é enviado ao host do próprio perfil, só por `https`,
e um perfil desativado, não confiável ou sem token recusa a transferência em vez
de recorrer às credenciais da máquina. Um repositório cujos remotos são ssh, de
outro host ou em `http` simples não é afetado. Só um perfil por host
pode tê-la ativa: ativá-la num segundo é recusado (um ficheiro editado à mão com
dois é lido como o primeiro por ordem do ficheiro, e `repo-auth show` avisa).
Defina-a com `gitpoulpi hosting integrations git-https <id> --enabled on|off` ou
em Definições > Integrações (a caixa de um perfil ligado). Um repositório que
tenha também remotos noutro host deve manter uma definição `repo-auth`
explícita: com a predefinição, esse outro host não recebe nenhuma
credencial deste perfil nem pedido de credenciais.

### `[integrations.radar]` (listas de toda a conta)

Tabela opcional de um perfil de code host (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; não o Bitbucket Cloud). Ausente
significa todas as chaves desligadas. Escrita por `gitpoulpi hosting integrations radar`; lida por
`gitpoulpi hosting radar` e pelo Radar, e editada em Definições > Integrações (o bloco Radar de um perfil ligado).

```toml
[integrations.radar]
review_requests = true    # pedidos à espera da minha revisão, todos os repositórios
open_requests = false     # todos os pedidos abertos dos meus namespaces
include_drafts = false    # manter os pedidos em rascunho nestas listas
assigned_issues = true    # issues abertas atribuídas a mim, todos os repositórios
namespaces = ["acme", "orbit/products"]  # uma entrada por linha nas Definições; vazio = sem limite
namespaces_regex = false  # true: cada entrada é uma expressão regular sobre o caminho completo do repositório
review_mode = "ask"       # ask | clone | api
```

| Chave | Predefinição | Significado |
|---|---|---|
| `review_requests` | `false` | Pedidos abertos que pedem a sua revisão, com o repositório clonado ou não |
| `open_requests` | `false` | Todos os pedidos abertos do seu próprio namespace e de cada organização ou grupo a que pertence (ou de `namespaces`), nunca «tudo o que o token vê» |
| `include_drafts` | `false` | Os pedidos em rascunho ficam de fora destas listas, salvo se isto estiver ligado |
| `assigned_issues` | `false` | Issues abertas atribuídas a si, em todos os repositórios |
| `namespaces` | `[]` | Que repositórios cada lista mantém (pedidos de revisão, issues atribuídas, pedidos abertos); vazio significa sem limite, e `open_requests` pesquisa então o seu próprio namespace mais todas as associações (GitHub: pesquisam-se no máximo 12, GitLab: 10 grupos e 10 projetos próprios, Gitea, Forgejo e Gerrit: 10). Uma entrada corresponde ao caminho completo de um repositório (`group/sub/project`, no Azure DevOps `Project/repo`, no Bitbucket Data Center `KEY/repo`) quando é igual a ele ou é um prefixo de caminho que termina numa `/`: `orbit` mantém `orbit/products/x`, não `orbitx/y`; as maiúsculas são ignoradas. As Definições mostram uma entrada por linha; um ficheiro mais antigo pode ter uma única cadeia separada por vírgulas (`"orbit, formation"`), que continua a carregar e é guardada de volta como lista |
| `namespaces_regex` | `false` | Lê cada entrada de `namespaces` como uma expressão regular comparada com o caminho completo do repositório, tal como a escreve (assim `^orbit/(products\|infra)/` ancora no início; sem `^` nem `$` corresponde em qualquer ponto do caminho; acrescente `(?i)` para ignorar maiúsculas). `open_requests` pesquisa então as suas associações e as expressões filtram as linhas. Uma expressão inválida aparece sob o campo nas Definições e não é guardada; num ficheiro editado à mão deixa as listas vazias com uma nota |
| `review_mode` | `"ask"` | O que faz a revisão de um pedido cujo repositório não está clonado: `ask`, `clone` (cloná-lo e depois rever) ou `api` (rever através da API do host) |

As respostas ficam em cache por perfil em `radar-account.json`, junto de
`config.toml`, durante cinco minutos; o ficheiro é uma cache, pode apagar-se sem receio.

### O armazém de confiança (não está em `config.toml`)

Aquilo para que cada integração e cada perfil de IA com chave de API foi considerado de confiança (o seu
endereço, o id da conta, uma chave de certificado fixada, se o http simples foi permitido) fica em
`trust.toml` na pasta de dados privada, só do utilizador (`<dados>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` no Windows, `~/.local/share/gitpoulpi/private/`
no Linux). Não faz parte de `config.toml` de propósito: quem pode editar a
configuração não deve poder alargar a confiança editando-a. Altere-o com
`gitpoulpi hosting integrations trust` e `gitpoulpi ai trust` (veja
[a verificação de segurança](hosting-integration.md#a-verificação-de-segurança)); o ficheiro é
reescrito pelo GitPoulpi, não à mão.

## `[mcp]` (o que os agentes de IA podem fazer)

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `mcp.allow_mutations` | `false` | Desativado: as ferramentas MCP que alteram seja o que for são recusadas; leituras, `ui_*` e propostas continuam a funcionar. `true` deixa os agentes alterar o repositório. |
| `mcp.mutation_allowlist` | `[]` | Não vazio: só estes nomes de ferramenta podem alterar coisas (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: recusa as ferramentas `ui_*` que mexem na sua janela (não `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (a janela mostra um chip que o utilizador confirma), `auto` (aplicado a menos que esteja ocupado), `off`. `--ui-control` no comando do servidor sobrepõe-se por agente. Aplica-se também a `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Permitir `ui_propose_*` / `gitpoulpi ui propose`: caixas de diálogo pré-preenchidas que o próprio utilizador confirma. |
| `mcp.allow_history_purge` | `false` | Só no `config.toml` (sem linha nas Definições). `true` lista a ferramenta `rewrite_purge` para os agentes (continua a precisar de `allow_mutations`). Desativado, um agente nem vê a ferramenta: uma purga elimina de vez o histórico antigo de uma reescrita do histórico, o respetivo desfazer e os reflogs. A CLI e o TUI não são limitados por ela. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (e o seu alias `gitpoulpi-mcp`) recusam-se a arrancar, com uma mensagem que nomeia esta chave. Definições > Agentes e MCP > *Servidor MCP*. Lida quando um agente inicia o servidor. |
| `mcp.bind` | `"127.0.0.1:8808"` | O endereço em que `--http` escuta quando não indica nenhum (`--http ADDR` / `--bind` prevalecem). Apenas loopback, a menos que `--allow-remote`. Vazio ou o antigo `"stdio"` significam a predefinição. Definições > Agentes e MCP > *Porta do servidor MCP* edita a porta e mantém o host. |
| `mcp.http_auth` | `true` | `--http` só responde a um pedido com `Authorization: Bearer <token>` (o token de `gitpoulpi mcp token`). `false` remove a verificação; o servidor avisa então no stderr, e `--allow-remote` é recusado. Definições > Agentes e MCP > *Autenticação HTTP*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (um certificado gerado uma só vez na pasta de dados privada, com a sua impressão digital SHA-256 mostrada no arranque) ou `files` (`tls_cert` e `tls_key`). Com o TLS ativo, o servidor termina o TLS ele próprio e não existe nenhum recetor simples. Definições > Agentes e MCP > *TLS*. |
| `mcp.tls_cert` | `""` | Cadeia de certificados PEM usada com `tls = "files"`. |
| `mcp.tls_key` | `""` | Chave privada PEM usada com `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Declara que um túnel ou proxy inverso à frente do endpoint assegura a cifra. Não se consegue verificar a partir de dentro do servidor, por isso `--allow-remote` sem TLS exige que isto esteja definido. O troço entre o proxy e o servidor circula em texto simples nessa rede. Definições > Agentes e MCP > *Atrás de um túnel ou proxy inverso*. |
| `mcp.allow_sensitive_staging` | `false` | Só em `config.toml`. Desativado, as ferramentas de stage do MCP não oferecem `allow_sensitive`, e um stage que acrescentaria um ficheiro assinalado (veja `[privacy]`) é recusado com uma mensagem a dizer ao agente que lhe pergunte. Ativado, um agente pode passar `allow_sensitive`. A CLI e a TUI não são controladas por isto: perguntam-lhe. |

`allow_mutations`, `mutation_allowlist` e `allow_ui` controlam apenas o servidor
MCP; a CLI é a sua própria shell e não é controlada por elas. Veja [MCP e
agentes](mcp-and-agents.md#permissões).

## `[ai]` (IA integrada, desativada por predefinição)

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `ai.enabled` | `false` | O interruptor. Desativado, nada de IA aparece em lado nenhum e nada é enviado. |
| `ai.default_profile` | `"default"` | Id do perfil que as ações usam quando não indicam nenhum. |
| `ai.global_instructions` | `""` | Texto acrescentado ao prompt de cada ação. Pode usar `${repo}`, `${uilang}`, ... (veja [IA > Variáveis do prompt](ai.md#variáveis-do-prompt)); o mesmo para as instruções por ação e do repositório. |
| `ai.actions.<action>.profile` | `""` | Perfil para uma ação; vazio = o predefinido. Ações: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Uma área de trabalho (`workspaces.toml`, `[workspace.ai_instructions]` e `[workspace.ai_overrides.<action>]`) e um repositório podem acrescentar ou substituir estas instruções: ver [IA](ai.md#instruções). |
| `ai.actions.<action>.instructions` | `""` | Texto acrescentado só para essa ação. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` ou `no`: se o agente local de um rascunho de revisão de código trabalha dentro do repositório nessa execução, sobrepondo-se ao `workdir` do perfil de IA. Um repositório pode definir o seu (`gitpoulpi ai review-context --repo`). Ver [IA > Contexto da revisão](ai.md#contexto-da-revisão). |
| `ai.review.include_claude_md` | `true` | Dar a um rascunho de revisão de código o `CLAUDE.md` do repositório (na raiz, lido na branch a que o pedido se destina; cortado aos 200 KB). |
| `ai.review.include_agents_md` | `true` | O mesmo para o `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Mais um ficheiro para um rascunho de revisão de código: um caminho relativo à raiz do repositório, um caminho absoluto ou uma ligação para um ficheiro de um code host (lido através do perfil de integração correspondente, senão de forma anónima). Todos os ficheiros juntos são cortados aos 200 KB. |
| `ai.privacy.redact_secrets` | `true` | Substitui por `[REDACTED:<regra>]` todos os segredos que o analisador reconhece num pedido (um token, um bloco de chave privada, uma palavra-passe num URL, um valor `password = ...` que pareça aleatório) antes de ele sair. As Definições > IA mostram um aviso vermelho enquanto estiver desativado. |
| `ai.privacy.exclude_sensitive_files` | `true` | Deixa de fora do que é enviado o diff de todos os ficheiros que correspondam a `privacy.sensitive_patterns`. Um agente local que trabalhe na pasta do repositório ainda pode ler ficheiros ele próprio: veja [IA > Privacidade](ai.md#privacidade). |
| `ai.limits.conflict_bytes` | `40000` | Máximo de bytes que um conflito de merge (os seus blocos base, atual e recebido em conjunto) pode ter quando «Sugerir uma resolução» o envia. Acima disso, o GitPoulpi não falha: avisa e oferece *Enviar mesmo assim* (só este pedido), *Abrir definição* e *Cancelar*; um conflito nunca é cortado. O limite é uma proteção do próprio GitPoulpi, não do modelo: aumente-o quando o seu modelo tiver margem. Mantido entre 1000 e 50000000; definível em Definições > IA > Limites. Os outros limites abaixo funcionam da mesma forma e estão todos nesse grupo. |
| `ai.limits.diff_bytes` | `200000` | Máximo de bytes do diff que uma mensagem de commit, uma explicação, um nome de stash, uma descrição de pull request, um plano de commits ou uma divisão de commit pode levar, e do diff completo de uma revisão de código. Acima disso nada é cortado em silêncio: na TUI, *Acima do limite da IA* oferece *Enviar tudo* (só este pedido, nada cortado), *Enviar truncado* (o fim fica de fora, como antes), *Abrir definição* e *Cancelar*; a CLI e o MCP truncam e indicam-no em `truncated` (`--send-all` envia tudo). Mantido entre 1000 e 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Máximo de bytes do diff de um ficheiro numa revisão de código. Acima disso, a mesma pergunta e as mesmas duas respostas; *Enviar truncado* encurta esse ficheiro com uma nota visível. Mesmo intervalo. |
| `ai.limits.review_text_bytes` | `200000` | Máximo de bytes da descrição do pull request revisto. Acima disso, *Enviar truncado* corta a descrição com uma nota `[text cut]`. Mesmo intervalo. |
| `ai.limits.review_threads_bytes` | `200000` | Máximo de bytes da lista de comentários de revisão que já existem (dada para que o modelo não os repita). Acima disso, *Enviar truncado* corta a lista. Mesmo intervalo. |
| `ai.limits.review_context_file_bytes` | `200000` | Máximo de bytes de um ficheiro de contexto do projeto (`CLAUDE.md`, `AGENTS.md`, o ficheiro adicional) dado a uma revisão de código. Acima disso, *Enviar truncado* encurta o ficheiro com uma nota. Mesmo intervalo. |
| `ai.limits.review_context_bytes` | `200000` | Máximo de bytes de todos os ficheiros de contexto em conjunto. Acima disso, *Enviar truncado* encurta o ficheiro que o ultrapassa e deixa de fora os seguintes. Mesmo intervalo. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Máximo de bytes de tudo o que uma resposta redigida (ou descrição de issue) recebe além do seu próprio texto: o item e a sua conversa. Acima disso, os comentários mais antigos ficam de fora primeiro e o corte é registado em `truncated`. Mesmo intervalo dos outros limites de bytes. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Máximo de bytes de um ficheiro do repositório dado a uma resposta redigida. Usado quando a IA lê o repositório. Mesmo intervalo. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Máximo de bytes do mapa do repositório dado a uma resposta redigida. Usado quando a IA lê o repositório. Mesmo intervalo. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Máximo de resultados de pesquisa mantidos por termo de pesquisa de uma resposta redigida. Usado quando a IA lê o repositório. Mantido entre 1 e 200. |
| `ai.limits.hosting_reply_terms` | `8` | Máximo de termos de pesquisa que uma resposta redigida consulta. Usado quando a IA lê o repositório. Mantido entre 1 e 50. |
| `ai.limits.<limit>_enabled` | `true` | Se o limite com o mesmo nome se aplica, uma chave por cada limite acima (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): a caixa imediatamente antes do número em Definições > IA > Limites. `false` significa sem limite para essa entrada: é enviada completa, sem perguntas, e nada é indicado como cortado (CLI e MCP incluídos). O número fica no ficheiro, pelo que `true` repõe o mesmo limite. Se faltar, vale `true`. |
| `ai.hosting_reply.base_prompt` | `""` | O prompt base das duas ações de escrita (`hosting_reply`, `issue_body`). Vazio usa o incorporado; o texto aqui substitui-o, e os níveis de instruções continuam a seguir-se-lhe. Editado em Definições > IA > Respostas num host. |
| `ai.hosting_reply.read_repository` | `false` | Se "Deixar a IA ler o repositório" começa marcado. Desligado por predefinição: o repositório só é lido quando o marca para esse uso. Um agente local ou um perfil de API lê-o então como descrito no [capítulo da IA](ai.md#acesso-ao-repositório). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Mantém a sessão de um agente local entre duas respostas quando o seu harness o suporta. Só tem efeito quando a IA pode ler o repositório. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Durante quanto tempo um contexto de repositório construído para uma resposta é reutilizado. Mantido entre 1 e 1440. Só tem efeito quando a IA pode ler o repositório. |
| `ai.sent_preview.<ação>` | `true` | Uma chave por ação (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): mostra "O que é enviado" antes de o pedido sair. O "Não mostrar de novo para ..." do diálogo escreve `false`; Definições > IA > *Mostrar o que é enviado antes de...* volta a ativá-las. `rewrite_script` e `rewrite_rules` são aceites mas não têm efeito: os diálogos de reescrita do histórico mostram sempre o seu próprio painel. `worktree_name` também é aceite sem efeito: envia apenas o que escreveu no diálogo Criar worktree e os nomes das branches locais. |

A tabela `[preferences.ai_review]` própria de um repositório (no seu `repo-state.toml`, ou a entrada de um repositório
não clonado em `remote-reviews.toml`) aceita as mesmas chaves, todas opcionais, mais `no_extra_file = true`: nenhum
ficheiro extra para esse repositório, diga o que disser `ai.review.extra_file`. Uma chave por definir, um `extra_file`
por definir e um `no_extra_file` em falta herdam o valor global; definir `extra_file` com um ficheiro limpa o
interruptor e vice-versa.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # vazio = a predefinição do tipo
base_url = ""           # vazio = a predefinição do tipo (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # onde a chave de API está guardada; nunca a chave
command = ""            # só local_agent: o programa exato ("claude", um alias, um wrapper, um caminho)
harness = ""            # só local_agent: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; vazio = inferido de `command`
args = []               # só local_agent, p. ex. ["-p", "--model", "haiku"]
run_mode = "headless"   # só local_agent: headless (predefinição) | terminal (o ecrã interativo do agente num terminal virtual)
terminal_args = []      # só local_agent: os argumentos do modo terminal (args mantém o conjunto headless)
workdir = "default"     # só local_agent: default | dedicated | repository (default = pasta dedicada no modo terminal, a pasta do GitPoulpi em headless)
timeout_secs = 0        # só local_agent: segundos antes de o agente ser parado; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # só local_agent, opcional: variáveis definidas apenas para esse processo
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = uma das variáveis do próprio GitPoulpi
```

`harness` escolhe as sugestões que as Definições > IA oferecem (argumentos sem
interface, opções, opção e lista de modelos, variáveis de ambiente)
independentemente de `command`; ambas as chaves são omitidas do ficheiro quando
vazias. Os valores de ambiente nunca são registados em log e ficam ocultos nas
Definições quando parecem segredos.

As Definições > IA oferecem predefinições para `harness`/`command`/`args`/`env` (as CLIs
de agentes comuns, com as suas opções sem interface, opção de modelo e variáveis
de ambiente úteis) e para `kind`/`base_url`/`model` (os fornecedores HTTP
alojados e locais); veja [IA > Configurar a IA](ai.md#configurar-a-ia).

Um perfil chamado *Default* é criado quando não há nenhum. Os ficheiros antigos
com `[[ai.presets]]` / `[ai.defaults]` são migrados ao carregar e mantidos em
`[[ai.legacy_presets]]`. Tudo o resto: [Assistência de IA](ai.md).

## `[repos]`, `[session]`

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `repos.clone_root` | `""` | Onde a caixa de diálogo Clonar começa; vazio = `%USERPROFILE%\source\repos` ou `~/src`. |
| `repos.clone_start_source` | `"last"` | A fonte em que a caixa de diálogo Clonar abre: `last` (predefinição, ou vazio) = a que mostrava quando foi fechada da última vez, `url` = sempre Clonar por URL, ou o id de um perfil de integração (`id` na sua entrada `[[integrations]]`). Um perfil que já não exista, esteja desativado ou não esteja ligado recorre a Clonar por URL. A última fonte em si é estado, guardado em `clone-source.toml` na pasta de configuração, não aqui. |
| `repos.browse_root` | `""` | Onde Procurar abre; vazio = a última pasta escolhida, depois a pasta pessoal. |
| `repos.show_hidden` | `false` | O seletor de pastas mostra pastas ocultas (`Alt+H` alterna e guarda). |
| `repos.show_siblings` | `false` | A árvore da esquerda do seletor de pastas lista também as outras pastas de cada nível aberto, como uma hierarquia real (`Alt+S` alterna e guarda). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Onde o GitPoulpi guarda o que memoriza sobre um repositório (filtros de refs, estado de recolha, a substituição pessoal do fluxo de trabalho, a cache de alojamento): `in_git_dir` = `<pasta git>/gitpoulpi` (partilhada por todos os worktrees, nunca aparece em `git status`), `in_worktree` = `<repo>/.gitpoulpi` (o único sítio onde uma equipa pode fazer commit de `workflow.toml`), `user_data` = `<pasta de dados do SO>/repos/<nome>-<id>` (`%APPDATA%\GitPoulpi\data` no Windows, `$XDG_DATA_HOME/gitpoulpi` no Linux, `~/Library/Application Support/GitPoulpi` no macOS). O valor antigo `".gitpoulpi"` continua a significar `in_worktree`. Alterá-lo não move nada de volta: os dados encontrados numa `<repo>/.gitpoulpi` antiga são movidos para o local escolhido na primeira vez que forem precisos. |

## `[log]` (o registo da aplicação)

O que o separador «Aplicação» do Registo de atividade mostra e o que «Copiar diagnóstico» cita. Detalhes: [Quando algo falha](troubleshooting.md#quando-algo-falha).

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `log.level` | `"info"` | A linha mais detalhada que é registada: `error`, `warn`, `info`, `debug` ou `trace`. A caixa de nível do Registo de atividade altera-a (e guarda-a aqui). |
| `log.retention_days` | `7` | Dias de ficheiros de registo mantidos, incluindo hoje: de 1 a 3650, dez anos (um valor maior ou menor é limitado). É sempre um número de dias, seja qual for a unidade em que as Definições o mostram. Os ficheiros mais antigos são eliminados quando o GitPoulpi arranca. O ficheiro de um dia também tem o limite de `log.max_file_mb`, por isso o pior caso é cerca de `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | A unidade em que as Definições mostram `log.retention_days`: `days`, `weeks`, `months`, `years` ou `auto`. Só de apresentação, nunca muda durante quanto tempo os ficheiros são mantidos. Uma semana são 7 dias, um mês são 30 dias (não um mês do calendário, para serem os mesmos dias seja quando for aplicado) e um ano são 365 dias. `auto`, e uma configuração escrita antes de esta chave existir, escolhe a maior unidade que divide os dias exatamente (14 dias lêem-se "2 semanas", 45 dias "45 dias"). Uma unidade que não divide os dias (`retention_days = 10` com `weeks`) é ignorada e os dias são mostrados. As Definições escrevem as duas chaves; um GitPoulpi mais antigo ignora a unidade e continua a ler os dias. |
| `log.max_file_mb` | `5` | O ficheiro de um dia é rodado para uma única cópia `.old` neste tamanho, por isso um dia nunca ocupa mais do dobro. |
| `log.max_file_unit` | `"auto"` | A unidade em que as Definições mostram o tamanho: `mib`, `gib` (1024 MiB) ou `auto`. Só de apresentação: o tamanho é sempre `max_file_mb` MiB, de 1 a 1024. |
| `log.timings` | `true` | O separador Operações Git do Registo de atividade mostra quanto tempo cada operação demorou (`Push - 123 ms`: abrir um repositório, atualizar, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). As durações são medidas pela janela, do pedido à resposta do daemon, por isso incluem a ida e volta por IPC. Desligado, oculta as durações e as entradas das operações bem-sucedidas. As falhas são sempre listadas. |
| `log.extended` | `false` | «Registo alargado»: o separador Operações Git lista também as operações em segundo plano (a atualização periódica que consulta o estado, o auto-fetch) com as durações. São sempre escritas no registo da aplicação ao nível `debug`. |
| `log.git_timings` | `false` | «Mostrar os tempos do git no registo de atividade»: cada chamada git da janela é listada com o backend que a executou (`git2`: libgit2, com o git do sistema por trás para o que a libgit2 não faz; `system`: git do sistema; `wsl`: git no WSL), cada processo git com o git que o executou (`system git` ou `wsl`), os seus argumentos e a sua duração, o tempo no próprio processo, a operação a que pertence e a ida e volta. Cada chamada é uma linha do registo da aplicação (o separador Aplicação do registo de atividade); o separador Operações Git recebe uma entrada por ação (as suas chamadas) e uma por atualização após uma ação (o tempo entre a resposta da ação e o redesenho, repartido entre a espera, as leituras e o desenho, depois cada leitura). A duração de um processo vai até ao início do seguinte, por isso inclui a leitura da sua saída. Aplica-se em direto. |
| `log.commit_count` | `"system-git"` | Como o `carregados / total` da barra de estado obtém o total. `"system-git"` executa `git rev-list --count` (um processo, o mais rápido numa máquina normal: o git lê o ficheiro commit-graph). `"libgit2"` conta no próprio processo com um revwalk da libgit2 e não inicia nada: escolha-o onde arrancar um processo é lento; com 50 000 commits demora cerca de 200 ms em segundo plano em vez de 12 ms, mas nenhum processo é iniciado. `"off"` nunca conta: a barra mostra só os commits carregados. Aplica-se em direto. Uma contagem filtrada por caminho usa sempre o git do sistema. |
| `log.use_mailmap` | `true` | Mostrar cada autor como o `.mailmap` do repositório (e `mailmap.file`) o nomeia no Log, no blame e no histórico de um ficheiro: o daemon pede ao git `%aN`/`%aE` (o backend do sistema) ou aplica ele próprio os mesmos ficheiros (o backend libgit2), por isso a resposta é idêntica. Os commits guardados não são alterados e nada é reescrito. Pesquisar o Log por autor corresponde aos nomes tal como são mostrados. Aplica-se de imediato; o Log volta a ler dentro do seu intervalo de 2 s. |

Os ficheiros são `gitpoulpi-YYYY-MM-DD.log` na pasta de estado do sistema (`~/.local/state/gitpoulpi/logs` no Linux; `<cache>\logs` no Windows e no macOS; `<config>/cache/logs` com `GITPOULPI_CONFIG_DIR`). Os tokens, as palavras-passe e os cabeçalhos `Authorization` são mascarados antes de se escrever o que quer que seja.

## `[search]` (a pesquisa na área de trabalho)

O que `gitpoulpi search` (e a sua ferramenta MCP) percorre. Detalhes: [Áreas de trabalho e pesquisa na CLI](cli-reference.md#áreas-de-trabalho-e-pesquisa).

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `search.commit_limit` | `200000` | Commits (os mais recentes primeiro, sobre todas as branches, branches remotas e tags) cujas mensagens o índice de pesquisa mantém em memória por repositório, cerca de 100 bytes mais a mensagem cada. Um histórico maior é cortado aí e a resposta diz que é `partial`. `0` desliga a pesquisa de commits (branches, tags, stashes e worktrees continuam a ser pesquisados). Lida em direto: a pesquisa seguinte obedece a uma alteração. |

## `[rewrite]` (reescrita do histórico)

O que `gitpoulpi rewrite` e o painel de reescrita do histórico protegem. Pormenores: [Reescrita do histórico](history-rewrite.md).

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Branches (nomes, ou padrões em que `*` corresponde a qualquer texto) que uma reescrita deixa em paz quando já foram enviadas, a menos que a execução as liste (`--include-protected BRANCH`; `--include-all-protected` para o push; a caixa por branch no painel). Somam-se às bases que o `workflow.toml` de um repositório marca como `protected`. O push de uma reescrita ignora-as da mesma forma. É a proteção do próprio GitPoulpi: a proteção de branches do alojamento continua a decidir se o push forçado é aceite. Lida em direto: a pré-visualização seguinte respeita uma alteração. |
| `rewrite.external_scripts` | `["shell"]` | Que linguagens de scripts externos a regra Script pode usar: qualquer uma de `"shell"` (bash ou sh; pwsh ou powershell para scripts PowerShell), `"python"`, `"lua"` (um Lua instalado; o Lua integrado está sempre ativo e não precisa de entrada). **Um script externo não corre em sandbox: executa-se com as suas permissões.** Uma linguagem que não está listada fica esbatida no painel e é recusada (`scripts_disabled`) pela CLI, pelo MCP e pelo daemon. Mesmo listada, um script externo que vem do repositório ou de uma receita partilhada só corre depois de você confiar nele (`gitpoulpi rewrite script trust FICHEIRO`, ou a pergunta no painel); a confiança tem por chave o hash do conteúdo do script, por isso um script alterado volta a perguntar. Ative o Python editando o `config.toml` (uma lista não se pode definir com `config set`): `[rewrite]` e depois `external_scripts = ["shell", "python"]`. Lida em direto. |
| `rewrite.script_timeout_ms` | `5000` | Quanto tempo um script externo tem para responder a um commit. Num timeout, toda a árvore de processos é morta e a reescrita falha (`script_failed`, a indicar o commit); nada se moveu. `0` lê-se como a predefinição. Lida em direto. |
| `rewrite.script_timeout_unit` | `"auto"` | A unidade em que as Definições mostram o limite de tempo: `milliseconds`, `seconds` ou `auto`. Só de apresentação: o limite é sempre `script_timeout_ms` milissegundos. As Definições aceitam de 1 a 600000 (dez minutos); `0` continua a ler-se como a predefinição. Lida em direto. |
| `rewrite.script_total_timeout_s` | `3600` | Quanto tempo pode demorar no total uma passagem de um script externo. `0` lê-se como a predefinição. Lida em direto. |
| `rewrite.script_total_timeout_unit` | `"auto"` | A unidade em que as Definições mostram o limite de tempo: `seconds`, `minutes`, `hours` ou `auto`. Só de apresentação: o limite é sempre `script_total_timeout_s` segundos. As Definições aceitam de 1 a 86400 (um dia); `0` continua a ler-se como a predefinição. Lida em direto. |

## `[updates]` (procurar uma versão mais recente)

O que o chip de versão da barra de título faz quanto a versões mais recentes. Detalhes: [Atualizações](updates.md).

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` pergunta ao GitHub uma vez por dia, em segundo plano, se existe uma versão mais recente, e transforma o chip de versão em `vX.Y.Z disponível`. `"auto"` também transfere e prepara a atualização sozinho quando esta compilação veio de um arquivo de versão (continua a perguntar antes de reiniciar); para qualquer outra compilação comporta-se como `"notify"`. `"off"` nunca faz um pedido. Aplica-se em direto. |
| `updates.channel` | `"stable"` | `"stable"` considera apenas versões completas; `"prerelease"` oferece também versões candidatas (`-rc.1`). Aplica-se em direto. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | O `dono/nome` no github.com cujas versões são verificadas. Enquanto esse repositório for privado, o GitHub responde 404, a menos que haja um token guardado para o github.com (Definições > Integrações); sem ele, a verificação falha em silêncio e escreve uma linha no registo da aplicação. |

Um administrador pode definir `mode`, `channel` (como `release_channel`) e `repo`, além de algumas outras opções de atualização, num ficheiro de política para toda a máquina ou no registo do Windows. Uma chave que a política define prevalece sobre `config.toml` e aparece nas Definições como **Definido pelo seu administrador**. O `mode` na política é um teto: pode escolher um valor inferior, nunca superior. Veja [Distribuição empresarial](enterprise-distribution.md#o-ficheiro-de-política-e-o-registo).

## `[privacy]` (ficheiros sensíveis)

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Padrões de caminho ao estilo do gitignore. Um padrão sem `/` corresponde ao nome do ficheiro a qualquer profundidade, um com `/` ao caminho inteiro (um `/` inicial ancora-o na raiz); `*` e `?` ficam dentro de uma pasta, `**` atravessa pastas; um `!` volta a permitir o que um padrão anterior apanhou e a última correspondência vence; as maiúsculas são ignoradas. Usado pela proteção de stage e por `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Colocar em stage um ficheiro que corresponda a um padrão, ou cujo conteúdo contenha um segredo reconhecido, pergunta primeiro (TUI), é recusado a menos que se indique `--allow-sensitive` (CLI) ou que `mcp.allow_sensitive_staging` deixe o agente passar `allow_sensitive` (MCP). Os ficheiros de texto são lidos até 1 MiB cada e 32 MiB no total; os ficheiros binários só são comparados pelo nome. Veja [Stage e commit](staging-and-committing.md#ficheiros-sensíveis). |

## `[conflict_prevention]` (listas de branches base)

Que branches a deteção proativa de conflitos pode tomar como base da branch atual é uma lista de padrões (veja [Resolver conflitos de merge](merge-conflicts.md#prevenção-de-conflitos)). As listas podem ter nome e ser partilhadas; as Definições > Prevenção de conflitos editam-nas.

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `conflict_prevention.default_list` | `""` | O nome da lista que um repositório usa quando não tem uma própria. Vazio, ou um nome que nenhuma lista tem, significa o `**` incorporado (todas as branches). Relido a cada verificação, por isso uma alteração aplica-se aos repositórios abertos sem reiniciar. |
| `conflict_prevention.lists` | nenhuma | As listas com nome, uma tabela cada: `[conflict_prevention.lists.release]` com `patterns = ["origin/release/**", "!origin/release/old"]`. Um `patterns` vazio permite todas as branches. Editar uma lista aplica-se a todos os repositórios que a seguem. |

A lista que um repositório segue está no seu `repo-state.toml` (abaixo). Precedência: os padrões próprios do repositório, depois a lista com nome que segue, depois `default_list`, depois `**`.

## `[installation]` (uma entrada por GitPoulpi neste computador)

Várias instalações podem partilhar o mesmo `config.toml` (um pacote, um checkout de desenvolvimento, uma compilação com cargo, um arquivo descompactado). Cada uma é identificada pela sua pasta (um id hexadecimal de 16 dígitos) e guarda o seu aspeto e os seus nomes em `[installation.settings.<id>]`, por isso a cor ou os aliases de uma instalação nunca alteram os de outra. Ninguém é a instalação principal até a escolher; a principal fica com os nomes de lançador simples `GitPoulpi` e com as chaves partilhadas `ui.logo_color`, `ui.command_alias` e `ui.command_alias_add`, que as versões mais antigas leem. Escrito pelo próprio GitPoulpi (e por `set_installation_in_file`), não por `config set`.

| Chave | Predefinição | Valores e efeito |
|---|---|---|
| `installation.primary` | ausente | O id da instalação principal. Ausente: nenhuma. |
| `installation.settings.<id>` | nenhuma | Uma tabela por instalação: `path` (a sua pasta, atualizada quando se muda), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informativo), `name` (o nome do lançador, `GitPoulpi (<label>)`, fixado no primeiro arranque), `desktop_name` (o nome do lançador do programa de ambiente de trabalho; vazio: `GitPoulpi Desktop`, numerado `GitPoulpi Desktop 2` quando outra instalação já o tem, calculado e nunca guardado), `name_with_version` (desativado por predefinição; ativado, acrescenta `<major>.<minor>` ao nome, `GitPoulpi Desktop 1.5` para o ambiente de trabalho), `logo_color` (a cor do polvo da interface de terminal), `desktop_logo_color` (a cor do polvo do programa de ambiente de trabalho, escolhida na janela Acerca ou nas Definições dele; vazio: usa `logo_color` até a cor do terminal mudar pela primeira vez e depois mantém a sua: a escolha de um programa nunca repinta o outro), `command_alias`, `command_alias_add`, `folder_menu_submenu` (vazio: a entrada do menu de pastas fica na raiz), `env` (vazio: o seu próprio id; as instalações que partilham um nome partilham daemons, sessões e histórico de anulações), `mcp_bind` (vazio: `mcp.bind`). Um valor vazio recorre a `ui.*` para a principal e, senão, à predefinição do tipo (um checkout de desenvolvimento usa `sun`). |

## `[[sequences]]`

Sequências de ações nomeadas: uma lista de comandos da paleta executados um a seguir ao
outro (por exemplo Cópia de segurança: stage de tudo, escrever a mensagem com a IA, commit,
push). Uma tabela por sequência, com os seus passos como `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # o slug: a sua chave em [keybindings.sequence] e o seu nome na CLI
name = "Cópia de segurança"      # texto seu, nunca traduzido
description = "Stage, commit com mensagem da IA, push"   # opcional
scope = "installation"           # installation (predefinição) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # o id da instalação; definido com scope = "installation"

[[sequences.steps]]
run = "stage_all"                # o id de um comando da paleta

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # um modelo: ${branch} ${date} (aaaa-mm-dd) ${time} (hh-mm) ${n} (primeiro número livre)
open_tab = true
```

| Chave | Significado |
|---|---|
| `scope` | `installation`: só a instalação cujo id é `owner` a vê. `machine`: todas as instalações que partilham este `config.toml`. `repo`: guardada no repositório em `.gitpoulpi/sequences.toml` (mesma forma de `[[sequences]]`), visível só aí, e só depois de confiar nesse ficheiro, porque um ficheiro com commit são comandos de outra pessoa. |
| `steps[].run` | O id de um comando da paleta, o nome em snake_case mostrado em `[keybindings.palette]`. Só é aceite uma lista fixa: stage, commit, stash push, nova branch / tag, fetch, pull, push (e as variantes push para todos, pull de todas, push de tags), os comandos de mensagem e de compositor de commits da IA, criação de worktree, abrir um separador ou um terminal, e force push com lease. Comandos destrutivos (descartar, reset, eliminações, remoção de worktree, stash drop, reescrita do histórico, sair, Definições) e outras sequências não podem ser passos. Um passo que esta versão não conhece é mantido no ficheiro e assinalado. |
| `steps[].pause` | `default`: o passo pára no seu diálogo habitual quando precisa de dados. `always`: pára antes dele e pede para continuar. `never`: nunca pára; o passo precisa então das opções que o seu diálogo teria pedido (um `name` para uma nova branch ou worktree). O force push com lease não pode ser `never`. |
| `steps[].options` | Respostas por passo: `name` (nova branch, tag, worktree), `branch` (worktree a partir de uma branch escolhida), `open_tab` (abrir o novo worktree num separador), `message` (commit), `label` (entrada de Abrir em), `profile` (perfil de agente). |
| no máximo 32 passos | Uma sequência tem entre 1 e 32 passos. |

As chaves desconhecidas numa sequência ou num passo são mantidas quando o GitPoulpi reescreve o
ficheiro. Os ids duplicados entre as sequências que pode ver são assinalados. Associe uma com
`[keybindings.sequence] <id> = "<chord>"`, por exemplo
`backup = "Ctrl+G b"`.
