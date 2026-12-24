[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · **Português (Brasil)** · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Referência do `config.toml`

Cada chave do `config.toml`, seu valor padrão e o que ela faz: as configurações comuns a qualquer forma de usar o GitPoulpi. Onde fica o arquivo e como um valor é escolhido: [Referência de configuração](config-reference.md). As configurações da interface de terminal ficam no [`tui.toml`](tui-toml.md).

Nas tabelas, **Reiniciar** significa que o valor é lido na inicialização; todo o
resto vale na hora (ou na próxima atualização, fetch ou fechamento das
Configurações).

## `[general]`

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `general.default_backend` | `"git2"` | A grafia antiga do backend principal do git: `git2` ou `system`. Ainda é lida quando `git_backend.main` não está definido (e a variável dela ou `--backend` ainda prevalecem sobre um `git_backend.main` no arquivo). As Configurações gravam `git_backend.main` e removem esta chave. Veja [`[git_backend]`](#git_backend-qual-implementação-faz-o-trabalho-do-git). |
| `general.auto_stash` | `"ask"` | Quando alterações locais bloqueiam um checkout (também o de uma nova branch), pull, merge, rebase, cherry-pick, revert ou pop/apply de stash: `ask` (um diálogo na TUI; a CLI e o MCP falham e citam `--autostash`), `always` (stash, executa, pop) ou `never` (recusa). Veja [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | O auto-stash também leva os arquivos untracked. |
| `general.initial_commits_in_graph` | `5000` | Commits que o Log carrega primeiro (no mínimo 500). Mais custa memória e tempo de desenho em repositórios enormes. |
| `general.lazy_load_commits_in_graph` | `true` | Carrega commits mais antigos conforme você rola perto do fim. Desativado: o Log para na contagem inicial. |
| `general.commits_per_lazy_page` | `1000` | Commits por página em segundo plano (no mínimo 50). |
| `general.max_commits_in_graph` | `100000` | Onde o carregamento sob demanda para (cerca de 300 bytes por commit); `0` = sem limite. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch All em segundo plano a cada N minutos, de 0 a 60; `0` = desativado. **Reiniciar.** |
| `general.auto_fetch_interval_unit` | `"auto"` | A unidade em que as Configurações mostram o intervalo: `minutes`, `hours` ou `auto`. Só de exibição: o intervalo é sempre `auto_fetch_interval_minutes` minutos. `auto` (e uma configuração sem a chave) escolhe a maior unidade que divide os minutos exatamente (60 aparece como “1 hora”, 45 como “45 minutos”); uma unidade que não serve é ignorada. As Configurações gravam as duas chaves; um GitPoulpi mais antigo ignora a unidade e continua lendo os minutos. |
| `general.fetch_on_tab_open` | `true` | Fetch All quando uma aba abre (pulado se o GitPoulpi fez fetch desse repositório há menos de 60 s). |
| `general.post_quantum_tls` | `true` | Oferece a troca de chaves híbrida pós-quântica X25519MLKEM768 nas conexões seguras do próprio GitPoulpi: hospedagem e rastreadores de issues, provedores de IA, avatares, fontes e downloads de atualizações. Ativado por padrão. Desative se um proxy ou um servidor antigo recusar a conexão. O tráfego do próprio git (inclusive SSH) não é afetado. Uma mudança vale a partir da próxima conexão. A etapa de uma atualização executada como administrador não lê este arquivo e sempre oferece o grupo híbrido. |
| `general.auto_prune` | `true` | Os fetches também fazem prune das branches de rastreamento remoto que sumiram. Não pode ser desfeito: uma ref removida pelo prune volta no próximo fetch se a branch reaparecer. Defina `false` para mantê-las. |
| `general.auto_prune_tags` | `false` | Um fetch também exclui as tags locais que o remoto excluiu (só as que estavam nele; uma tag que você nunca enviou é mantida). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Atualização das listas de pull requests / issues e do chip da barra de ferramentas, de 0 a 120; `0` = só sob demanda e por eventos. |
| `general.hosting_refresh_unit` | `"auto"` | A unidade em que as Configurações mostram a atualização: `minutes`, `hours` ou `auto`, lida como `general.auto_fetch_interval_unit`. Só de exibição. |
| `general.hosting_post_as` | `""` | O nome com que as mensagens a um host são publicadas quando o token do repositório é o de um bot (um token de GitHub App), por exemplo `my-app[bot]`: mostrado em toda caixa de texto e usado para reconhecer os seus próprios comentários. Vazio: perguntado ao host, senão aprendido na primeira publicação. Um repositório pode sobrescrevê-lo (Configurações, SSH e credenciais do repositório). |
| `general.keep_submodules_up_to_date` | `false` | Depois de um checkout ou pull, `git submodule update --init --recursive` quando um submódulo está fora de sincronia. Veja [Submódulos](submodules.md). |
| `general.default_branch_name` | `"main"` | Primeira branch de um repositório criado com Init; vazio deixa o git decidir. Não renomeia nada. |
| `general.delete_orig_files_after_merge` | `false` | Depois de um merge que conclui, exclui os arquivos de backup `*.orig`. |
| `general.optimistic_display` | `false` | “Mostrar na hora as mudanças de refs”: excluir, renomear, criar ou fazer fast-forward de uma branch e criar, mover ou excluir uma tag mostram na hora o resultado esperado (a pílula removida, movida ou adicionada, em itálico como pendente) até as refs reais chegarem; uma ação que falha é desfeita e a linha de status avisa. Até lá, uma ação sobre uma ref pendente é recusada com o motivo. Aplicado ao vivo. |
| `general.remember_tabs` | `true` | Reabre as abas da última sessão. Desativado, uma inicialização dentro de um repositório abre só esse repositório, e uma inicialização fora de um repositório abre só o Início. **Reiniciar.** |
| `general.radar_enabled` | `true` | O [Radar](radar.md): a aba dele, os comandos da paleta, o `Alt+R` e a busca em segundo plano. Desativado, tudo isso some e nada é buscado para ele. Aplicado na hora; não aparece em uma build sem o recurso `radar`. |
| `general.startup_tab_in_repo` | `"current-repo"` | A aba em que uma inicialização abre quando a pasta de onde parte está dentro de um repositório: `"current-repo"` (a aba desse repositório, aberta se preciso), `"last"` (a aba ativa no último encerramento), `"home"` ou `"radar"`. Um repositório indicado com `--repo` abre sempre a própria aba. `"last"` vira Início com `remember_tabs` desativado ou se não houver nada lembrado; `"radar"` vira Início se o Radar estiver desativado ou fora do build. Lido uma vez na inicialização; exige reinício. |
| `general.startup_tab_outside_repo` | `"home"` | A aba em que uma inicialização abre quando a pasta de onde parte não é um repositório (uma pasta de usuário, por exemplo): `"home"`, `"last"` ou `"radar"`. `"last"` vira Início com `remember_tabs` desativado ou se não houver nada lembrado; `"radar"` vira Início se o Radar estiver desativado ou fora do build. Lido uma vez na inicialização; exige reinício. |
| `general.startup_tab_launcher` | `"last"` | A aba em que uma inicialização abre quando o GitPoulpi é iniciado pelo atalho da área de trabalho ou do menu Iniciar que ele criou (passam `--launcher`), seja qual for a pasta: `"home"`, `"last"` ou `"radar"`. Tem prioridade sobre as duas configurações acima. `"last"` vira Início com `remember_tabs` desativado ou se não houver nada lembrado; `"radar"` vira Início se o Radar estiver desativado ou fora do build. Lido uma vez na inicialização; exige reinício. |
| `general.group_worktree_tabs` | `true` | Mantém as abas dos worktrees vinculados de um repositório logo depois da aba desse repositório: quando um worktree abre, quando a aba de um worktree é arrastada para longe (ela volta para junto do seu grupo; a aba do repositório é a cabeça do grupo e os seus worktrees a seguem) e quando a opção é ativada. Desativado, as abas ficam onde você as colocou. |
| `general.undo_depth` | `100` | Quantas operações o Desfazer pode voltar; `0` = ilimitado. |
| `general.conflict_detection` | `true` | Detecção proativa de conflitos: um selo no Log quando um merge da branch atual na branch de onde ela partiu daria conflito, calculado em segundo plano (um merge em memória: nada muda nos seus arquivos, no índice nem nas refs). Um repositório pode desativá-la para si (`[preferences] conflict_detection`). As branches base com que ela compara têm listas próprias: [`[conflict_prevention]`](#conflict_prevention-listas-de-branches-base). Veja [Resolver conflitos de merge](merge-conflicts.md#prevenção-de-conflitos). |
| `general.dev_mode` | ausente (automático) | Para quem compila o GitPoulpi a partir de um checkout; nunca aparece nas Configurações. Ausente: ligado quando o executável em uso fica em `<checkout>/target/<profile>/` (`Cargo.toml` e `crates/gitpoulpi-tui` ao lado de `target`). `true` / `false` força o valor. O modo de desenvolvimento só libera `ui.launcher_build`. A compilação do workspace do desktop também conta: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Registra o que um shell ou um agente de IA faz em branches, tags, stashes e HEAD como entradas do histórico de desfazer, marcadas como externas, para que `Ctrl+Z` possa reverter. Edições em arquivos nunca são capturadas. Exige `undo_enabled`. Veja [Desfazer e refazer](undo-redo.md#alterações-feitas-fora-do-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: nenhum controle de desfazer (o mais rápido), o histórico de desfazer é apagado, os botões Desfazer/Refazer desaparecem. Veja [Desfazer e refazer](undo-redo.md). |
| `general.active_profile` | `""` | Id da identidade de `[[profiles]]` com a qual os commits são feitos. Vazio, ou um perfil com nome ou e-mail em branco: `user.name` / `user.email` do git. |
| `general.external_editor` | `""` | Comando para *Abrir no editor externo* de um arquivo, por exemplo `code -r {file}`. Vazio: o VS Code quando instalado, senão o padrão do sistema. |
| `general.external_diff_tool` | `""` | Comando para *Abrir na ferramenta de diff externa*: `{local}` (versão commitada / HEAD), `{remote}` (versão da árvore de trabalho / índice). Vazio: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Comando para *Abrir na ferramenta de merge* em um cartão de conflito (um arquivo binário, LFS ou grande demais): `{base}`, `{local}` (A, atual), `{remote}` (B, recebido) e `{merged}` (o arquivo em que a ferramenta grava o resultado; o GitPoulpi faz stage dele quando a ferramenta termina com sucesso). Vazio: `git mergetool --no-prompt`. |
| `general.file_explorer` | por SO | Comando para *Mostrar na pasta*: `{path}` (o arquivo), `{dir}` (a pasta dele). Padrões: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Os três modelos de comando são divididos primeiro em argumentos (`"..."` agrupa
uma palavra), e depois os marcadores são preenchidos, de modo que caminhos com
espaços continuam sendo um único argumento. Nenhum shell é envolvido.

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` no `config.toml`

As poucas chaves de `[ui]` que são as mesmas seja qual for a interface que você usa: as ferramentas externas desta máquina, a identidade desta instalação, quais serviços de rede são consultados para os avatares e os padrões de `log --format mermaid`. Elas são lidas só do `config.toml`; as outras chaves de `[ui]` estão no [`tui.toml`](tui-toml.md#ui-no-tuitoml).

**Abrindo uma pasta em outro lugar**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.open_in` | *(ausente)* | A lista [Abrir em](open-in.md), um array de tabelas `[[ui.open_in]]` com `label` e `command`. Ausente significa “ainda não configurada”: a lista é calculada a partir das chaves legadas `ui.terminal_launch*` (um valor diferente de `auto` vira a primeira entrada), do gerenciador de arquivos do SO, dos multiplexadores e terminais detectados no ambiente (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) e dos editores encontrados no `PATH`. O primeiro salvamento pelas Configurações grava a lista. `open_in = []` é uma lista vazia. Não pode ser definida com `config set` (edite o arquivo). |
| `ui.open_in_default` | `""` | Rótulo da entrada que “Abrir no padrão” executa; vazio ou desconhecido significa a primeira entrada. |
| `ui.terminal_launch` | `"auto"` | Legado, veja abaixo e [Abrir em](open-in.md). Como o antigo *Terminal aqui* abria um terminal: `auto` (a predefinição de `ui.launch`, senão `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), uma predefinição, ou `custom`. |
| `ui.terminal_launch_command` | `""` | O modelo `custom`; `{repo}` é a pasta. |

Os **comandos de `ui.open_in`** são divididos primeiro em argumentos (espaço em
branco, `'...'`, `"..."`), e depois as variáveis são substituídas dentro de cada
argumento, de modo que uma pasta com espaços continua sendo um único argumento;
nenhum shell é envolvido, a menos que o comando inicie um (`sh -c '... "$GITPOULPI_CWD"'`).
Variáveis: `${cwd}` (a pasta da aba), `${repo}` (a raiz do repositório), `${name}`
(o nome-base da pasta), `${branch}` (vazio quando detached), `${web_url}` (a
página web do remoto `origin` quando é um projeto do GitHub ou GitLab, senão
vazio; uma entrada que a use se recusa a executar quando vazio), `${env:NAME}`
(vazio quando não definida). O antigo `{repo}` ainda significa `${cwd}`. Qualquer
outro `${...}` é um erro que o cita. Exemplo:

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

Legado: `ui.terminal_launch` e `ui.terminal_launch_command` ainda são lidos (eles
semeiam a lista enquanto `ui.open_in` estiver ausente: `custom` vira “Terminal
(custom)” com `{repo}` reescrito para `${cwd}`, o id de uma predefinição vira
essa predefinição), mas foram substituídos por `ui.open_in`.

**Editores de imagem**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.image_editors` | *(ausente)* | Os editores de imagem de “Editar em”, um array de tabelas `[[ui.image_editors]]` com `label` e `command`. Ausente significa “ainda não configurada”: a lista são os editores detectados nesta máquina (programas no `PATH`, instalações Flatpak, pastas de instalação conhecidas no Windows, `/Applications` no macOS), depois o aplicativo padrão do SO. O primeiro salvamento pelas Configurações grava a lista. `image_editors = []` é uma lista vazia. Não pode ser definida com `config set` (edite o arquivo). |
| `ui.image_editor_default` | `""` | Rótulo do editor que “Editar no editor padrão” executa; vazio ou desconhecido significa a primeira entrada. |

Os **comandos de `ui.image_editors`** são divididos primeiro em argumentos
(espaço em branco, `'...'`, `"..."`), e depois as variáveis são substituídas
dentro de cada argumento, de modo que um caminho com espaços continua sendo um
único argumento; nenhum shell é envolvido. Variáveis: `${file}` (o caminho
absoluto da imagem), `${dir}` (a pasta dela), `${name}` (o nome do arquivo),
`${repo}` (a raiz do repositório, vazia para uma cópia temporária), `${env:NAME}`
(vazio quando não definida). Qualquer outro `${...}` é um erro que o cita. Uma
imagem que não é o arquivo da árvore de trabalho (a versão de um commit, o
índice, um arquivo excluído) é aberta como uma **cópia temporária somente
leitura**, para que um editor não possa tocar no repositório. Editores sem linha
de comando (Affinity Photo da Microsoft Store, algumas instalações do Photoshop)
não estão nas predefinições: escreva uma entrada personalizada. Exemplo:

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

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.logo_color` | `""` | Combinação de cores do logo na janela Sobre, um slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); vazio ou desconhecido significa o padrão da compilação (`lavender`). Gravada quando você clica no logo ou escolhe uma cor em Sobre. |
| `ui.command_alias` | `""` | O nome do comando que inicia o GitPoulpi em um terminal, por exemplo `gp` (Configurações > Lançador, `gitpoulpi alias create`). Vazio: nenhum. Só letras, dígitos, `-`, `_` e `.`. É só o nome que o botão **Criar: alias de comando** usa; nada existe até você o criar. |
| `ui.command_alias_add` | `""` | O nome do segundo comando, por exemplo `gpa`, que executa `gitpoulpi --add`: ele abre a pasta atual em uma nova aba do GitPoulpi que já está aberto (Configurações > Lançador, `gitpoulpi alias create gpa --add`). Vazio: nenhum. Mesmas regras de nome; criado junto com `ui.command_alias` pelo botão **Criar**. |
| `ui.launcher_build` | `"current"` | Só no modo de desenvolvimento (veja `general.dev_mode`; só então aparece em Configurações > Lançador, e é ignorado nos outros casos). `"current"`: os atalhos e o alias de comando iniciam a compilação que os criou. `"newest"`: eles iniciam a compilação mais recente entre `target/dist` e `target/release` do checkout, decidida a cada clique, e iniciar qualquer uma das duas nunca os regrava. Para o programa de desktop, `"newest"` escolhe entre `desktop/target/dist` e `desktop/target/release`, nunca uma compilação do terminal. |

**Busca de avatares**

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Ordem de consulta: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Um host GitLab só é consultado por meio de um perfil conectado. |

**Padrões do Mermaid** (`log --format mermaid`; o Copiar como gitGraph do Mermaid do Log lembra as escolhas feitas no popup)

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Nível de detalhe do Copiar como gitGraph do Mermaid do Log: `structure`, `refs`, `subjects`, `full` (lembrado a partir do popup; o padrão de `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Direção desse grafo: `lr` (da esquerda para a direita) ou `tb` (de cima para baixo). |
| `ui.mermaid_fence` | `false` | Envolve o script do Mermaid copiado em um bloco de código `mermaid`. |
| `ui.mermaid_subject_width` | `40` | Os assuntos dos commits são cortados neste número de caracteres nos ids do Mermaid (`subjects`, `full`). |

## `[editor]`

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `editor.tab_size` | `4` | Colunas por tabulação, de 1 a 8 (editor e diffs). |
| `editor.eol` | `"auto"` | Fim de linha que o editor integrado grava: `auto` (mantém o do arquivo), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Cores da linguagem no editor. |
| `editor.line_numbers` | `true` | Números de linha no editor e nos diffs. |
| `editor.follow_selection` | `true` | Com o editor aberto, selecionar outro arquivo no painel direito também o abre no editor, depois de perguntar se as alterações não salvas devem ser salvas. Um arquivo que não pode ser editado abre na visualização habitual. Um arquivo de um commit sai do editor para o diff dele. |

## `[git]`, `[credentials]`, `[ssh]`

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `git.pull_mode` | `"merge"` | O que o Pull (botão, `Ctrl+G p`, `Git: Pull`) faz: `merge` (fast-forward quando possível), `ff_only`, `rebase`. Sempre passado explicitamente ao git. O antigo `fetch_all` é lido como `merge`. |
| `git.push_behavior` | `"direct"` | `direct` faz push para o remoto padrão; `ask` mostra antes o menu de remotos. |
| `git.push_group_preflight` | `true` | Antes de fazer push de uma branch para vários remotos, verifica cada destino primeiro (`ls-remote`, mais um fetch desse remoto só quando ele difere), para que um problema em um remoto posterior seja achado antes do primeiro push. |
| `git.commit_graph_maintenance` | `true` | Mantém atualizado o arquivo commit-graph do git (`objects/info/commit-graph`, o único arquivo que a libgit2 também lê) de cada repositório aberto: o daemon o grava com `git commit-graph write --reachable --changed-paths` quando ele falta ou quando a ponta de uma branch não está nele (commits novos, um fetch), alguns segundos depois de um pedido para o repositório, em prioridade baixa, uma gravação por vez, nunca por cima da trava de outro programa. Respeita `core.commitGraph = false`. `false`: o GitPoulpi nunca o grava. Ligado por padrão porque o próprio git mantém o arquivo por padrão (`gc.writeCommitGraph`) e ele é um cache, não uma configuração: nada muda na sua configuração. Aplicado ao vivo. |
| `git.merge_fast_forward` | `"never"` | O que um merge que você inicia (menu da branch, arrastar e soltar, paleta, `gitpoulpi merge`) faz quando a branch poderia avançar por fast-forward: `never` sempre cria um commit de merge (`--no-ff`), `allowed` faz fast-forward quando possível (o padrão do git, vale o `merge.ff`), `only` faz fast-forward ou recusa. A escolha do próprio repositório (Configurações > Opções de merge, `merge_fast_forward` no `repo-state.toml` dele) vence; `--ff`, `--no-ff` e `--ff-only` da CLI vencem as duas. Aplicado na hora. |
| `git.default_encoding` | `"utf-8"` | Codificação para texto que **não** é UTF-8 válido (conteúdo de arquivos, blame, diffs, mensagens de commit sem cabeçalho `encoding`): qualquer rótulo WHATWG (`windows-1252`, `shift_jis`, ...). Só exibição; o staging nunca recodifica. Um repositório pode substituí-la. |
| `git.lfs_enabled` | `true` | Mostra e controla o Git LFS. Um repositório pode substituí-la. Veja [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Antes de um pull ou push de um repositório que usa LFS, instala os filtros LFS / hook pre-push dele (`git lfs install --local`, só este repositório) quando ausentes. Veja [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Não usadas*: `core.autocrlf` / `core.eol` de um repositório são configurações do próprio git, editadas em Configurações > Git e codificação (ou `gitpoulpi repo-config`). O mesmo vale para `core.fsmonitor` e `core.untrackedCache` (as chaves liga/desliga da página gravam `true` ou removem a chave). |
| `credentials.https_mode` | `"credential_helper"` | Autenticação HTTPS para fetch, pull, push, clone: `credential_helper` (o do git), `prompt` (ignora helpers; o git pergunta em um terminal, então falha no daemon em segundo plano), `none` (só remotos públicos). Valores antigos `encrypted_file` são lidos como `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Tipo criado por *Gerar par de chaves*: `ed25519`, `rsa` (4096 bits), `ecdsa` (NIST P-256); o arquivo é `gitpoulpi_<type>`. O próprio SSH sempre usa o seu ssh-agent e a sua configuração do ssh. |
| `ssh.private_key_path`, `ssh.public_key_path` | não definidas | Gravadas por *Gerar par de chaves*. Quando `ssh.private_key_path` está definida, fetch, pull, push e clone executam o git com `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` faz o mesmo (o ssh escolhe a chave correspondente do agente) quando o caminho privado está vazio. Um `GIT_SSH_COMMAND`/`GIT_SSH` no ambiente ou um `core.sshCommand` na configuração do git (a fixação por repositório, `gitpoulpi ssh-command set --key`) vence. Lidas antes de cada transferência, então as mudanças valem para a próxima. |

## `[git_backend]` (qual implementação faz o trabalho do git)

Configurações > **Backend do git**. Ao vivo: o daemon as lê a cada pedido, então uma
mudança vale para a próxima operação sem reiniciar (um `--backend` com que o daemon
foi iniciado ainda prevalece para o backend principal).

```toml
[git_backend]
main = "system-git"           # absent: general.default_backend, else libgit2

[git_backend.operations]
status = "libgit2"            # absent or "inherit": the main backend
```

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `git_backend.main` | não definido (libgit2) | `libgit2` (no processo, sem processo para a maioria das leituras; o que ela não consegue fazer exatamente como o git ainda é passado ao programa `git`), `system-git` (o `git` instalado) ou `wsl` (git dentro de uma distribuição do WSL, somente Windows, veja [Git no WSL](#git-no-wsl)). As palavras antigas `git2` e `system` são aceitas. |
| `git_backend.wsl_distro` | `""` | A distribuição do WSL em que `wsl` executa o git, como `wsl --list` a nomeia; vazio: a distribuição padrão do WSL. O valor próprio de um repositório prevalece. |
| `git_backend.operations.repository` | `"inherit"` | Abrir e criar repositórios (ainda não há repositório, então a escolha própria de um repositório não se aplica). |
| `git_backend.operations.status` | `"inherit"` | O status e o estado do rebase. A libgit2 ainda usa `git` em um repositório LFS e durante um rebase em andamento. |
| `git_backend.operations.log` | `"inherit"` | O Log, as mensagens e estatísticas dos commits, o reflog, os nomes do mailmap. A libgit2 ainda usa `git` para um log filtrado por caminho. A contagem total de commits é `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Os diffs. A libgit2 ainda usa `git` para os diffs da árvore de trabalho e do índice em um repositório LFS. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Conteúdo de arquivos, listagens de árvores, busca na árvore, listas de ponteiros LFS. |
| `git_backend.operations.refs` | `"inherit"` | Listas de branches, tags, remotos, stashes, worktrees e submódulos; resolução de revisões, bases de merge, à frente/atrás. |
| `git_backend.operations.conflicts` | `"inherit"` | Listas e estágios de conflitos, previsão de conflitos. Depois que há conflitos, listá-los e o merge de 3 vias de um arquivo usam `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, descartar. Hunks e linhas, e tudo em um repositório LFS, usam `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Com hooks de commit, ou ao concluir um merge, um cherry-pick ou um revert, a libgit2 passa o commit ao `git`. |
| `git_backend.operations.branches` | `"inherit"` | Criar, renomear, excluir, definir o upstream, fast-forward. O fast-forward da branch atual, e tudo em um repositório LFS, usam `git`. |
| `git_backend.operations.tags` | `"inherit"` | Criar, excluir, anotar e mover tags. |
| `git_backend.operations.reset` | `"inherit"` | Reset: só o `soft` é feito pela libgit2; `mixed` e `hard` sempre usam `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword e amend. |
| `git_backend.operations.config` | `"inherit"` | A configuração do git do repositório, o comando SSH dele, as URLs dos remotos (um remoto ainda sem URL usa `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Os snapshots do histórico de desfazer; o próprio histórico de desfazer tenta primeiro a libgit2, seja qual for a escolha. |

Cada chave `git_backend.operations.*` acima aceita `inherit`, `libgit2`, `system-git` ou `wsl` (somente Windows).

As famílias que só um programa git faz aceitam `inherit`, `system-git` ou `wsl` (somente Windows); `libgit2` é aceito, mas nunca responde por elas. `inherit` usa o backend principal quando ele é um programa git (`system-git` ou `wsl`); senão, `system-git`.

| Chave | Padrão | O que cobre |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, verificações de remotos e refs remotas. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, o checkout de uma branch de rastreamento, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick e revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktrees. |
| `git_backend.operations.submodules` | `"inherit"` | Submódulos. |
| `git_backend.operations.rewrite` | `"inherit"` | Reescrita do histórico, divisão de commit, edições do mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Arquivos de patch, `git am`, descartes de hunks. |
| `git_backend.operations.file_history` | `"inherit"` | O histórico de um arquivo. |
| `git_backend.operations.patch_ids` | `"inherit"` | Equivalência por patch-id (`git cherry`). O patch-id da libgit2 não é o que o git compara. |
| `git_backend.operations.remotes` | `"inherit"` | Adicionar, renomear, remover remotos. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Resolução de conflitos. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Edições de ignore, atributos e fins de linha, exclusão de arquivos. |
| `git_backend.operations.recovery` | `"inherit"` | Operações interrompidas, o bloqueio do índice, commits perdidos. |

`gitpoulpi config set` recusa `wsl` fora do Windows; um arquivo que o nomeia (sincronizado de uma máquina Windows) ainda é carregado, e lá o git do sistema faz esse trabalho. A opção `--backend` só conhece `git2` e `system`.

Um repositório as substitui no seu `repo-state.toml` (`[preferences.git_backend]`,
mesmo formato). Da mais forte para a mais fraca: a escolha do repositório para a operação, o `main` do
repositório, a escolha global para a operação, o `main` global.

### Git no WSL

`wsl` executa o git dentro de uma distribuição Linux do Subsistema do Windows para Linux. Precisa de WSL, uma distribuição e o git 2.34 ou mais novo nela; senão, cada operação enviada para lá falha com uma mensagem dizendo o que falta, e as Configurações não oferecem a escolha. O GitPoulpi inicia um único `wsl.exe` por distribuição para todos os seus comandos git (iniciar o `wsl.exe` custa bem mais que a maioria dos comandos git), executando um pequeno auxiliar copiado para `~/.cache/gitpoulpi/` na distribuição no primeiro uso. Distribuições WSL 1 e WSL 2 funcionam: o GitPoulpi só fala com o `wsl.exe`. Para um repositório em uma unidade do Windows, o WSL 1 costuma ser o mais rápido para o git (lê a unidade diretamente, enquanto o WSL 2 passa por uma camada de compartilhamento de arquivos); para um repositório no sistema de arquivos da própria distribuição, é o WSL 2.

| Assunto | O que acontece |
|---|---|
| Caminhos | Caminhos do Windows viram caminhos do WSL e vice-versa: `C:\x` é `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (ou `\\wsl$\...`) é `/x` nessa distribuição. Um repositório dentro de outra distribuição, ou em um compartilhamento de rede, não pode ser alcançado. |
| Fins de linha | O Git para Windows costuma definir `core.autocrlf` na própria configuração, que o Git no WSL não lê. Para uma árvore de trabalho em uma unidade do Windows, o GitPoulpi entrega ao Git no WSL os `core.autocrlf` e `core.eol` do Windows como sua configuração de sistema, para que os dois vejam os mesmos arquivos; o seu `~/.gitconfig` do WSL e a configuração do próprio repositório ainda prevalecem. |
| Modos de arquivo | Em uma unidade do Windows os arquivos aparecem como executáveis para o Linux; repositórios criados pelo Git para Windows têm `core.filemode = false`, que o Git no WSL respeita. Um repositório criado pelo Git no WSL em uma unidade do Windows recebe a mesma resposta do próprio git. |
| Um lado por repositório | O Git para Windows e o Git no WSL registram detalhes de arquivo diferentes no índice, então depois que um o atualiza o outro relê todos os arquivos. Mantenha cada repositório de um só lado: as Configurações e o log avisam quando as operações de índice de um repositório se dividem entre os dois. |
| Remotos e configuração | Os valores gravados na configuração do repositório mantêm a grafia, para que as ferramentas do Windows ainda possam usá-los: um remoto adicionado como `C:\x\repo.git` continua assim, e o Git no WSL o alcança por uma reescrita de URL que o GitPoulpi lhe entrega a cada comando de rede (a forma `file:///C:/...` do Git LFS também). Outros valores de configuração com caminhos do Windows (um credential helper ou comando de hook, uma chave de assinatura, um `lfs.url`) não são traduzidos. |
| Atualização do índice | Antes dos comandos que confiam nos detalhes de arquivo do índice sem verificá-los (`reset`, `read-tree`, `sparse-checkout`), o GitPoulpi atualiza o índice para o Git no WSL, para que os detalhes gravados pelo Git para Windows não o façam recusar um arquivo como modificado. |
| Worktrees | Um worktree criado pelo Git no WSL grava caminhos do Linux no seu arquivo `.git`, que as ferramentas do Windows não conseguem seguir (e vice-versa). |
| Reftable | Um repositório no formato reftable precisa do git 2.45 ou mais novo na distribuição. |
| Credenciais | O Git no WSL usa o credential helper da própria configuração. Para compartilhar o Gerenciador de Credenciais do Git para Windows, defina no WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. O login próprio de um repositório definido no GitPoulpi continua valendo, com os caminhos dos programas traduzidos. |
| SSH | O `ssh`, as chaves e o agente da própria distribuição. Um arquivo de chave em uma unidade do Windows costuma ser recusado pelo ssh lá (as permissões parecem abertas demais). |
| Hooks, LFS, assinatura | Os hooks rodam no Linux (com ferramentas do Linux); o Git LFS precisa do `git-lfs` instalado na distribuição; a assinatura usa o `gpg` ou o ssh da distribuição. |

## `[[integrations]]` (hospedagem e issue trackers)

Gravado por Configurações > Integrações ou `gitpoulpi hosting integrations add`.
Todo tipo tem um cliente (só tokens pessoais, sem OAuth).

```toml
[[integrations]]
id = "corp"                         # o que --id recebe; o token é guardado em integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # a raiz da API é derivada dela
token_ref = "integration:corp"      # uma referência, nunca o token
name = "Corp GitLab"                # optional display name
account = "me@example.com"          # optional, see below
enabled = true                      # false: ignorada ao identificar o host
```

Um servidor auto-hospedado pode ser http simples: `url = "http://localhost:3000"` é mantida
como digitada (o esquema e a porta chegam a cada requisição, e um remoto nesse host
corresponde ao perfil). Um token enviado por http simples trafega sem criptografia, então use
http apenas em uma rede local ou confiável.

`kind` também aceita `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` e `gerrit`
(o Gitea e o Forgejo compartilham um cliente; um perfil Forgejo tem como padrão `https://codeberg.org`). Jira,
Trello, Linear, YouTrack e Redmine são apenas issue trackers; o Gerrit é só de revisão (as suas changes são os
pull requests, ele não tem issues). O Bitbucket Cloud não tem issue tracker.

`account` é a identidade não secreta ao lado do token, vazia e omitida para a
maioria dos tipos: o e-mail da conta Atlassian para `jira_cloud` e `bitbucket`
(uma conta Bitbucket vazia significa um token de acesso de workspace ou de
repositório, enviado como Bearer), a chave de API para `trello`, o nome de usuário para `gerrit` (o token é a sua senha
HTTP, enviada como HTTP basic). O próprio token
continua sendo o único segredo. Para `azure_devops`, a `url` é
`https://dev.azure.com/<organization>`; uma URL
`https://<organization>.visualstudio.com` é lida como a mesma organização. Para
`azure_devops_server`, é a raiz da coleção, como
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (a conta conectada) e `ssh` (a escolha de chave do perfil) são gravados
para você. O token vem de `GITPOULPI_TOKEN_<ID>` (id em maiúsculas, caracteres
não alfanuméricos como `_`), senão do token guardado, senão do seu credential
helper para esse host quando só um perfil o usa (apenas perfis GitHub e GitLab:
os outros tipos nunca leem o auxiliar de credenciais). Detalhes: [Integrações de
hospedagem e de rastreadores de issues](hosting-integration.md). A antiga
tabela `[[hosting]]` *não é usada*.

Para `local_markdown` (uma pasta de notas Markdown como fonte de issues) a `url` é a
pasta, relativa a cada repositório ou absoluta, e não há token. A sua tabela
opcional `[integrations.local]` define `statuses` (a ordem das colunas do quadro,
padrão `todo`, `doing`, `done`), `done_status` (padrão `done`),
`reference_prefix` (`LOC` mostra `LOC-12`) e `me` (o que "atribuídas a mim" quer dizer).
Veja [Issues locais e Obsidian](local-issues.md).

### `git_https` (usar esta conta para git por HTTPS)

Chave opcional de um perfil de host de código, `false` (e omitida) por padrão:

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull e push de remotos https:// em gitlab.example.com entram com este token
```

Ligada, todo repositório com um remoto `https://` no host do perfil usa o token do
perfil para o git, em vez do auxiliar de credenciais do sistema (sem janela do Git
Credential Manager). Precedência, da mais alta para a mais baixa: a configuração
HTTPS de `repo-auth` do próprio repositório, depois este padrão, depois os
auxiliares do sistema. `gitpoulpi repo-auth show` informa a origem efetiva
(`https_source`: `repository`, `integration_default` ou `system`, e
`https_source_text`, por exemplo `integration default: gitlab`). Valem as mesmas
recusas de um `repo-auth set --https integration:<id>` explícito: o token só é
enviado ao host do próprio perfil, só por `https`, e um perfil desativado, sem
confiança ou sem token recusa a transferência em vez de recorrer às credenciais da
máquina. Um repositório cujos remotos são ssh, estão em outro host ou usam `http`
simples não é afetado. Só um perfil por host pode tê-la ligada: ligá-la em um
segundo é recusado (um arquivo editado à mão com dois é lido como o primeiro na
ordem do arquivo, e `repo-auth show` avisa). Defina-a com
`gitpoulpi hosting integrations git-https <id> --enabled on|off` ou em
Configurações > Integrações (a caixa de um perfil conectado). Um repositório que
também tem remotos em outro host deve manter uma configuração explícita de
`repo-auth`: com o padrão, esse outro host não recebe nenhuma credencial deste
perfil e nenhum prompt.

Arquivo: `tui.toml`.

### `[integrations.radar]` (listas de toda a conta)

Tabela opcional de um perfil de host de código (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; não o Bitbucket Cloud). Ausente
significa todas as chaves desativadas. Escrita por `gitpoulpi hosting integrations radar`; lida por
`gitpoulpi hosting radar` e pelo Radar, e editada em Configurações > Integrações (o bloco Radar de um perfil conectado).

```toml
[integrations.radar]
review_requests = true    # solicitações aguardando a minha revisão, todos os repositórios
open_requests = false     # todas as solicitações abertas dos meus namespaces
include_drafts = false    # manter solicitações em rascunho nestas listas
assigned_issues = true    # issues abertas atribuídas a mim, todos os repositórios
namespaces = ["acme", "orbit/products"]  # uma entrada por linha nas Configurações; vazio = sem limite
namespaces_regex = false  # true: cada entrada é uma expressão regular sobre o caminho completo do repositório
review_mode = "ask"       # ask | clone | api
```

| Chave | Padrão | Significado |
|---|---|---|
| `review_requests` | `false` | Solicitações abertas que pedem a sua revisão, o repositório estando clonado ou não |
| `open_requests` | `false` | Todas as solicitações abertas do seu próprio namespace e de cada org ou grupo de que você é membro (ou de `namespaces`), nunca "tudo o que o token enxerga" |
| `include_drafts` | `false` | As solicitações em rascunho ficam fora destas listas, a menos que isto esteja ativado |
| `assigned_issues` | `false` | Issues abertas atribuídas a você, todos os repositórios |
| `namespaces` | `[]` | Quais repositórios cada lista mantém (solicitações de revisão, issues atribuídas, solicitações abertas); vazio significa sem limite, e `open_requests` então pesquisa o seu próprio namespace mais todas as participações (GitHub: no máximo 12 são pesquisados, GitLab: 10 grupos e 10 projetos próprios, Gitea, Forgejo e Gerrit: 10). Uma entrada corresponde ao caminho completo de um repositório (`group/sub/project`, no Azure DevOps `Project/repo`, no Bitbucket Data Center `KEY/repo`) quando é igual a ele ou é um prefixo de caminho que termina em `/`: `orbit` mantém `orbit/products/x`, não `orbitx/y`; maiúsculas e minúsculas são ignoradas. As Configurações mostram uma entrada por linha; um arquivo antigo pode ter uma só string separada por vírgulas (`"orbit, formation"`), que ainda carrega e é salva de volta como lista |
| `namespaces_regex` | `false` | Lê cada entrada de `namespaces` como uma expressão regular comparada com o caminho completo do repositório, como você a escreve (então `^orbit/(products\|infra)/` ancora no início; sem `^` ou `$` ela corresponde em qualquer ponto do caminho; acrescente `(?i)` para ignorar maiúsculas e minúsculas). `open_requests` então pesquisa as suas participações e as expressões filtram as linhas. Uma expressão inválida aparece sob o campo nas Configurações e não é salva; em um arquivo editado à mão ela deixa as listas vazias com uma nota |
| `review_mode` | `"ask"` | O que faz revisar uma solicitação cujo repositório não está clonado: `ask`, `clone` (clonar e depois revisar) ou `api` (revisar pela API do host) |

As respostas ficam em cache por perfil em `radar-account.json`, ao lado do
`config.toml`, por cinco minutos; o arquivo é um cache e pode ser apagado com segurança.

### O repositório de confiança (não está no `config.toml`)

Aquilo para que cada integração e cada perfil de IA com chave de API recebeu confiança (o endereço
dela, o id da conta, uma chave de certificado fixada, se o http simples foi permitido) fica em
`trust.toml`, na pasta de dados privada só do usuário (`<data>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` no Windows, `~/.local/share/gitpoulpi/private/`
no Linux). Ele não faz parte do `config.toml` de propósito: quem pode editar a
configuração não deve conseguir ampliar a confiança editando-a. Altere-o com
`gitpoulpi hosting integrations trust` e `gitpoulpi ai trust` (veja
[a verificação de segurança](hosting-integration.md#a-verificação-de-segurança)); o arquivo é
reescrito pelo GitPoulpi, não à mão.

## `[mcp]` (o que os agentes de IA podem fazer)

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `mcp.allow_mutations` | `false` | Desativado: ferramentas MCP que alteram qualquer coisa são recusadas; leituras, `ui_*` e propostas continuam funcionando. `true` deixa os agentes alterarem o repositório. |
| `mcp.mutation_allowlist` | `[]` | Não vazia: só estes nomes de ferramenta podem alterar coisas (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: recusa as ferramentas `ui_*` que movem a sua janela (não `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (a janela mostra um chip que você confirma), `auto` (aplicado a menos que você esteja ocupado), `off`. `--ui-control` no comando do servidor o substitui por agente. Também vale para `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Permite `ui_propose_*` / `gitpoulpi ui propose`: diálogos pré-preenchidos que você mesmo confirma. |
| `mcp.allow_history_purge` | `false` | Somente no `config.toml` (sem linha nas Configurações). `true` lista a ferramenta `rewrite_purge` para os agentes (ela ainda exige `allow_mutations`). Desativado, o agente não vê a ferramenta: um purge apaga de vez o histórico antigo de uma reescrita de histórico, o desfazer dela e os reflogs. A CLI e a TUI não são limitadas por ele. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (e o alias `gitpoulpi-mcp`) se recusam a iniciar, com uma mensagem que cita esta chave. Configurações > Agentes e MCP > *Servidor MCP*. Lida quando um agente inicia o servidor. |
| `mcp.bind` | `"127.0.0.1:8808"` | O endereço em que `--http` escuta quando você não informa nenhum (`--http ADDR` / `--bind` vencem). Só loopback, a menos que haja `--allow-remote`. Vazio ou o antigo `"stdio"` significam o padrão. Configurações > Agentes e MCP > *Porta do servidor MCP* edita a porta e mantém o host. |
| `mcp.http_auth` | `true` | `--http` só responde a uma requisição com `Authorization: Bearer <token>` (o token de `gitpoulpi mcp token`). `false` remove a verificação; o servidor então avisa no stderr, e `--allow-remote` é recusado. Configurações > Agentes e MCP > *Autenticação HTTP*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (um certificado gerado uma vez na pasta de dados privada, com a impressão digital SHA-256 impressa ao iniciar) ou `files` (`tls_cert` e `tls_key`). Com o TLS ativado, o servidor encerra o TLS por conta própria e não existe um listener simples. Configurações > Agentes e MCP > *TLS*. |
| `mcp.tls_cert` | `""` | Cadeia de certificados PEM usada com `tls = "files"`. |
| `mcp.tls_key` | `""` | Chave privada PEM usada com `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Você declara que um túnel ou proxy reverso na frente do endpoint cuida da criptografia. Isso não dá para conferir de dentro do servidor, então `--allow-remote` sem TLS exige que esteja definido. O trecho entre o proxy e o servidor é texto simples nessa rede. Configurações > Agentes e MCP > *Atrás de um túnel ou proxy reverso*. |
| `mcp.allow_sensitive_staging` | `false` | Somente no `config.toml`. Desativado, as ferramentas de stage do MCP não oferecem `allow_sensitive`, e um stage que adicionaria um arquivo sinalizado (veja `[privacy]`) é recusado com uma mensagem dizendo ao agente para perguntar a você. Ativado, um agente pode passar `allow_sensitive`. A CLI e a TUI não são controladas por ele: elas perguntam a você. |

`allow_mutations`, `mutation_allowlist` e `allow_ui` controlam apenas o servidor
MCP; a CLI é o seu próprio shell e não é controlada por elas. Veja [MCP e
agentes](mcp-and-agents.md#permissões).

## `[ai]` (IA integrada, desativada por padrão)

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `ai.enabled` | `false` | A chave geral. Desativada, nada de IA aparece em lugar nenhum e nada é enviado. |
| `ai.default_profile` | `"default"` | Id do perfil que as ações usam quando não indicam nenhum. |
| `ai.global_instructions` | `""` | Texto acrescentado ao prompt de toda ação. Pode usar `${repo}`, `${uilang}`, ... (veja [IA > Variáveis do prompt](ai.md#variáveis-do-prompt)); o mesmo vale para as instruções por ação e do repositório. |
| `ai.actions.<action>.profile` | `""` | Perfil de uma ação; vazio = o padrão. Ações: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Um espaço de trabalho (`workspaces.toml`, `[workspace.ai_instructions]` e `[workspace.ai_overrides.<action>]`) e um repositório podem acrescentar ou substituir essas instruções: veja [IA](ai.md#instruções). |
| `ai.actions.<action>.instructions` | `""` | Texto acrescentado só para essa ação. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` ou `no`: se o agente local de um rascunho de revisão de código trabalha dentro do repositório nessa execução, substituindo o `workdir` do perfil de IA. Um repositório pode definir o seu (`gitpoulpi ai review-context --repo`). Veja [IA > Contexto da revisão](ai.md#contexto-da-revisão). |
| `ai.review.include_claude_md` | `true` | Entrega a um rascunho de revisão de código o `CLAUDE.md` do repositório (raiz, lido na branch de destino da solicitação; cortado em 200 KB). |
| `ai.review.include_agents_md` | `true` | O mesmo para o `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Mais um arquivo para um rascunho de revisão de código: um caminho relativo à raiz do repositório, um caminho absoluto ou um link para um arquivo de um host de código (lido pelo perfil de integração correspondente, senão de forma anônima). Todos os arquivos juntos são cortados em 200 KB. |
| `ai.privacy.redact_secrets` | `true` | Substitui todo segredo que o scanner reconhece em uma requisição (um token, um bloco de chave privada, uma senha em uma URL, um valor `password = ...` que parece aleatório) por `[REDACTED:<rule>]` antes de ela sair. As Configurações > IA mostram um aviso vermelho enquanto está desativado. |
| `ai.privacy.exclude_sensitive_files` | `true` | Deixa de fora do que é enviado o diff de todo arquivo que corresponde a `privacy.sensitive_patterns`. Um agente local que trabalha na pasta do repositório ainda pode ler arquivos por conta própria: veja [IA > Privacidade](ai.md#privacidade). |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Máximo de bytes de tudo o que uma resposta redigida (ou descrição de issue) recebe além do seu próprio texto: o item e a sua conversa. Acima disso, os comentários mais antigos saem primeiro e o corte é informado em `truncated`. Mesmo intervalo dos outros limites em bytes. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Máximo de bytes de um arquivo do repositório entregue a uma resposta redigida. Usado quando a IA lê o repositório. Mesmo intervalo. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Máximo de bytes do mapa do repositório entregue a uma resposta redigida. Usado quando a IA lê o repositório. Mesmo intervalo. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Máximo de resultados de busca mantidos por termo de busca de uma resposta redigida. Usado quando a IA lê o repositório. Mantido entre 1 e 200. |
| `ai.limits.hosting_reply_terms` | `8` | Máximo de termos de busca que uma resposta redigida consulta. Usado quando a IA lê o repositório. Mantido entre 1 e 50. |
| `ai.limits.<limit>_enabled` | `true` | Se o limite de mesmo nome se aplica, uma chave para cada limite acima (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): a caixa logo antes do número em Configurações > IA > Limites. `false` significa sem limite para essa entrada: ela é enviada inteira, sem perguntas, e nada é informado como cortado (CLI e MCP incluídos). O número continua no arquivo, então `true` traz o mesmo limite de volta. Ausente, vale `true`. |
| `ai.hosting_reply.base_prompt` | `""` | O prompt base das duas ações de escrita (`hosting_reply`, `issue_body`). Vazio usa o embutido; o texto aqui o substitui, e os níveis de instruções continuam vindo depois. Editado em Configurações > IA > Respostas em um host. |
| `ai.hosting_reply.read_repository` | `false` | Se "Deixar a IA ler o repositório" começa marcado. Desligado por padrão: o repositório só é lido quando você o marca naquele uso. Um agente local ou um perfil de API o lê então como descrito em [o capítulo de IA](ai.md#acesso-ao-repositório). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Mantém a sessão de um agente local entre duas respostas quando o harness dele aceita. Vale quando a IA pode ler o repositório. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Por quanto tempo um contexto do repositório montado para uma resposta é reaproveitado. Mantido entre 1 e 1440. Vale quando a IA pode ler o repositório. |
| `ai.sent_preview.<action>` | `true` | Uma chave por ação (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): mostra "O que é enviado" antes de a requisição sair. O "Não mostrar de novo para ..." do diálogo grava `false`; Configurações > IA > *Mostrar o que é enviado antes de...* os ativa de novo. `rewrite_script` e `rewrite_rules` são aceitas, mas não têm efeito: os diálogos de reescrita do histórico sempre mostram o próprio painel. `worktree_name` é aceita, mas também não tem efeito: ele envia só o que você digitou no diálogo Criar worktree e os nomes das branches locais. |
| `ai.limits.conflict_bytes` | `40000` | Máximo de bytes que um conflito de merge (seus blocos base, atual e recebido juntos) pode ter quando "Sugerir resolução" o envia. Acima disso, o GitPoulpi não falha: avisa e oferece *Enviar mesmo assim* (só esta requisição), *Abrir configuração* e *Cancelar*; um conflito nunca é cortado. O limite é uma proteção do próprio GitPoulpi, não do modelo: aumente-o quando o seu modelo tiver espaço. Mantido entre 1000 e 50000000; configurável em Configurações > IA > Limites. Os outros limites abaixo funcionam do mesmo jeito e ficam todos nesse grupo. |
| `ai.limits.diff_bytes` | `200000` | Máximo de bytes do diff que a mensagem de um commit, uma explicação, um nome de stash, a descrição de um pull request, um plano de commits ou uma divisão de commit pode levar, e do diff inteiro de uma revisão de código. Acima disso nada é cortado em silêncio: no TUI, *Acima do limite da IA* oferece *Enviar tudo* (só esta requisição, nada cortado), *Enviar truncado* (o final fica de fora, como antes), *Abrir configuração* e *Cancelar*; a CLI e o MCP truncam e informam em `truncated` (`--send-all` envia tudo). Mantido entre 1000 e 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Máximo de bytes do diff de um arquivo em uma revisão de código. Acima disso, a mesma pergunta e as mesmas duas respostas; *Enviar truncado* encurta esse arquivo com uma nota visível. Mesma faixa. |
| `ai.limits.review_text_bytes` | `200000` | Máximo de bytes da descrição do pull request revisado. Acima disso, *Enviar truncado* corta a descrição com uma nota `[text cut]`. Mesma faixa. |
| `ai.limits.review_threads_bytes` | `200000` | Máximo de bytes da lista de comentários de revisão que já existem (dada para que o modelo não os repita). Acima disso, *Enviar truncado* corta a lista. Mesma faixa. |
| `ai.limits.review_context_file_bytes` | `200000` | Máximo de bytes de um arquivo de contexto do projeto (`CLAUDE.md`, `AGENTS.md`, o arquivo extra) dado a uma revisão de código. Acima disso, *Enviar truncado* encurta o arquivo com uma nota. Mesma faixa. |
| `ai.limits.review_context_bytes` | `200000` | Máximo de bytes de todos os arquivos de contexto juntos. Acima disso, *Enviar truncado* encurta o arquivo que passa do limite e deixa de fora os seguintes. Mesma faixa. |

A tabela `[preferences.ai_review]` própria de um repositório (no `repo-state.toml` dele, ou a entrada de um repositório que não está clonado em `remote-reviews.toml`) aceita as mesmas chaves, todas opcionais, mais `no_extra_file = true`: nenhum arquivo extra para esse repositório, seja o que for que `ai.review.extra_file` diga. Uma chave não definida, um `extra_file` não definido e um `no_extra_file` ausente herdam o valor global; definir `extra_file` como um arquivo limpa a chave e vice-versa.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # vazio = o padrão do tipo
base_url = ""           # vazio = o padrão do tipo (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # onde a chave de API é guardada; nunca a chave em si
command = ""            # somente local_agent: o programa exato ("claude", um alias, um wrapper, um caminho)
harness = ""            # somente local_agent: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; vazio = inferido de `command`
args = []               # somente local_agent, por exemplo ["-p", "--model", "haiku"]
run_mode = "headless"   # somente local_agent: headless (padrão) | terminal (a tela interativa do agente em um terminal virtual)
terminal_args = []      # somente local_agent: os argumentos do modo terminal (args mantém o conjunto headless)
workdir = "default"     # somente local_agent: default | dedicated | repository (default = pasta dedicada no modo terminal, pasta do GitPoulpi no modo headless)
timeout_secs = 0        # somente local_agent: segundos até o agente ser interrompido; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # somente local_agent, opcional: variáveis definidas só para esse processo
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = uma das variáveis do próprio GitPoulpi
```

`harness` escolhe as sugestões que Configurações > IA oferece (argumentos
headless, opções, opção e lista de modelos, variáveis de ambiente)
independentemente de `command`; as duas chaves são omitidas do arquivo quando
vazias. Os valores de ambiente nunca são registrados em log e ficam ocultos nas
Configurações quando parecem segredos.

Configurações > IA oferece predefinições para `harness`/`command`/`args`/`env` (as CLIs de agente comuns, com
suas opções headless, opção de modelo e variáveis de ambiente úteis) e para `kind`/`base_url`/`model` (os
provedores HTTP hospedados e locais); veja [IA > Configurar a IA](ai.md#configurar-a-ia).

Um perfil chamado *Default* é criado quando não há nenhum. Arquivos antigos com
`[[ai.presets]]` / `[ai.defaults]` são migrados ao carregar e mantidos em
`[[ai.legacy_presets]]`. Todo o resto: [Assistência de IA](ai.md).

## `[repos]`, `[session]`

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `repos.clone_root` | `""` | Onde o diálogo Clonar começa; vazio = `%USERPROFILE%\source\repos` ou `~/src`. |
| `repos.clone_start_source` | `"last"` | A fonte em que o diálogo Clonar abre: `last` (padrão, ou vazio) = a que ele mostrava quando foi fechado pela última vez, `url` = sempre Clonar por URL, ou o id de um perfil de integração (`id` na sua entrada `[[integrations]]`). Um perfil que não existe mais, está desativado ou não está conectado volta para Clonar por URL. A última fonte em si é estado, guardado em `clone-source.toml` na pasta de configuração, não aqui. |
| `repos.browse_root` | `""` | Onde Procurar abre; vazio = a última pasta escolhida, depois a pasta pessoal. |
| `repos.show_hidden` | `false` | O seletor de pastas mostra pastas ocultas (`Alt+H` alterna e salva). |
| `repos.show_siblings` | `false` | A árvore da esquerda do seletor de pastas também lista as outras pastas de cada nível aberto, como uma hierarquia real (`Alt+S` alterna e salva). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Onde o GitPoulpi guarda o que lembra sobre um repositório (filtros de refs, estado de recolhimento, a substituição pessoal do fluxo de trabalho, o cache de hospedagem): `in_git_dir` = `<git dir>/gitpoulpi` (compartilhada por todos os worktrees, nunca aparece em `git status`), `in_worktree` = `<repo>/.gitpoulpi` (o único lugar onde uma equipe pode fazer commit do `workflow.toml`), `user_data` = `<pasta de dados do SO>/repos/<name>-<id>` (`%APPDATA%\GitPoulpi\data` no Windows, `$XDG_DATA_HOME/gitpoulpi` no Linux, `~/Library/Application Support/GitPoulpi` no macOS). O valor antigo `".gitpoulpi"` ainda significa `in_worktree`. Mudar isto não move nada de volta: os dados encontrados em um `<repo>/.gitpoulpi` antigo são movidos para o lugar escolhido na primeira vez em que forem necessários. |

## `[log]` (o registro do aplicativo)

O que a aba “Aplicativo” do Registro de atividade mostra e o que “Copiar diagnóstico” cita. Detalhes: [Quando algo falha](troubleshooting.md#quando-algo-falha).

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `log.level` | `"info"` | A linha mais detalhada que é registrada: `error`, `warn`, `info`, `debug` ou `trace`. A caixa de nível do Registro de atividade a altera (e a salva aqui). |
| `log.retention_days` | `7` | Dias de arquivos de registro mantidos, incluindo hoje: de 1 a 3650, dez anos (um valor maior ou menor é ajustado ao limite). Sempre um número de dias, qualquer que seja a unidade em que as Configurações o mostrem. Os arquivos mais antigos são excluídos quando o GitPoulpi inicia. O arquivo de um dia também é limitado por `log.max_file_mb`, então o pior caso é cerca de `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | A unidade em que as Configurações mostram `log.retention_days`: `days`, `weeks`, `months`, `years` ou `auto`. Só de exibição, nunca muda por quanto tempo os arquivos são mantidos. Uma semana tem 7 dias, um mês tem 30 dias (não é um mês do calendário, então são os mesmos dias seja quando for aplicado) e um ano tem 365 dias. `auto`, e uma configuração escrita antes de esta chave existir, escolhe a maior unidade que divide os dias exatamente (14 dias aparecem como “2 semanas”, 45 dias como “45 dias”). Uma unidade que não divide os dias (`retention_days = 10` com `weeks`) é ignorada e os dias são mostrados. As Configurações gravam as duas chaves; um GitPoulpi mais antigo ignora a unidade e continua lendo os dias. |
| `log.max_file_mb` | `5` | O arquivo de um dia é rotacionado para um único backup `.old` nesse tamanho, então um dia nunca ocupa mais que o dobro. |
| `log.max_file_unit` | `"auto"` | A unidade em que as Configurações mostram o tamanho: `mib`, `gib` (1024 MiB) ou `auto`. Só de exibição: o tamanho é sempre `max_file_mb` MiB, de 1 a 1024. |
| `log.timings` | `true` | A aba Operações do Git do Registro de atividade mostra quanto tempo cada operação levou (`Push - 123 ms`: abrir um repositório, atualizar, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). As durações são medidas pela janela, do pedido até a resposta do daemon, então incluem a ida e volta por IPC. Desligado, oculta as durações e as entradas das operações bem-sucedidas. As falhas são sempre listadas. |
| `log.extended` | `false` | “Registro estendido”: a aba Operações do Git também lista as operações em segundo plano (a atualização periódica que consulta o status, o auto-fetch) com as durações. Elas são sempre gravadas no registro do aplicativo no nível `debug`. |
| `log.git_timings` | `false` | “Mostrar os tempos do git no registro de atividades”: cada chamada git da janela é listada com o backend que a executou (`git2`: libgit2, com o git do sistema por trás para o que a libgit2 não faz; `system`: git do sistema; `wsl`: git no WSL), cada processo git com o git que o executou (`system git` ou `wsl`), seus argumentos e sua duração, o tempo dentro do processo, a operação a que pertence e a ida e volta. Cada chamada é uma linha do registro do aplicativo (a aba Aplicativo do registro de atividades); a aba Operações do Git recebe uma entrada por ação (as chamadas dela) e uma por atualização após uma ação (o tempo da resposta da ação até o redesenho, dividido entre a espera, as leituras e o desenho, depois cada leitura). A duração de um processo vai até o início do seguinte, então inclui a leitura da saída dele. Aplicado ao vivo. |
| `log.commit_count` | `"system-git"` | Como o `carregados / total` da linha de status descobre o total. `"system-git"` executa `git rev-list --count` (um processo, o mais rápido em uma máquina normal: o git lê o arquivo commit-graph). `"libgit2"` conta dentro do processo com um revwalk da libgit2 e não inicia nada: escolha-o onde iniciar um processo é lento; com 50.000 commits leva cerca de 200 ms em segundo plano em vez de 12 ms, mas nenhum processo é iniciado. `"off"` nunca conta: a linha de status mostra só os commits carregados. Aplicado ao vivo. Uma contagem filtrada por caminho sempre usa o git do sistema. |
| `log.use_mailmap` | `true` | Mostra cada autor como o `.mailmap` do repositório (e `mailmap.file`) o nomeia no Log, no blame e no histórico de arquivo: o daemon pede ao git `%aN`/`%aE` (o backend de sistema) ou aplica ele mesmo os mesmos arquivos (o backend libgit2), então a resposta é idêntica. Os commits gravados não mudam e nada é reescrito. A busca por autor no Log casa com os nomes como são exibidos. Aplicado ao vivo; o Log relê dentro do seu polling de 2 s. |

Os arquivos são `gitpoulpi-YYYY-MM-DD.log` na pasta de estado do sistema (`~/.local/state/gitpoulpi/logs` no Linux; `<cache>\logs` no Windows e no macOS; `<config>/cache/logs` com `GITPOULPI_CONFIG_DIR`). Tokens, senhas e cabeçalhos `Authorization` são mascarados antes de qualquer coisa ser gravada.

## `[search]` (a busca no espaço de trabalho)

O que `gitpoulpi search` (e sua ferramenta MCP) examina. Detalhes: [Espaços de trabalho e busca na CLI](cli-reference.md#espaços-de-trabalho-e-busca).

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `search.commit_limit` | `200000` | Commits (do mais recente, em todas as branches, branches remotas e tags) cujas mensagens o índice de busca mantém na memória por repositório, cerca de 100 bytes mais a mensagem cada um. Um histórico maior é cortado aí e a resposta diz que é `partial`. `0` desliga a busca de commits (branches, tags, stashes e worktrees continuam sendo buscados). Lido ao vivo: a próxima busca obedece a uma alteração. |

## `[rewrite]` (reescrita de histórico)

O que `gitpoulpi rewrite` e o painel de reescrita do histórico protegem. Detalhes: [Reescrita do histórico](history-rewrite.md).

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Branches (nomes, ou padrões em que `*` casa com qualquer texto) que uma reescrita deixa em paz quando já foram publicadas, a menos que a execução as cite (`--include-protected BRANCH`; `--include-all-protected` para o push; a caixa de cada branch no painel). Somadas às bases que o `workflow.toml` de um repositório marca como `protected`. O push de uma reescrita as ignora do mesmo jeito. É a proteção do próprio GitPoulpi: a proteção de branch do host ainda decide se o push forçado é aceito. Lido ao vivo: a próxima prévia obedece a uma mudança. |
| `rewrite.external_scripts` | `["shell"]` | Quais linguagens de script externo a regra de Script pode usar: qualquer uma entre `"shell"` (bash ou sh; pwsh ou powershell para scripts PowerShell), `"python"`, `"lua"` (um Lua instalado; o Lua embutido está sempre ativo e não precisa de entrada). **Um script externo não é isolado: ele roda com os seus direitos.** Uma linguagem que não está na lista fica esmaecida no painel e é recusada (`scripts_disabled`) pela CLI, pelo MCP e pelo daemon. Mesmo estando na lista, um script externo que vem do repositório ou de uma receita compartilhada só roda depois que você confiou nele (`gitpoulpi rewrite script trust ARQUIVO`, ou a pergunta no painel); a confiança é ligada ao hash do conteúdo do script, então um script alterado pergunta de novo. Para ativar o Python, edite o `config.toml` (uma lista não pode ser definida com `config set`): `[rewrite]` e depois `external_scripts = ["shell", "python"]`. Lido ao vivo. |
| `rewrite.script_timeout_ms` | `5000` | Quanto tempo um script externo tem para responder a um commit. Em um timeout, toda a árvore de processos é encerrada e a reescrita falha (`script_failed`, citando o commit); nada foi movido. `0` vale como o padrão. Lido ao vivo. |
| `rewrite.script_timeout_unit` | `"auto"` | A unidade em que as Configurações mostram o tempo limite: `milliseconds`, `seconds` ou `auto`. Só de exibição: o limite é sempre `script_timeout_ms` milissegundos. As Configurações aceitam de 1 a 600000 (dez minutos); `0` continua valendo como o padrão. Lido ao vivo. |
| `rewrite.script_total_timeout_s` | `3600` | Quanto tempo uma passagem de um script externo pode levar no total. `0` vale como o padrão. Lido ao vivo. |
| `rewrite.script_total_timeout_unit` | `"auto"` | A unidade em que as Configurações mostram o tempo limite: `seconds`, `minutes`, `hours` ou `auto`. Só de exibição: o limite é sempre `script_total_timeout_s` segundos. As Configurações aceitam de 1 a 86400 (um dia); `0` continua valendo como o padrão. Lido ao vivo. |

## `[updates]` (procurando uma release mais nova)

O que o chip de versão da barra de título faz sobre releases mais novas. Detalhes: [Atualizações](updates.md).

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` pergunta ao GitHub uma vez por dia, em segundo plano, se existe uma release mais nova, e transforma o chip de versão em `vX.Y.Z disponível`. `"auto"` também baixa e prepara a atualização sozinho quando esta build veio de um arquivo de release (ele ainda pergunta antes de reiniciar); para qualquer outra build se comporta como `"notify"`. `"off"` nunca faz uma requisição. Aplicado ao vivo. |
| `updates.channel` | `"stable"` | `"stable"` considera só releases completas; `"prerelease"` também oferece candidatas a lançamento (`-rc.1`). Aplicado ao vivo. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | O `owner/name` no github.com cujas releases são verificadas. Enquanto esse repositório é privado, o GitHub responde 404, a menos que um token esteja guardado para o github.com (Configurações > Integrações); sem um, a verificação falha em silêncio e escreve uma linha no registro do aplicativo. |

Um administrador pode definir `mode`, `channel` (como `release_channel`) e `repo`, além de mais algumas opções de atualização, em um arquivo de política válido para a máquina inteira ou no registro do Windows. Uma chave que a política define vence o `config.toml` e aparece nas Configurações como **Definido pelo seu administrador**. O `mode` na política é um teto: você pode escolher um valor menor, nunca um maior. Veja [Distribuição corporativa](enterprise-distribution.md#o-arquivo-de-política-e-o-registro).

## `[privacy]` (arquivos sensíveis)

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Padrões de caminho no estilo do gitignore. Um padrão sem `/` corresponde ao nome do arquivo em qualquer profundidade, um com `/` ao caminho inteiro (um `/` no início o ancora na raiz); `*` e `?` ficam dentro de uma pasta, `**` atravessa pastas; um `!` permite de novo o que um padrão anterior pegou e a última correspondência vence; maiúsculas e minúsculas são ignoradas. Usado pela proteção de stage e por `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Fazer stage de um arquivo que corresponde a um padrão, ou cujo conteúdo tem um segredo reconhecido, pergunta antes (TUI), é recusado a menos que `--allow-sensitive` seja dado (CLI) ou que `mcp.allow_sensitive_staging` deixe o agente passar `allow_sensitive` (MCP). Arquivos de texto de até 1 MiB cada e 32 MiB no total são lidos; arquivos binários só são comparados pelo nome. Veja [Stage e commit](staging-and-committing.md#arquivos-sensíveis). |

## `[conflict_prevention]` (listas de branches base)

As branches que a detecção proativa de conflitos pode tomar como base da branch atual formam uma lista de padrões (veja [Resolver conflitos de merge](merge-conflicts.md#prevenção-de-conflitos)). As listas podem ter nome e ser compartilhadas; Configurações > Prevenção de conflitos as edita.

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `conflict_prevention.default_list` | `""` | O nome da lista que um repositório usa quando não tem uma própria. Vazio, ou um nome que nenhuma lista tem, significa o `**` integrado (todas as branches). Lido de novo a cada verificação, então uma mudança vale para os repositórios abertos sem reiniciar. |
| `conflict_prevention.lists` | nenhuma | As listas com nome, uma tabela cada: `[conflict_prevention.lists.release]` com `patterns = ["origin/release/**", "!origin/release/old"]`. Um `patterns` vazio permite todas as branches. Editar uma lista vale para todo repositório que a segue. |

Qual lista um repositório segue fica no `repo-state.toml` dele (abaixo). Precedência: os padrões próprios do repositório, depois a lista com nome que ele segue, depois `default_list`, depois `**`.

## `[installation]` (uma entrada por GitPoulpi nesta máquina)

Várias instalações podem compartilhar um só `config.toml` (um pacote, um checkout de desenvolvimento, uma build do cargo, um arquivo descompactado). Cada uma é identificada pela sua pasta (um id hexadecimal de 16 dígitos) e guarda a própria aparência e os próprios nomes em `[installation.settings.<id>]`, então a cor ou os aliases de uma instalação nunca mudam os de outra. Ninguém é a instalação principal até você escolher uma; a principal fica com os nomes de lançador simples `GitPoulpi` e as chaves compartilhadas `ui.logo_color`, `ui.command_alias` e `ui.command_alias_add`, que as builds mais antigas leem. Escrito pelo próprio GitPoulpi (e por `set_installation_in_file`), não por `config set`.

| Chave | Padrão | Valores e efeito |
|---|---|---|
| `installation.primary` | ausente | O id da instalação principal. Ausente: nenhuma. |
| `installation.settings.<id>` | nenhuma | Uma tabela por instalação: `path` (a pasta dela, atualizada quando muda de lugar), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informativo), `name` (o nome do lançador, `GitPoulpi (<label>)`, fixado na primeira execução), `desktop_name` (o nome do lançador do programa desktop; vazio: `GitPoulpi Desktop`, numerado `GitPoulpi Desktop 2` quando outra instalação já o usa, calculado e nunca salvo), `name_with_version` (desligado por padrão; ligado, acrescenta `<major>.<minor>` ao nome, `GitPoulpi Desktop 1.5` para o desktop), `logo_color` (a cor do polvo da interface de terminal), `desktop_logo_color` (a cor do polvo do programa desktop, escolhida na janela Sobre ou nas Configurações dele; vazio: usa `logo_color` até a cor do terminal mudar pela primeira vez e depois mantém a própria: a escolha de um programa nunca repinta o outro), `command_alias`, `command_alias_add`, `folder_menu_submenu` (vazio: a entrada do menu de pastas fica na raiz), `env` (vazio: o próprio id; instalações que compartilham um nome compartilham daemons, sessões e histórico de desfazer), `mcp_bind` (vazio: `mcp.bind`). Um valor vazio recorre a `ui.*` para a principal, senão ao padrão do tipo (um checkout de desenvolvimento usa `sun`). |

## `[[sequences]]`

Sequências de ações nomeadas: uma lista de comandos da paleta executados um após o outro
(por exemplo Backup: stage de tudo, escrever a mensagem com a IA, commit,
push). Uma tabela por sequência, com os passos como `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # o slug: a chave dela em [keybindings.sequence] e o nome na CLI
name = "Backup"                  # o seu texto, nunca traduzido
description = "Stage, commit com mensagem da IA, push"   # opcional
scope = "installation"           # installation (padrão) | machine | repo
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
| `scope` | `installation`: só a instalação cujo id é `owner` a vê. `machine`: toda instalação que compartilha este `config.toml`. `repo`: guardada no repositório em `.gitpoulpi/sequences.toml` (mesmo formato `[[sequences]]`), visível só ali e só depois que você confia nesse arquivo, porque um arquivo versionado são comandos de outra pessoa. |
| `steps[].run` | O id de um comando da paleta, o nome em snake_case mostrado em `[keybindings.palette]`. Só uma lista fixa é aceita: stage, commit, stash push, nova branch / tag, fetch, pull, push (e as variantes de push para todos, pull de todas, push de tags), os comandos de mensagem e de compositor de commits da IA, criação de worktree, abrir uma aba ou um terminal e force push com lease. Comandos destrutivos (descartar, reset, exclusões, remover worktree, stash drop, reescrita do histórico, sair, Configurações) e outras sequências não podem ser passos. Um passo que esta versão não conhece é mantido no arquivo e informado. |
| `steps[].pause` | `default`: o passo para no diálogo habitual quando precisa de dados. `always`: para antes dele e pede para continuar. `never`: nunca para; o passo então precisa das opções que o diálogo teria pedido (um `name` para uma nova branch ou worktree). O force push com lease não pode ser `never`. |
| `steps[].options` | Respostas por passo: `name` (nova branch, tag, worktree), `branch` (worktree a partir de uma branch escolhida), `open_tab` (abrir o novo worktree em uma aba), `message` (commit), `label` (entrada de Abrir em), `profile` (perfil de agente). |
| no máximo 32 passos | Uma sequência tem entre 1 e 32 passos. |

Chaves desconhecidas em uma sequência ou em um passo são mantidas quando o GitPoulpi reescreve o
arquivo. Ids duplicados entre as sequências que você vê são informados. Vincule uma com
`[keybindings.sequence] <id> = "<acorde>"`, por exemplo
`backup = "Ctrl+G b"`.
