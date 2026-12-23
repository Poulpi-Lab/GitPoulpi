[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · **Português (Portugal)** · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

O GitPoulpi Desktop é o GitPoulpi na sua própria janela nativa. Não é um
produto à parte: tem as mesmas funcionalidades, os mesmos nomes, a mesma paleta
de comandos e os mesmos atalhos que a UI de terminal, e comunica com o mesmo
processo em segundo plano da sessão, pelo que uma alteração feita na janela de
ambiente de trabalho, na UI de terminal, na CLI ou por um agente de IA (MCP)
aparece de imediato nas outras.

Tudo o resto desta documentação aplica-se também à janela de ambiente de
trabalho. Esta página indica apenas o que lhe é específico: como obtê-la, onde
ficam as suas definições, as convenções de ambiente de trabalho que acrescenta e
as poucas funcionalidades do terminal que deixa de fora. Onde um gesto ou um
ecrã difere realmente, as outras páginas têm uma nota curta **Ambiente de trabalho** com uma
ligação para aqui.

## O que acrescenta à UI de terminal

![A janela de ambiente de trabalho num repositório: a barra lateral Refs, o grafo de commits e as alterações de trabalho com o formulário de commit](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/desktop-main.png)

A janela mantém a disposição da UI de terminal (separadores, barra de
ferramentas, barra lateral Refs, Log, painel direito, barra de estado) e todos
os comandos, e acrescenta as convenções de uma aplicação de ambiente de
trabalho:

- **Uma barra de menus**: Ficheiro, Editar, Ver, Repositório, Branch, Git,
  Alojamento, Ferramentas e Ajuda. Cada item é um comando da paleta, com o
  respetivo atalho à direita; os comandos de um grupo ficam num submenu que se
  abre ao lado. Um item que não pode ser executado agora aparece esbatido, e
  deixar o ponteiro sobre ele mostra o motivo. Por predefinição, a barra fica
  oculta até premir `Alt` ou `F10`; `Alt` + a letra sublinhada abre um menu
  diretamente. **Definições > Aspeto > Barra de menus** mantém-na sempre
  visível, ou nunca a mostra. A coluna de atalhos mostra apenas combinações de
  teclas: um comando que só se alcança num sítio (uma tecla do separador de
  gestão, um clique duplo) não mostra nenhuma, e deixar o ponteiro sobre ele
  mostra onde.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` e `Ctrl+0` (também no teclado numérico)
  ajustam o tamanho do texto de toda a janela; o menu Ver e a paleta têm as
  mesmas linhas. **Definições > Aspeto > Zoom (%)** define-o de 50 a 300.
- **O rato em todo o lado**, com as formas de ponteiro do sistema: uma mão sobre
  os controlos, um cursor de texto onde quer que arrastar selecione texto,
  formas de redimensionamento nos divisores e nos limites das colunas. Nada
  depende do suporte de um terminal.
- **Arrastar e largar**: refs sobre refs, ficheiros entre as listas Unstaged e
  Staged, linhas do plano de rebase e das listas das Definições, cartões do
  quadro entre colunas. O que arrasta segue o ponteiro como uma cópia esbatida
  de si mesmo: a mesma pílula de ref, linha, separador ou cabeçalho de coluna.
- **Janelas de diálogo que se movem e redimensionam**: arraste uma janela de
  diálogo pela barra de título, redimensione as maiores por qualquer um dos
  quatro limites e dos quatro cantos, e faça duplo clique na barra de título
  para devolver uma janela ao seu próprio tamanho e lugar. O equivalente no
  teclado é o mesmo da UI de terminal (`Ctrl+N` e depois `m`). Consulte
  [Mover e redimensionar janelas](mouse-and-gestures.md#mover-e-redimensionar-janelas).
- **Seleção de texto** com o rato no diff, na mensagem do commit nos detalhes do
  commit e no editor, copiada para a área de transferência do sistema com
  `Ctrl+C` (ou `y` no diff).
- **Os botões da janela na barra de título**: minimizar, maximizar e fechar, e
  um botão **Paleta** mesmo à esquerda de Pesquisa global que abre a paleta de
  comandos (`Ctrl+P`); a linha de separadores mantém a sua lista de separadores
  `…`, mas não tem botão `⌘`.
- **Tipos de letra próprios**: os tipos de letra da interface e monoespaçado
  estão incorporados no programa, pelo que não é necessária nenhuma Nerd Font
  nem tipo de letra de emoji para os ícones. Cinco partes da janela (interface,
  Log, barra lateral, detalhes, código) podem ter cada uma a sua própria
  família, tamanho e espessura.
- **Imagens desenhadas pela janela**: o grafo de commits, os avatares dos
  autores e a vista de imagens não precisam de nenhum protocolo gráfico de
  terminal.

![A barra de menus mostrada com F10, com o menu Git aberto: cada item com o seu atalho, os itens que não podem ser executados agora esbatidos](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/desktop-menu-bar.png)

Mantém-se o mesmo desenho centrado no teclado: `?` lista todas as teclas,
`Ctrl+P` encontra qualquer comando, `Ctrl+,` abre as Definições.

![A paleta de comandos filtrada por «stage»](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/desktop-palette.png)

## Como obter

Cada versão traz o GitPoulpi Desktop ao lado do produto de terminal, com o
mesmo número de versão: um arquivo de versão por sistema (Windows x86_64, Linux
x86_64, macOS em Apple silicon e Intel), um instalador do Windows e um MSI,
`install.sh --product desktop` para Linux e macOS, e o pacote
`gitpoulpi-desktop` para Chocolatey, Scoop, apt e Homebrew (um cask),
`GitPoulpi.GitPoulpiDesktop` para o winget e `gitpoulpi-desktop-bin` no AUR. A
tabela e os passos estão em [Instalação](installation.md#gitpoulpi-desktop).
Cada um deles instala a janela com a sua própria cópia do programa
`gitpoulpi`, ao lado de (nunca por cima de) uma instalação de terminal, e
atualiza-se pelo seu próprio canal, tal como o produto de terminal (consulte
[Atualizações](updates.md)).

Precisa do mesmo que a UI de terminal (um `git` do sistema 2.34 ou mais
recente, consulte [O que precisa](installation.md#o-que-precisa)), exceto o
terminal e a Nerd Font.

### A partir do crates.io

Com uma toolchain Rust estável e recente:

```
cargo install --locked gitpoulpi-desktop
```

Isto compila o programa `gitpoulpi-desktop` na pasta `bin` do Cargo. Não precisa
de mais nada ao lado: a janela arranca ela própria o seu processo em segundo
plano. Os lançadores da UI de terminal nas Definições procuram o `gitpoulpi` na
mesma pasta; `cargo install --locked gitpoulpi-cli` coloca-o lá. No Linux, a
compilação precisa dos ficheiros de desenvolvimento do xcb e do xkbcommon
(Debian e Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev
libwayland-dev libvulkan-dev libfontconfig-dev`). Para atualizar, execute
novamente o mesmo comando; o painel de atualizações mostra-o quando sai uma nova
versão.

### Compilar a partir do código-fonte

Precisa também de uma toolchain Rust estável e recente. Depois, a partir de um
clone do repositório:

```
cd desktop
cargo build --release
```

O programa é `desktop/target/release/gitpoulpi-desktop` (`.exe` no Windows).
A partir da raiz do clone, `./build-desktop.sh` (Windows: `build-desktop`) faz o
mesmo e mostra o seu tamanho; `build-desktop-opti` e `build-desktop-custom`
produzem as compilações otimizada e personalizada (consulte
[Compilações personalizadas](custom-builds.md#a-janela-de-ambiente-de-trabalho)).
A primeira compilação constrói o toolkit da interface gráfica e demora vários
minutos. O código do ambiente de trabalho tem o seu próprio workspace do Cargo
em `desktop/`, pelo que não faz parte da compilação da pasta raiz. Um programa
compilado a partir do código-fonte não se atualiza sozinho (consulte
[Atualizações](updates.md)).

## Primeiro arranque

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (ou `--repo PATH`, a forma da UI de terminal) é um repositório ou uma
  pasta dentro de um; sem ele, a pasta atual. O separador que abre segue as
  mesmas regras da UI de terminal (as definições **Separador inicial** de
  [Definições > Geral](settings.md#geral)).
- Uma só janela: arrancar de novo o ambiente de trabalho enquanto uma das suas
  janelas está aberta (a partir de um terminal, de um alias de comando ou de um
  atalho) abre a pasta como separador dessa janela, mostra o separador quando a
  pasta já está aberta, traz a janela para a frente e termina. Um arranque a
  partir de um atalho, ou de uma pasta fora de qualquer repositório, apenas
  traz a janela para a frente. **Reutilizar a janela aberta**
  (Definições > Lançador, [`ui.reuse_window`](desktop-toml.md#ui-em-desktoptoml),
  ativado por predefinição) desativa este comportamento: cada arranque passa a
  abrir uma janela própria.
- `-a`, `--add [PATH]` abre PATH (predefinição: a pasta atual) como separador da
  janela aberta mesmo quando **Reutilizar a janela aberta** está desativado;
  sem nenhuma janela aberta, arranca uma nessa pasta. `--no-raise` deixa a
  janela onde está, `--new-window` abre uma janela própria uma vez.
- `-s`, `--session NAME` junta-se a outra sessão com nome, tal como `--session`
  na CLI (consulte a [Referência da CLI](cli-reference.md)); com uma das opções
  acima, só é usada uma janela dessa sessão.
- `--theme`, `--lane-theme` e `--lang` substituem o tema, a paleta de cores do
  grafo e o idioma apenas nesta execução. `-h` mostra as opções, `-V` a versão;
  uma opção desconhecida é recusada com a lista.
- `--shortcut install|remove [launcher|desktop|startmenu]` cria ou remove o
  atalho da janela, exatamente como **Definições > Lançador**, e termina sem
  abrir nenhuma janela. Os instaladores usam-no; `launcher` (a predefinição) é
  o menu de aplicações, o menu Iniciar ou Aplicações.
- No macOS, abrir o pacote `GitPoulpi Desktop.app` a partir do Finder ou da
  Dock conta como um arranque a partir de um atalho (`--launcher`).

No Windows, a janela vem para a frente. No Linux, pede ao ambiente gráfico que
a traga para a frente; consoante o ambiente, vem para a frente ou fica apenas
assinalada como a pedir atenção. Só são usadas janelas do ambiente de
trabalho: uma UI de terminal aberta nunca recebe o separador.

A janela de ambiente de trabalho não precisa de nenhum outro programa do
GitPoulpi: ela própria arranca o processo em segundo plano da sessão quando
nenhum está em execução. O ambiente de trabalho e a UI de terminal são dois
programas separados, cada um com os seus próprios processos em segundo plano,
pelo que nenhum encontra, traz para a frente ou termina o outro, mesmo quando
ambos vêm da mesma instalação ou da mesma cópia do código-fonte. Uma CLI
`gitpoulpi` ou um agente de IA arrancado a partir da janela de ambiente de
trabalho (um terminal ou um agente que ela abre) junta-se à sessão do ambiente
de trabalho, pelo que o que o agente faz aparece na janela; arrancados noutro
sítio, trabalham com as sessões da UI de terminal.

## A entrada do lançador

**Definições > Lançador** funciona como na UI de terminal (consulte
[Definições](settings.md#lançador)), com uma diferença: os atalhos criados a
partir da janela de ambiente de trabalho arrancam a janela de ambiente de
trabalho. **Lançador: criar atalho** e **Lançador: criar atalho do ambiente de
trabalho** escrevem a entrada própria do programa de ambiente de trabalho,
chamada `GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` para um programa
compilado a partir de um clone do código-fonte, seguido de um número quando
outra instalação já tem esse nome; a linha **Nome do lançador** de
**Definições > Lançador** muda-lhe o nome), no lançador de aplicações ou no
menu Iniciar e no ambiente de trabalho. A entrada executa
`gitpoulpi-desktop --launcher` diretamente, sem terminal, pelo que **Separador
inicial pelo lançador** se aplica a ela. Os seus ficheiros têm nomes próprios,
pelo que os atalhos da UI de terminal nunca são alterados. No Linux, a entrada
indica a classe da janela (`gitpoulpi-desktop`), pelo que um dock agrupa a
janela sob ela. Tal como a da UI de terminal, a entrada acompanha sozinha, em
cada arranque, um programa movido ou uma nova cor do polvo. O programa de
ambiente de trabalho tem a sua própria cor do polvo: a linha **Cor do polvo**
das suas Definições e a sua janela Acerca de definem-na (`desktop_logo_color`),
e nem a cor da UI de terminal nem a do ambiente de trabalho alteram alguma vez
a outra.

Os aliases de comando, a entrada no PATH e o menu **Abrir no GitPoulpi** do
gestor de ficheiros pertencem à própria instalação e arrancam a UI de terminal,
tal como a partir das Definições da UI de terminal.

## Definições: um ficheiro partilhado, um ficheiro por interface

A janela de ambiente de trabalho abre o mesmo ecrã de Definições que a UI de
terminal (mesmas páginas, nomes, pesquisa e linhas da paleta) e escreve em três
ficheiros da mesma pasta de configuração:

| Ficheiro | Contém | Escrito por |
|---|---|---|
| `config.toml` | Tudo o que é comum: repositórios, contas e integrações, comportamento do git, IA, MCP, atualizações, instalações, ferramentas externas. | As duas interfaces, a CLI. |
| `tui.toml` | As definições de interface da UI de terminal e os seus `[keybindings]`. | Só a UI de terminal. |
| [`desktop.toml`](desktop-toml.md) | As definições de interface da janela de ambiente de trabalho e os seus `[keybindings]`. | Só a janela de ambiente de trabalho. |

Uma definição de interface (idioma, tema, cores do grafo, disposição, colunas,
apresentação de diff e de imagens, datas, atalhos de teclado...) tem, portanto,
**um valor por interface**: mudar o tema na janela de ambiente de trabalho não
muda o da UI de terminal, e vice-versa. A classificação de cada chave é
`KEY_HOME` em `crates/gitpoulpi-config/src/split.rs`.

- **O primeiro arranque usa as predefinições incorporadas.** `desktop.toml` não
  é copiado de `tui.toml`: sem o ficheiro, a janela arranca com o idioma
  **Auto** e o tema **Sistema** (`DesktopUiConfig::default()` em
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, que vai buscar cada
  predefinição partilhada a `UiConfig::default()` em
  `crates/gitpoulpi-config/src/schema/ui.rs`). Uma predefinição difere da UI de
  terminal: **Avatares dos autores**
  ([`ui.avatars`](desktop-toml.md#ui-em-desktoptoml)) é **grafo** (na UI de
  terminal é **desativado**). Um valor explícito no ficheiro prevalece.
- **Terminal (16 colors) fica na UI de terminal.** Esse tema (`terminal`) usa
  apenas as 16 cores do próprio terminal e não é legível numa janela: a janela
  de ambiente de trabalho não o lista, e
  `gitpoulpi config set desktop.ui.theme terminal` recusa-o. Um
  `desktop.toml` ou um `--theme` que ainda o indique recebe o tema
  predefinido **Sistema**; o ficheiro fica como está.
- **As edições feitas noutro sítio aplicam-se em menos de um segundo**: um
  editor de texto, a CLI ou outra janela.
- **A partir da CLI**, as chaves do ambiente de trabalho são
  `desktop.ui.<chave>`: `gitpoulpi config set desktop.ui.theme nord` escreve
  `desktop.toml`, e `gitpoulpi config path` mostra o seu caminho como
  `desktop_file`. A variável `GITPOULPI_DESKTOP_UI_<CHAVE>` substitui uma chave
  durante uma execução, tal como `GITPOULPI_UI_<CHAVE>` para a UI de terminal.
- **Atalhos de teclado**: **Definições > Teclado e rato** edita a tabela
  [`[keybindings]`](desktop-toml.md#keybindings) de `desktop.toml`, com a mesma
  sintaxe e as mesmas regras da UI de terminal (consulte
  [Atalhos de teclado](keybindings.md#reatribuir-atalhos)).
- `GITPOULPI_CONFIG_DIR` aponta a janela para outra pasta de configuração, como
  em qualquer programa do GitPoulpi.

### Definições que só a janela de ambiente de trabalho tem

- **Barra de menus** (Definições > Aspeto): Sempre visível, Ao premir Alt
  (predefinição: oculta até `Alt` ou `F10`) ou Nunca (a paleta de comandos
  continua a chegar a todos os comandos). Chave:
  [`ui.menu_bar`](desktop-toml.md#barra-de-menus-e-zoom).
- **Zoom (%)** (Definições > Aspeto): o zoom de toda a janela, de 50 a 300.
  Chave: [`ui.zoom_percent`](desktop-toml.md#barra-de-menus-e-zoom).
- **Tipos de letra** (Definições > Aspeto): uma família, um tamanho e uma
  espessura para cada uma das partes interface, Log, barra lateral, detalhes e
  código. Chaves: [`ui.font_<area>_*`](desktop-toml.md#tipos-de-letra).
- **Texto em chinês, japonês e coreano**: nestes três idiomas a janela desenha
  os caracteres e a pontuação com um único tipo de letra da região certa, o
  primeiro instalado entre os habituais do sistema (Microsoft YaHei, PingFang
  SC ou Noto Sans CJK SC para o chinês, por exemplo). Um tipo de letra
  escolhido em **Tipos de letra** vem sempre primeiro. Para cada um destes
  idiomas o GitPoulpi propõe também um tipo de letra que o mostra bem: Noto
  Sans SC (8 MB), Noto Sans JP (5 MB) ou Noto Sans KR (5 MB), de
  `raw.githubusercontent.com` (projeto Noto CJK, SIL Open Font License). É
  opcional. Uma faixa sobre o Log propõe-no uma única vez, como recomendação
  quando nenhum tipo de letra adequado está instalado; nada é transferido sem
  um clique, e **Não, obrigado** fica memorizado. **Detalhes...** abre a
  explicação completa nas Definições. Depois de transferido, vem antes dos
  tipos de letra do sistema. Só o GitPoulpi o usa: não é instalado no sistema.
  No Windows e no macOS desenha também as letras latinas da interface, e o
  código mantém os tipos de letra do sistema. **Definições > Aspeto > Tipos de
  letra** e as linhas `Tipos de letra:` da paleta de comandos permitem
  transferir o tipo de letra mais tarde ou removê-lo. O ficheiro é verificado
  antes de ser usado e fica com a sua licença em
  `~/.local/share/gitpoulpi/fonts` (Linux), `%APPDATA%\GitPoulpi\data\fonts`
  (Windows) ou `~/Library/Application Support/GitPoulpi/fonts` (macOS). Num
  computador sem rede, coloque aí o mesmo ficheiro, da [versão Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  com o seu próprio nome (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` ou
  `NotoSansKR-Regular.otf`), e reinicie a janela.
- **Espaçamento das linhas** e **Tamanho dos círculos do grafo** (Definições >
  Log e grafo): o espaço entre duas linhas do Log e o tamanho dos círculos do
  grafo. Chaves:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#aspeto-do-log).
- **Aspeto dos commits de merge** (Definições > Log e grafo): como o grafo
  desenha um commit de merge: Ponto com anel (um ponto pequeno rodeado por um
  anel), Ponto preenchido (predefinição, um ponto preenchido com a cor da sua
  linha, um pouco maior do que os círculos pequenos) ou Avatar (a imagem do
  autor, como nos outros commits, só quando **Avatares dos autores** está em
  graph ou grafo e autor; caso contrário, o ponto preenchido). Os outros commits não seguem esta
  definição: só **Avatares dos autores** decide se mostram a imagem do autor.
  Chave:
  [`ui.log_node_style`](desktop-toml.md#aspeto-do-log).
- **Aspeto dos commits** (Definições > Log e grafo): como o grafo desenha um
  commit sem avatar, ou seja, todos os commits, exceto os de merge, enquanto
  **Avatares dos autores** não está em graph nem em grafo e autor: Anel
  (predefinição, um anel pequeno e oco), Ponto preenchido (um ponto pequeno
  preenchido com a cor da sua linha, com a mesma largura do anel) ou Ponto com
  anel (um ponto pequeno rodeado por um anel). Com **Avatares dos autores** em
  graph ou grafo e autor, os commits mostram antes a imagem do autor; os commits
  de merge seguem **Aspeto dos commits de merge**. Chave:
  [`ui.log_commit_style`](desktop-toml.md#aspeto-do-log).

![Definições > Aspeto na janela de ambiente de trabalho, com as linhas Barra de menus e Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/desktop-settings.png)

A janela também memoriza, em `[ui]` de `desktop.toml`, o que define ao
arrastar: o [tamanho e a posição da janela, se está maximizada e se a barra
lateral Refs e o painel direito estão visíveis e com que largura](desktop-toml.md#janela-e-painéis),
as [larguras das colunas do Log e a coluna de commits ao lado de um diff](desktop-toml.md#colunas-do-log-e-coluna-de-commits).
As larguras das colunas do Log também podem ser guardadas
[por repositório](desktop-toml.md#repospath). Um valor fora do intervalo no
ficheiro é reposto dentro do intervalo. Cada chave, a sua predefinição e o seu
intervalo: [Referência de `desktop.toml`](desktop-toml.md).

### Definições que a janela de ambiente de trabalho não mostra

Estas definições só existem por causa do que um terminal é, pelo que as
Definições do ambiente de trabalho as deixam de fora (`offered_to()` em
`crates/gitpoulpi-app/src/settings/rows.rs`, a partir de
`TERMINAL_ONLY_SETTINGS` em `crates/gitpoulpi-app/src/surface.rs` e das chaves
de `KEY_HOME` exclusivas de `tui.toml`). [Definições](settings.md) marca cada
uma delas como *(só na UI de terminal)*.

| Página | Definições |
|---|---|
| Lançador | Terminal dos atalhos, Reabrir nesse terminal com clique duplo |
| Agentes e MCP | Abrir uma janela para agentes, Comando de abertura (custom) |
| Aspeto | Cursor de texto, Profundidade de cor |
| Log e grafo | Renderizador do grafo, Protocolo de imagem, Redimensionamento das colunas |
| Diff e editor | Largura das anotações do blame, Editor de merge: lado a lado a partir de (colunas) |
| Abrir em | Seguir a pasta do separador ativo |
| Imagens | Sem protocolo de imagem |
| Teclado e rato | Protocolo de teclado do Kitty, Rato ativado, Linhas da roda do rato |

**Redimensionamento das colunas** só escolhe como se agarra o limite de uma
coluna. A janela de ambiente de trabalho também redimensiona arrastando as
colunas do Log, do Radar e da coluna de commits, sempre com a pega **line**.

Como todas as linhas do separador **Geral** de **Teclado e rato** são
definições de terminal, a janela de ambiente de trabalho não lista esse
separador: a página abre diretamente nos **Atalhos de teclado**. O mesmo se
aplica a qualquer separador das Definições sem linhas.

## O que fica na UI de terminal

Alguns comandos só fazem sentido num terminal e não existem na janela de
ambiente de trabalho, nos seus menus nem na sua paleta:

- **Deslocar um painel para os lados** (`Alt+Left` / `Alt+Right` na barra
  lateral Refs, nos detalhes do commit, nos ficheiros alterados e nas
  alterações de trabalho, e **Ver: deslocar o painel para a esquerda/direita**):
  os painéis do ambiente de trabalho encurtam nomes longos com reticências e
  são redimensionados arrastando o divisor.
- **Separador: sair e cd aqui** e **Seguir a pasta do separador ativo**: deixam
  a sua shell na pasta do repositório quando o GitPoulpi termina, e uma janela
  de ambiente de trabalho não tem nenhuma shell à volta. Consulte
  [Seguir a pasta do separador ativo](following-the-tab-folder.md).
- As definições de terminal indicadas acima (profundidade de cor, protocolo de
  teclado, captura do rato, protocolos de imagem e o substituto em texto para
  imagens, forma do cursor de texto, o terminal que o lançador arranca).

Tudo o resto, do stage de linhas individuais ao painel de reescrita do
histórico, o editor de merge, as revisões, o Radar e a ajuda da IA, existe nas
duas.

Uma recusa que propõe ações em vez disso (ver [Ações propostas em vez de
recusas](log-and-history.md#ações-propostas-em-vez-de-recusas)) abre o seu menu
no botão **Push**, como na UI de terminal. *Criar um ramo aqui...* e *Escolher
outro nome...* pedem o nome numa pequena caixa de diálogo.

![O diff de um ficheiro fora do stage, com os botões Stage hunk e Descartar hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/desktop-diff.png)

## Gestos que diferem

As regras do rato de [Rato e gestos](mouse-and-gestures.md) mantêm-se, com
estas diferenças:

- **As listas pendentes das Definições escolhem com um único clique**: um
  clique numa entrada escolhe-a e fecha a lista, também nas listas que têm um
  campo de pesquisa.
- **O ponteiro muda sempre de forma**: não é preciso suporte do terminal (as
  formas de ponteiro da UI de terminal dependem do terminal, consulte
  [Forma do ponteiro do rato](mouse-and-gestures.md#forma-do-ponteiro-do-rato)).
- **Copiar vai diretamente para a área de transferência do sistema**; a
  sequência de área de transferência do terminal (OSC 52) e os seus limites por
  SSH não se aplicam.
- **Os nomes longos são encurtados, não deslocados**: onde a UI de terminal
  desloca um painel para os lados, arraste o divisor do painel para ver mais.
- **A escrita passa pela entrada de texto do sistema**, pelo que as teclas
  mortas e a composição dos métodos de introdução funcionam no editor.
- **`Alt` e `F10`** mostram a barra de menus enquanto está oculta. Um toque em
  `Alt` passa o teclado para a barra: as setas deslocam-se nela, `Down` ou
  `Enter` abre um menu, e `Esc` ou um clique noutro sítio volta a ocultá-la. Com
  a barra de menus em Nunca, não fazem nada.

## Programadores

Como a janela de ambiente de trabalho é compilada, executada e testada está em
[`desktop/README.md`](../../../desktop/README.md); a decisão de design é o
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
