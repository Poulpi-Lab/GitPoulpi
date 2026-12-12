[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · **Português (Portugal)** · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Referência de configuração

Que ficheiro de configuração contém o quê, onde estão os ficheiros e como é escolhido um valor. Cada chave, a sua predefinição e o que faz estão na página do seu ficheiro: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) e [`desktop.toml`](desktop-toml.md). Raramente precisa de editar um ficheiro à mão: o [ecrã de Definições](settings.md)
(`Ctrl+,`) escreve-os à medida que altera as coisas, e `gitpoulpi config set`
também.

## Dois ficheiros: `config.toml` e `tui.toml`

As definições estão em dois ficheiros da mesma pasta.

| Ficheiro | Contém |
|---|---|
| `config.toml` | Tudo o que é comum a todas as formas de usar o GitPoulpi: repositórios, contas e integrações, comportamento do git, IA, MCP, atualizações, instalações, ferramentas externas, e as poucas chaves de `[ui]` listadas em [`[ui]` em `config.toml`](config-toml.md#ui-em-configtoml). |
| `tui.toml` | As definições de interface da UI de terminal: a maior parte de `[ui]` (tema, disposição, colunas, apresentação de diffs e imagens, idioma, opções do rato e do terminal, ...), toda a tabela `[keybindings]` e `merge.side_by_side_min_width`. Estão listadas em [`[ui]` em `tui.toml`](tui-toml.md#ui-em-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) e [`[merge]`](tui-toml.md#merge). |

O [GitPoulpi Desktop](desktop.md) tem um terceiro ficheiro, [`desktop.toml`](desktop-toml.md), na mesma pasta:
a sua própria cópia das chaves `[ui]` de cada interface e de `[keybindings]`, mais algumas chaves
suas (tamanho da janela, zoom, barra de menus). Nunca lê nem escreve `tui.toml`. Consulte
[Definições: um ficheiro partilhado, um ficheiro por interface](desktop.md#definições-um-ficheiro-partilhado-um-ficheiro-por-interface).

- **Como aparece o `tui.toml`.** O GitPoulpi cria-o por si, como uma cópia das
  definições de interface encontradas em `config.toml`: quando a UI de terminal
  arranca e `config.toml` existe, ou na primeira alteração de uma definição de
  interface. O `config.toml` nunca é modificado por isso.
- **Depois de existir, é a única fonte** das chaves que lhe pertencem. Uma chave
  que ele não menciona assume a sua predefinição, não o valor que um
  `config.toml` antigo ainda possa ter para ela. Para repor uma dessas chaves,
  remova-a de `tui.toml`.
- **Um GitPoulpi mais antigo** instalado ao lado deste continua a ler o seu
  `config.toml` completo. Uma definição alterada depois na versão mais antiga não
  é aproveitada pela mais recente, e vice-versa.
- **Em que ficheiro está uma chave.** `gitpoulpi config get <chave>` imprime o
  ficheiro no campo JSON `file` (com `--json`), `gitpoulpi config set <chave>
  <valor>` escreve nele, e `gitpoulpi config path` imprime `path` (`config.toml`)
  e `tui_file` (`tui.toml`). `gitpoulpi config get`, `set` e as variáveis
  `GITPOULPI_UI_*` mantêm os mesmos nomes de chave (`ui.theme`) seja qual for o
  ficheiro que a contém; uma variável continua a prevalecer sobre ambos os ficheiros.
- **Instalações.** O aspeto de uma instalação que não seja a principal fica na
  sua entrada `[installation.settings.<id>]` de `config.toml` (veja
  [`[installation]`](config-toml.md#installation-uma-entrada-por-gitpoulpi-neste-computador)).

## Onde está, e como se escolhe um valor

| | |
|---|---|
| Ficheiro | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), e `tui.toml` e `desktop.toml` ao lado dele. `gitpoulpi config path` mostra-os. |
| Outra pasta | `GITPOULPI_CONFIG_DIR=<dir>` move toda a pasta de configuração (os ficheiros, `sessions/`, os ficheiros de porta do daemon): uma instalação portátil, um teste, ou um agente mantido longe das suas próprias definições. |
| Precedência | predefinição integrada, depois `config.toml` (`tui.toml` para as chaves que lhe pertencem), depois a variável `GITPOULPI_*`, depois uma opção da linha de comandos. Ganha a mais alta. Um valor errado (uma escolha mal escrita no ficheiro, uma variável incorreta) é um erro, nunca é ignorado em silêncio. |
| Variáveis | Ponha a chave em maiúsculas e transforme os pontos em sublinhados: `general.auto_prune` é `GITPOULPI_GENERAL_AUTO_PRUNE`. Só para chaves que o GitPoulpi realmente lê (não as marcadas *não usada* nas páginas de [`config.toml`](config-toml.md) e [`tui.toml`](tui-toml.md), nem listas como `ui.log_columns_hidden`). |
| Opções | `--backend git2\|system` define o backend principal do git (`git_backend.main`) de um daemon que esse comando inicia, diga o que disserem os ficheiros. |
| Tokens e chaves | Nunca neste ficheiro. Os tokens de alojamento e as chaves de API de IA vão para o credential helper do seu sistema (Git Credential Manager, libsecret / `pass`, Keychain); o ficheiro só guarda uma referência (`token_ref`). Sem um helper, guardar um token falha com uma mensagem e o token dura apenas a sessão. |

```
gitpoulpi config path                          # o ficheiro, e se já existe
gitpoulpi config get general.auto_stash        # o valor, a camada de onde vem (default/file/env/flag) e se alguma coisa o lê
gitpoulpi --json config get ui                 # uma secção inteira
gitpoulpi config set general.auto_stash always # verificado contra o esquema e depois escrito
```

`config set` mantém o ficheiro esparso (só as chaves que alguém definiu) e mantém
as chaves sobre as quais não foi questionado, mas descarta os comentários. Recusa
listas e tabelas inteiras, exceto `keybindings.*` (vários acordes separados por
espaços; vazio retira a atribuição). Edite `[[profiles]]`, `[[integrations]]` e
`[[ai.profiles]]` nas Definições ou à mão.

## Definições por repositório: `.gitpoulpi/repo-state.toml`

Guardado dentro do repositório; a pasta ignora-se a si própria (um `.gitignore`
com `*`), por isso nunca aparece como alteração. Escrito pela TUI e pela CLI;
raramente o edita.

| Chave | O que é | Definida com |
|---|---|---|
| `[preferences] encoding` | Sobrepõe-se a `git.default_encoding` aqui | Definições > Git e codificação |
| `[preferences] lfs_enabled` | Sobrepõe-se a `git.lfs_enabled` aqui | Definições > Git e codificação |
| `[preferences.git_backend]` | `main` e `[preferences.git_backend.operations]`: as escolhas de backend do git próprias deste repositório, com a forma de [`[git_backend]`](config-toml.md#git_backend-que-implementação-faz-o-trabalho-do-git); prevalecem sobre as globais | Definições > Git e codificação (**Backend do git**, o principal) |
| `[preferences] profile` | O id de `[[profiles]]` que assina os commits aqui; em falta significa `general.active_profile` | a lista de perfis da barra de ferramentas, **Repositório: alterar perfil...** |
| `[preferences] autocrlf`, `eol` | *Ainda não usadas* | Definições > Git e codificação |
| `[preferences] push_after_commit` | Faz push da branch para o seu upstream depois de cada commit (desativado quando ausente) | Definições > Definições do repositório > Commit |
| `[preferences] skip_hooks_by_default` | O Ignorar hooks do formulário de commit começa assinalado (desativado quando ausente) | Definições > Definições do repositório > Commit |
| `[preferences] squash_merge` | O merge de uma branch local faz squash: coloca em stage, sem commit de merge (desativado quando ausente) | Definições > Definições do repositório > Opções de merge |
| `[preferences] template_apply`, `template_strip_comments` | Preenche um formulário de commit vazio com o modelo; remove as linhas de comentário `#` ao fazer o commit (ambos desativados quando ausentes) | Definições > Definições do repositório > Modelo de mensagem |
| `[preferences] conflict_detection` | Deteção proativa de conflitos para este repositório; ausente segue `general.conflict_detection` | Definições > Definições do repositório > Prevenção de conflitos |
| `[preferences] conflict_base_branches` | Os padrões das Branches base próprios do repositório, um por linha (ainda usados como **Lista própria**) | Definições > Definições do repositório > Prevenção de conflitos |
| `[preferences] conflict_base_source` | De onde vêm as Branches base: `default` (a lista predefinida global), `list` (`conflict_base_list`) ou `own` (`conflict_base_branches`). Ausente: os padrões próprios quando existem, senão a predefinida | Definições > Definições do repositório > Prevenção de conflitos |
| `[preferences] conflict_base_list` | A `[conflict_prevention.lists.<nome>]` que este repositório segue quando a origem é `list`; uma lista eliminada recua para a predefinida | Definições > Definições do repositório > Prevenção de conflitos |
| `commit-template.txt` (um ficheiro ao lado de `repo-state.toml`) | O modelo de commit; o `commit.template` do git aponta para ele | Definições > Definições do repositório > Modelo de mensagem |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: as instruções de IA deste repositório | Definições > Definições do repositório > IA |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` para uma ação aqui | Definições > Definições do repositório > IA |
| `default_remote` | O remoto que o Push/Pull/Fetch de um clique usa | menu de remotos, `gitpoulpi remote default <name>` |
| `hosting_integration` | O perfil de `[[integrations]]` fixado aqui | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | O projeto do fornecedor que as listas de PRs / issues leem, como `{ integration, project, filter }`. `filter` é opcional: uma cláusula extra nativa do fornecedor (um fragmento JQL do Jira, uma condição WIQL do Azure, nomes de listas do Trello) juntada com AND à consulta da lista; o GitHub e o GitLab ignoram-no. | secções da barra lateral, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Substitui `git.merge_fast_forward` aqui: `never`, `allowed` ou `only` | Definições > Definições do repositório > Opções de merge |
| `[preferences] default_push_targets` | Os remotos para onde uma nova branch também envia, copiados para a branch quando ganha pela primeira vez um upstream | Definições > Definições do repositório > Git e codificação; veja [Vários remotos](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Os valores próprios deste repositório para as chaves de `[ai.review]` e `[ai.hosting_reply]`; as chaves ausentes herdam as globais | Definições > Definições do repositório > IA |
| `hosting_post_as`, `hosting_identity` | O nome com que as suas mensagens ao host são publicadas neste repositório (substitui `general.hosting_post_as`), e o login que o GitPoulpi aprende com a primeira mensagem publicada com um token de bot quando nenhum está definido | Definições > Definições do repositório > SSH e credenciais; veja [Conversas](conversations.md#publicar-como) |
| `assignment_blocked` | Nada pode ser atribuído a partir do GitPoulpi nas issues e pull requests deste repositório | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | As etiquetas que são as colunas do quadro de issues num host sem workflow, pela ordem do quadro | o botão **Colunas** do quadro |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | O que leu em último lugar de cada conversa (o resto fica por ler), se os eventos do sistema aparecem, e os comentários que esta instalação publicou (os que um bot pode editar ou apagar) | escritos pela vista de conversa |
| `reviews` | O estado local da revisão na aplicação por pedido: comentários pendentes, ficheiros vistos | escrito pela vista de revisão |
| `ref_visibility` | Refs ocultas / isoladas (solo) | barra lateral Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remotos ocultos do grafo por inteiro (todas as branches, também as obtidas mais tarde) | o ⊙ e o menu do remoto, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Secções da barra lateral e pastas de branches e tags recolhidas. `[folds]` guarda também `status_folders` (pastas recolhidas das árvores de ficheiros Unstaged / Staged) e `commit_folders` (pastas recolhidas da árvore de ficheiros alterados de um commit, igual para todos os commits), cada uma limitada a 500 caminhos, descartando os mais antigos primeiro | a barra lateral, as árvores de ficheiros |
| `pending_auto_stash` | Um stash que o GitPoulpi fez e ainda não repôs | escrito pelo daemon; veja [Auto-stash](log-and-history.md#auto-stash) |

## Outras variáveis de ambiente

| Variável | Efeito |
|---|---|
| `GITPOULPI_CONFIG_DIR` | A pasta de configuração (veja acima). |
| `GITPOULPI_TOKEN_<ID>` | Um token de alojamento para o perfil `<ID>`, por cima do guardado (CI, uso pontual). |
| `GITPOULPI_GIT` | O executável `git` a executar (predefinição: `git` no `PATH`; no Windows o verdadeiro `mingw64\bin\git.exe` por trás do atalho `cmd\git.exe` do Git for Windows, o que poupa um processo por chamada). |
| `GITPOULPI_LANG=fr` | O idioma da interface, por cima de `ui.language` (qualquer valor de `ui.language`; `qps` é um pseudo-locale para tradutores). Um valor desconhecido ou vazio é ignorado. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Sem imagens de todo, seja o que for que a configuração diga. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Sugestões de resolução das imagens (tamanho da célula em píxeis; sobreamostragem, predefinição 2, `1` poupa CPU). |
| `GITPOULPI_NO_BROWSER=1` | Nunca lançar um navegador web (o URL continua a ser mostrado). |
| `GITPOULPI_TIMING=1` | Escrever os tempos dos pedidos em `gitpoulpi-timing.log` na pasta temporária (relatórios de desempenho). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Não esperar por Enter depois de a TUI sair com um erro. |
