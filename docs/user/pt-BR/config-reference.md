[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · **Português (Brasil)** · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Referência de configuração

Qual arquivo de configuração guarda o quê, onde ficam os arquivos e como um valor é escolhido. Cada chave, seu valor padrão e o que ela faz estão na página do seu arquivo: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) e [`desktop.toml`](desktop-toml.md). Você
raramente precisa editar um arquivo à mão: a [tela de Configurações](settings.md)
(`Ctrl+,`) os grava conforme você muda as coisas, e `gitpoulpi config set`
também.

## Dois arquivos: `config.toml` e `tui.toml`

As configurações ficam em dois arquivos da mesma pasta.

| Arquivo | O que guarda |
|---|---|
| `config.toml` | Tudo o que é comum a qualquer forma de usar o GitPoulpi: repositórios, contas e integrações, comportamento do git, IA, MCP, atualizações, instalações, ferramentas externas e as poucas chaves de `[ui]` listadas em [`[ui]` no `config.toml`](config-toml.md#ui-no-configtoml). |
| `tui.toml` | As configurações de interface da interface de terminal: a maior parte de `[ui]` (tema, layout, colunas, exibição de diff e de imagem, idioma, opções de mouse e de terminal, ...), a tabela `[keybindings]` inteira e `merge.side_by_side_min_width`. Elas estão listadas em [`[ui]` no `tui.toml`](tui-toml.md#ui-no-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) e [`[merge]`](tui-toml.md#merge). |

O [GitPoulpi Desktop](desktop.md) tem um terceiro arquivo, [`desktop.toml`](desktop-toml.md), na mesma pasta:
a própria cópia das chaves `[ui]` de cada interface e de `[keybindings]`, mais algumas chaves
só dele (tamanho da janela, zoom, barra de menus). Ele nunca lê nem grava `tui.toml`. Veja
[Configurações: um arquivo compartilhado, um arquivo por interface](desktop.md#configurações-um-arquivo-compartilhado-um-arquivo-por-interface).

- **Como o `tui.toml` aparece.** O GitPoulpi o cria sozinho, como uma cópia das
  configurações de interface encontradas no `config.toml`: quando a interface de
  terminal inicia e o `config.toml` existe, ou na primeira mudança de uma
  configuração de interface. O `config.toml` nunca é modificado por isso.
- **Depois que ele existe, é a única fonte** das chaves que ele possui. Uma chave
  que ele não menciona assume o padrão, não o valor que um `config.toml` antigo
  ainda possa ter para ela. Para redefinir uma chave assim, remova-a do `tui.toml`.
- **Um GitPoulpi mais antigo** instalado ao lado deste continua lendo o seu próprio
  `config.toml` completo. Uma configuração mudada depois na versão mais antiga não é
  adotada pela mais nova, e vice-versa.
- **Em qual arquivo está uma chave.** `gitpoulpi config get <chave>` imprime o
  arquivo no campo JSON `file` (com `--json`), `gitpoulpi config set <chave> <valor>`
  grava nele, e `gitpoulpi config path` imprime `path` (`config.toml`) e `tui_file`
  (`tui.toml`). `gitpoulpi config get`, `set` e as variáveis `GITPOULPI_UI_*`
  mantêm os mesmos nomes de chave (`ui.theme`), seja qual for o arquivo que guarda
  a chave; uma variável ainda vence os dois arquivos.
- **Instalações.** A aparência de uma instalação que não é a principal fica na
  entrada `[installation.settings.<id>]` dela no `config.toml` (veja
  [`[installation]`](config-toml.md#installation-uma-entrada-por-gitpoulpi-nesta-máquina)).

## Onde fica e como um valor é escolhido

| | |
|---|---|
| Arquivo | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), e `tui.toml` e `desktop.toml` ao lado dele. `gitpoulpi config path` os mostra. |
| Outra pasta | `GITPOULPI_CONFIG_DIR=<dir>` move a pasta de configuração inteira (os arquivos, `sessions/`, os arquivos de porta do daemon): uma instalação portátil, um teste, ou um agente mantido longe das suas próprias configurações. |
| Precedência | padrão embutido, depois `config.toml` (`tui.toml` para as chaves que ele possui), depois a variável `GITPOULPI_*`, depois uma opção de linha de comando. Vence a mais alta. Um valor errado (uma escolha com erro de digitação no arquivo, uma variável inválida) é um erro, nunca ignorado em silêncio. |
| Variáveis | Coloque a chave em maiúsculas e troque os pontos por sublinhados: `general.auto_prune` é `GITPOULPI_GENERAL_AUTO_PRUNE`. Só para chaves que o GitPoulpi realmente lê (não as marcadas como *não usadas* nas páginas do [`config.toml`](config-toml.md) e do [`tui.toml`](tui-toml.md), nem listas como `ui.log_columns_hidden`). |
| Opções | `--backend git2\|system` define o backend principal do git (`git_backend.main`) de um daemon que esse comando inicia, não importa o que digam os arquivos. |
| Tokens e chaves | Nunca neste arquivo. Os tokens de hospedagem e as chaves de API de IA vão para o auxiliar de credenciais do seu sistema (Git Credential Manager, libsecret / `pass`, Keychain); o arquivo guarda só uma referência (`token_ref`). Sem um helper, guardar um token falha com uma mensagem e o token dura só a sessão. |

```
gitpoulpi config path                          # o arquivo, e se ele já existe
gitpoulpi config get general.auto_stash        # o valor, a camada de onde veio (default/file/env/flag), e se algo o lê
gitpoulpi --json config get ui                 # uma seção inteira
gitpoulpi config set general.auto_stash always # validado contra o esquema, depois gravado
```

`config set` mantém o arquivo enxuto (só as chaves que alguém definiu) e mantém
as chaves sobre as quais não foi perguntado, mas descarta os comentários. Ele
recusa listas e tabelas inteiras, exceto `keybindings.*` (vários acordes
separados por espaços; vazio remove o atalho). Edite `[[profiles]]`,
`[[integrations]]` e `[[ai.profiles]]` nas Configurações ou à mão.

## Configurações por repositório: `.gitpoulpi/repo-state.toml`

Guardado dentro do repositório; a pasta se ignora sozinha (um `.gitignore` com
`*`), então nunca aparece como alteração. Gravado pela TUI e pela CLI; você
raramente o edita.

| Chave | O que é | Definida com |
|---|---|---|
| `[preferences] encoding` | Substitui `git.default_encoding` aqui | Configurações > Git e codificação |
| `[preferences] lfs_enabled` | Substitui `git.lfs_enabled` aqui | Configurações > Git e codificação |
| `[preferences.git_backend]` | `main` e `[preferences.git_backend.operations]`: as escolhas de backend do git próprias deste repositório, no formato de [`[git_backend]`](config-toml.md#git_backend-qual-implementação-faz-o-trabalho-do-git); prevalecem sobre as globais | Configurações > Git e codificação (**Backend do git**, o principal) |
| `[preferences] profile` | O id de `[[profiles]]` que assina os commits aqui; ausente significa `general.active_profile` | a lista de perfis da barra de ferramentas, **Repositório: alterar perfil...** |
| `[preferences] autocrlf`, `eol` | *Ainda não usadas* | Configurações > Git e codificação |
| `[preferences] push_after_commit` | Faz push da branch para o seu upstream depois de cada commit (desativado quando ausente) | Configurações > Configurações do repositório > Commit |
| `[preferences] skip_hooks_by_default` | O Ignorar hooks do formulário de commit começa marcado (desativado quando ausente) | Configurações > Configurações do repositório > Commit |
| `[preferences] squash_merge` | O merge de uma branch local faz squash: coloca em stage, sem commit de merge (desativado quando ausente) | Configurações > Configurações do repositório > Opções de merge |
| `[preferences] template_apply`, `template_strip_comments` | Preenche um formulário de commit vazio com o modelo; remove as linhas de comentário `#` na hora do commit (as duas desativadas quando ausentes) | Configurações > Configurações do repositório > Modelo de mensagem |
| `[preferences] conflict_detection` | Detecção proativa de conflitos neste repositório; ausente, segue `general.conflict_detection` | Configurações > Configurações do repositório > Prevenção de conflitos |
| `[preferences] conflict_base_branches` | Os padrões próprios de Branches base do repositório, um por linha (ainda usados como **Lista própria**) | Configurações > Configurações do repositório > Prevenção de conflitos |
| `[preferences] conflict_base_source` | De onde vêm as Branches base: `default` (a lista padrão global), `list` (`conflict_base_list`) ou `own` (`conflict_base_branches`). Ausente: os padrões próprios quando existem, senão o padrão | Configurações > Configurações do repositório > Prevenção de conflitos |
| `[preferences] conflict_base_list` | A `[conflict_prevention.lists.<name>]` que este repositório segue quando a origem é `list`; uma lista excluída volta ao padrão | Configurações > Configurações do repositório > Prevenção de conflitos |
| `commit-template.txt` (um arquivo ao lado de `repo-state.toml`) | O modelo de commit; o `commit.template` do git aponta para ele | Configurações > Configurações do repositório > Modelo de mensagem |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: as instruções de IA deste repositório | Configurações > Configurações do repositório > IA |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` de uma ação aqui | Configurações > Configurações do repositório > IA |
| `default_remote` | O remoto que Push/Pull/Fetch de um clique usam | menu de remotos, `gitpoulpi remote default <name>` |
| `hosting_integration` | O perfil de `[[integrations]]` fixado aqui | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | O projeto do provedor que as listas de PRs / issues leem, como `{ integration, project, filter }`. `filter` é opcional: uma cláusula extra nativa do provedor (um fragmento JQL do Jira, uma condição WIQL do Azure, nomes de listas do Trello) acrescentada com AND à consulta da lista; GitHub e GitLab a ignoram. | seções da barra lateral, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Substitui `git.merge_fast_forward` aqui: `never`, `allowed` ou `only` | Configurações > Configurações do repositório > Opções de merge |
| `[preferences] default_push_targets` | Os remotos para os quais uma nova branch também é enviada, copiados para a branch quando ela recebe um upstream pela primeira vez | Configurações > Configurações do repositório > Git e codificação; veja [Vários remotos](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Os valores próprios deste repositório para as chaves de `[ai.review]` e `[ai.hosting_reply]`; as chaves ausentes herdam as globais | Configurações > Configurações do repositório > IA |
| `hosting_post_as`, `hosting_identity` | O nome com que suas mensagens ao host são publicadas neste repositório (substitui `general.hosting_post_as`) e o login que o GitPoulpi aprende na primeira mensagem publicada com um token de bot, quando nenhum está definido | Configurações > Configurações do repositório > SSH e credenciais; veja [Conversas](conversations.md#publicar-como) |
| `assignment_blocked` | Nada pode ser atribuído pelo GitPoulpi nas issues e nos pull requests deste repositório | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Os rótulos que são as colunas do quadro de issues em um host sem fluxo de trabalho, na ordem do quadro | o botão **Colunas** do quadro |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | O que você leu por último de cada conversa (o resto é não lido), se os eventos do sistema aparecem e os comentários que esta instalação publicou (os que um bot pode editar ou excluir) | gravados pela visão da conversa |
| `reviews` | O estado local da revisão no app por solicitação: comentários pendentes, arquivos vistos | gravado pela visão da revisão |
| `ref_visibility` | Refs ocultas / em solo | Barra lateral Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remotos ocultos do grafo por inteiro (todas as branches, inclusive as buscadas depois) | o ⊙ e o menu do remoto, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Seções da barra lateral e pastas de branches e de tags recolhidas. `[folds]` também guarda `status_folders` (pastas recolhidas das árvores de arquivos Unstaged / Staged) e `commit_folders` (pastas recolhidas da árvore de arquivos alterados de um commit, a mesma para todo commit), cada uma limitada a 500 caminhos, descartando os mais antigos primeiro | a barra lateral, as árvores de arquivos |
| `pending_auto_stash` | Um stash que o GitPoulpi fez e ainda não devolveu | gravado pelo daemon; veja [Auto-stash](log-and-history.md#auto-stash) |

## Outras variáveis de ambiente

| Variável | Efeito |
|---|---|
| `GITPOULPI_CONFIG_DIR` | A pasta de configuração (veja acima). |
| `GITPOULPI_TOKEN_<ID>` | Um token de hospedagem para o perfil `<ID>`, sobre o guardado (CI, uso pontual). |
| `GITPOULPI_GIT` | O executável `git` a rodar (padrão: `git` no `PATH`; no Windows o verdadeiro `mingw64\bin\git.exe` por trás do shim `cmd\git.exe` do Git for Windows, o que economiza um processo por chamada). |
| `GITPOULPI_LANG=fr` | O idioma da interface, sobre `ui.language` (qualquer valor de `ui.language`; `qps` é um pseudo-locale para tradutores). Um valor desconhecido ou vazio é ignorado. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Nenhuma imagem, seja o que for que a configuração diga. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Dicas de resolução de imagem (tamanho da célula em pixels; superamostragem, padrão 2, `1` economiza CPU). |
| `GITPOULPI_NO_BROWSER=1` | Nunca abrir um navegador (a URL continua sendo mostrada). |
| `GITPOULPI_TIMING=1` | Grava os tempos das requisições em `gitpoulpi-timing.log` na pasta temporária (relatórios de desempenho). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Não esperar por Enter depois que a TUI sai com um erro. |
