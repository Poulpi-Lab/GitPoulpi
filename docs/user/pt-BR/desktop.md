[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · **Português (Brasil)** · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

O GitPoulpi Desktop é o GitPoulpi na própria janela nativa. Não é um produto
à parte: tem os mesmos recursos, os mesmos nomes, a mesma paleta de comandos e
os mesmos atalhos da interface de terminal, e conversa com o mesmo processo em
segundo plano por sessão, então uma alteração feita pela janela de desktop, pela
interface de terminal, pela CLI ou por um agente de IA (MCP) aparece na hora nas
outras.

Todo o resto desta documentação vale também para a janela desktop. Esta página
lista só o que é específico dela: como obtê-la, onde ficam suas configurações,
as convenções de desktop que ela acrescenta e os poucos recursos do terminal que
ela deixa de fora. Onde um gesto ou uma tela realmente difere, as outras páginas
trazem uma nota curta **Desktop** com um link para cá.

## O que ela acrescenta à interface de terminal

![A janela desktop em um repositório: a barra lateral Refs, o grafo de commits e as alterações de trabalho com o formulário de commit](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-BR/desktop-main.png)

A janela mantém o layout da interface de terminal (abas, barra de ferramentas,
barra lateral Refs, Log, painel da direita, linha de status) e todos os
comandos, e acrescenta as convenções de um aplicativo desktop:

- **Uma barra de menus**: Arquivo, Editar, Exibir, Repositório, Branch, Git,
  Hospedagem, Ferramentas e Ajuda. Cada item é um comando da paleta, com seu
  atalho à direita; os comandos de um grupo ficam em um submenu que se abre ao
  lado. Um item que não pode ser executado agora fica esmaecido, e deixar o
  ponteiro sobre ele mostra o motivo. Por padrão a barra fica oculta até você
  pressionar `Alt` ou `F10`; `Alt` + a letra sublinhada abre um menu
  diretamente. **Configurações > Aparência > Barra de menus** a mantém sempre
  visível, ou nunca a mostra. A coluna de atalhos mostra só combinações de
  teclas: um comando que só se alcança em um lugar (uma tecla da aba de
  gerenciamento, um clique duplo) não mostra nenhuma, e deixar o ponteiro sobre
  ele mostra onde.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` e `Ctrl+0` (também no teclado numérico)
  ajustam o tamanho do texto da janela inteira; o menu Exibir e a paleta têm as
  mesmas linhas. **Configurações > Aparência > Zoom (%)** define o valor de 50 a
  300.
- **O mouse em todo lugar**, com as formas de ponteiro do sistema: uma mão sobre
  os controles, um cursor de texto onde quer que arrastar selecione texto,
  formas de redimensionamento nos divisores e nas bordas das colunas. Nada
  depende do suporte de um terminal.
- **Arrastar e soltar**: refs sobre refs, arquivos entre as listas Unstaged e
  Staged, linhas do plano de rebase e das listas das Configurações, cartões do
  quadro entre colunas. O que você arrasta segue o ponteiro como uma cópia
  esmaecida de si mesmo: a mesma pílula de ref, linha, aba ou cabeçalho de
  coluna.
- **Diálogos móveis e redimensionáveis**: arraste um diálogo pela barra de
  título, redimensione os maiores por qualquer uma das quatro bordas e dos
  quatro cantos, e dê um duplo clique na barra de título para devolver um
  diálogo ao próprio tamanho e lugar. O equivalente pelo teclado é o mesmo da
  interface de terminal (`Ctrl+N` e depois `m`). Veja
  [Mover e redimensionar diálogos](mouse-and-gestures.md#mover-e-redimensionar-diálogos).
- **Seleção de texto** com o mouse no diff, na mensagem do commit nos detalhes
  do commit e no editor, copiada para a área de transferência do sistema com
  `Ctrl+C` (ou `y` no diff).
- **Os botões da janela na barra de título**: minimizar, maximizar e fechar, e
  um botão **Paleta** logo à esquerda de Busca global que abre a paleta de
  comandos (`Ctrl+P`); a linha de abas mantém a lista de abas `…`, mas não tem
  botão `⌘`.
- **Fontes próprias**: as fontes da interface e monoespaçada vêm embutidas no
  programa, então nenhuma Nerd Font nem fonte de emoji é necessária para os
  ícones. Cinco partes da janela (interface, Log, barra lateral, detalhes,
  código) podem ter cada uma a própria família, tamanho e peso.
- **Imagens desenhadas pela janela**: o grafo de commits, os avatares dos
  autores e a visualização de imagens não precisam de nenhum protocolo gráfico
  de terminal.

![A barra de menus mostrada com F10, com o menu Git aberto: cada item com seu atalho, os itens que não podem ser executados agora esmaecidos](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-BR/desktop-menu-bar.png)

O mesmo design centrado no teclado continua: `?` lista todas as teclas,
`Ctrl+P` encontra qualquer comando, `Ctrl+,` abre as Configurações.

![A paleta de comandos filtrada por "stage"](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-BR/desktop-palette.png)

## Como obter

Toda release traz o GitPoulpi Desktop ao lado do produto de terminal, com a
mesma versão: um arquivo de release por sistema (Windows x86_64, Linux x86_64,
macOS em Apple silicon e Intel), um instalador do Windows e um MSI, `install.sh
--product desktop` para Linux e macOS, e o pacote `gitpoulpi-desktop` para
Chocolatey, Scoop, apt e Homebrew (um cask), `GitPoulpi.GitPoulpiDesktop` para
o winget e `gitpoulpi-desktop-bin` no AUR. A tabela e os passos estão em
[Instalação](installation.md#gitpoulpi-desktop). Cada um deles instala a
janela com a própria cópia do programa `gitpoulpi`, ao lado de (nunca por cima
de) uma instalação de terminal, e se atualiza pelo próprio canal, como o
produto de terminal (veja [Atualizações](updates.md)).

Você precisa do mesmo que a interface de terminal (um `git` do sistema 2.34 ou
mais recente, veja [O que você precisa](installation.md#o-que-você-precisa)),
exceto o terminal e a Nerd Font.

### Do crates.io

Com um toolchain Rust estável e recente:

```
cargo install --locked gitpoulpi-desktop
```

Isso compila o programa `gitpoulpi-desktop` na pasta `bin` do Cargo. Ele não
precisa de nada ao lado: a janela inicia o próprio processo em segundo plano. Os
lançadores da interface de terminal nas Configurações procuram o `gitpoulpi` na
mesma pasta; `cargo install --locked gitpoulpi-cli` o coloca lá. No Linux, a
compilação precisa dos arquivos de desenvolvimento do xcb e do xkbcommon (Debian
e Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
libvulkan-dev libfontconfig-dev`). Para atualizar, rode o mesmo comando de novo;
o painel de atualizações mostra esse comando quando sai uma nova versão.

### Compilar a partir do código-fonte

Você também precisa de um toolchain Rust estável e recente. Depois, a partir de
um clone do repositório:

```
cd desktop
cargo build --release
```

O programa é `desktop/target/release/gitpoulpi-desktop` (`.exe` no Windows).
Na raiz do clone, `./build-desktop.sh` (Windows: `build-desktop`) faz o mesmo e
mostra o tamanho dele; `build-desktop-opti` e `build-desktop-custom` geram as
compilações otimizada e personalizada (veja
[Compilações personalizadas](custom-builds.md#a-janela-de-desktop)).
A primeira compilação constrói o toolkit da interface gráfica e leva vários
minutos. O código do desktop tem o próprio workspace do Cargo em `desktop/`,
então não faz parte da compilação da pasta raiz. Um programa compilado a partir
do código-fonte não se atualiza sozinho (veja [Atualizações](updates.md)).

## Primeira execução

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (ou `--repo PATH`, a grafia da interface de terminal) é um repositório
  ou uma pasta dentro de um; sem ele, a pasta atual. Qual aba abre segue as
  mesmas regras da interface de terminal (as configurações **Aba inicial** de
  [Configurações > Geral](settings.md#geral)).
- Uma só janela: iniciar o desktop de novo enquanto uma das janelas dele está
  aberta (de um terminal, de um alias de comando ou de um atalho) abre a pasta
  como aba dessa janela, mostra a aba quando a pasta já está aberta, traz a
  janela para a frente e encerra. Uma execução a partir de um atalho, ou de uma
  pasta fora de qualquer repositório, só traz a janela para a frente.
  **Reutilizar a janela aberta** (Configurações > Lançador,
  [`ui.reuse_window`](desktop-toml.md#ui-no-desktoptoml), ativado por padrão)
  desliga isso: cada execução passa a abrir uma janela própria.
- `-a`, `--add [PATH]` abre PATH (padrão: a pasta atual) como aba da janela
  aberta mesmo quando **Reutilizar a janela aberta** está desativado; sem
  nenhuma janela aberta, inicia uma nessa pasta. `--no-raise` deixa a janela
  onde está, `--new-window` abre uma janela própria uma vez.
- `-s`, `--session NAME` entra em outra sessão nomeada, como `--session` faz na
  CLI (veja a [Referência da CLI](cli-reference.md)); com uma das opções acima,
  só uma janela dessa sessão é usada.
- `--theme`, `--lane-theme` e `--lang` substituem o tema, a paleta de cores do
  grafo e o idioma só nesta execução. `-h` mostra as opções, `-V` a versão; uma
  opção desconhecida é recusada com a lista.
- `--shortcut install|remove [launcher|desktop|startmenu]` cria ou remove o
  atalho da janela, exatamente como **Configurações > Lançador** faz, e encerra
  sem abrir janela. Os instaladores o usam; `launcher` (o padrão) é o menu de
  aplicativos, o menu Iniciar ou Aplicativos.
- No macOS, abrir o pacote `GitPoulpi Desktop.app` pelo Finder ou pelo Dock
  conta como uma inicialização a partir de um atalho (`--launcher`).

No Windows a janela vem para a frente. No Linux ela pede ao ambiente de
desktop que a traga para a frente; conforme o ambiente, ela vem para a frente
ou só é marcada como pedindo atenção. Só janelas do desktop são usadas: uma
interface de terminal aberta nunca recebe a aba.

A janela desktop não precisa de nenhum outro programa do GitPoulpi: ela mesma
inicia o processo em segundo plano da sessão quando nenhum está rodando. O
desktop e a interface de terminal são dois programas separados, cada um com
seus próprios processos em segundo plano, então nenhum encontra, traz para a
frente ou encerra o outro, mesmo quando os dois vêm da mesma instalação ou da
mesma cópia do código-fonte. Uma CLI `gitpoulpi` ou um agente de IA iniciado a
partir da janela desktop (um terminal ou um agente que ela abre) entra na
sessão do desktop, então o que o agente faz aparece na janela; iniciados em
outro lugar, eles trabalham com as sessões da interface de terminal.

## A entrada do lançador

**Configurações > Lançador** funciona como na interface de terminal (veja
[Configurações](settings.md#lançador)), com uma diferença: os atalhos criados
pela janela de desktop abrem a janela de desktop. **Lançador: Criar atalho** e
**Lançador: Criar atalho na área de trabalho** gravam a entrada própria do
programa de desktop, chamada `GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` para
um programa compilado a partir de um clone do código-fonte, com um número depois
quando outra instalação já tem esse nome; a linha **Nome do lançador** de
**Configurações > Lançador** a renomeia), no lançador de aplicativos ou no menu
Iniciar e na Área de Trabalho. A entrada executa `gitpoulpi-desktop --launcher`
diretamente, sem terminal, então **Aba inicial pelo lançador** vale para ela.
Os arquivos dela têm nomes próprios, então os atalhos da interface de terminal
nunca são tocados. No Linux a entrada leva a classe da janela
(`gitpoulpi-desktop`), então um dock agrupa a janela sob ela. Como a da
interface de terminal, a entrada acompanha sozinha um programa movido ou uma
nova cor do polvo, a cada início. O programa de desktop tem a própria cor do
polvo: a linha **Cor do polvo** das Configurações dele e a janela Sobre dele a
definem (`desktop_logo_color`), e nem a cor da interface de terminal nem a do
desktop muda a outra.

Os aliases de comando, a entrada no PATH e o menu **Abrir no GitPoulpi** do
gerenciador de arquivos pertencem à própria instalação e iniciam a interface de
terminal, como acontece a partir das Configurações da interface de terminal.

## Configurações: um arquivo compartilhado, um arquivo por interface

A janela desktop abre a mesma tela de Configurações que a interface de terminal
(mesmas páginas, nomes, busca e linhas da paleta) e grava em três arquivos da
mesma pasta de configuração:

| Arquivo | Contém | Gravado por |
|---|---|---|
| `config.toml` | Tudo o que é comum: repositórios, contas e integrações, comportamento do git, IA, MCP, atualizações, instalações, ferramentas externas. | As duas interfaces, a CLI. |
| `tui.toml` | As configurações de interface da interface de terminal e seus `[keybindings]`. | Só a interface de terminal. |
| [`desktop.toml`](desktop-toml.md) | As configurações de interface da janela desktop e seus `[keybindings]`. | Só a janela desktop. |

Uma configuração de interface (idioma, tema, cores do grafo, layout, colunas,
exibição de diff e de imagens, datas, atalhos de teclado...) tem portanto **um
valor por interface**: mudar o tema na janela desktop não muda o da interface de
terminal, e vice-versa. A classificação de cada chave é `KEY_HOME` em
`crates/gitpoulpi-config/src/split.rs`.

- **A primeira execução usa os valores padrão embutidos.** O `desktop.toml` não
  é copiado do `tui.toml`: sem o arquivo, a janela inicia com o idioma
  **Auto** e o tema **Sistema** (`DesktopUiConfig::default()` em
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, que pega cada valor padrão
  compartilhado de `UiConfig::default()` em
  `crates/gitpoulpi-config/src/schema/ui.rs`). Um valor padrão difere do da
  interface de terminal: **Avatares dos autores**
  ([`ui.avatars`](desktop-toml.md#ui-no-desktoptoml)) é **graph** (na interface
  de terminal fica desativado). Um valor explícito no arquivo prevalece.
- **Terminal (16 colors) fica na interface de terminal.** Esse tema
  (`terminal`) usa apenas as 16 cores do próprio terminal e não é legível em
  uma janela: a janela desktop não o lista, e
  `gitpoulpi config set desktop.ui.theme terminal` o recusa. Um
  `desktop.toml` ou um `--theme` que ainda o nomeia recebe o tema padrão
  **Sistema**; o arquivo fica como está.
- **Edições feitas em outro lugar valem em menos de um segundo**: um editor de
  texto, a CLI ou outra janela.
- **Pela CLI**, as chaves do desktop são `desktop.ui.<chave>`:
  `gitpoulpi config set desktop.ui.theme nord` grava o `desktop.toml`, e
  `gitpoulpi config path` mostra o caminho dele como `desktop_file`. A variável
  `GITPOULPI_DESKTOP_UI_<CHAVE>` substitui uma chave durante uma execução, como
  `GITPOULPI_UI_<CHAVE>` para a interface de terminal.
- **Atalhos de teclado**: **Configurações > Teclado e mouse** edita a tabela
  [`[keybindings]`](desktop-toml.md#keybindings) do `desktop.toml`, com a mesma
  sintaxe e as mesmas regras da interface de terminal (veja
  [Atalhos de teclado](keybindings.md#reatribuindo-atalhos)).
- `GITPOULPI_CONFIG_DIR` aponta a janela para outra pasta de configuração, como
  para qualquer programa do GitPoulpi.

### Configurações que só a janela desktop tem

- **Barra de menus** (Configurações > Aparência): Sempre visível, Ao pressionar
  Alt (padrão: oculta até `Alt` ou `F10`) ou Nunca (a paleta de comandos
  continua alcançando todos os comandos). Chave:
  [`ui.menu_bar`](desktop-toml.md#barra-de-menus-e-zoom).
- **Zoom (%)** (Configurações > Aparência): o zoom da janela inteira, de 50 a
  300. Chave: [`ui.zoom_percent`](desktop-toml.md#barra-de-menus-e-zoom).
- **Fontes** (Configurações > Aparência): uma família, um tamanho e um peso
  para cada uma das partes interface, Log, barra lateral, detalhes e código.
  Chaves: [`ui.font_<area>_*`](desktop-toml.md#fontes).
- **Texto em chinês, japonês e coreano**: nesses três idiomas a janela desenha
  os caracteres e a pontuação com uma única fonte da região certa, a primeira
  instalada entre as habituais do sistema (Microsoft YaHei, PingFang SC ou Noto
  Sans CJK SC para o chinês, por exemplo). Uma fonte escolhida em **Fontes**
  sempre vem primeiro. Para cada um desses idiomas o GitPoulpi também oferece
  uma fonte que o exibe bem: Noto Sans SC (8 MB), Noto Sans JP (5 MB) ou Noto
  Sans KR (5 MB), de `raw.githubusercontent.com` (projeto Noto CJK, SIL Open
  Font License). Ela é opcional. Uma faixa sobre o Log a oferece uma única vez,
  como recomendação quando nenhuma fonte adequada está instalada; nada é
  baixado sem o seu clique, e **Não, obrigado** é lembrado. **Detalhes...**
  abre a explicação completa nas Configurações. Depois de baixada, ela vem
  antes das fontes do sistema. Só o GitPoulpi a usa: ela não é instalada no
  sistema. No Windows e no macOS ela também desenha as letras latinas da
  interface, e o código mantém as fontes do sistema. **Configurações >
  Aparência > Fontes** e as linhas `Fontes:` da paleta de comandos ainda
  permitem baixar a fonte depois ou removê-la. O arquivo é verificado antes do
  uso e fica com sua licença em `~/.local/share/gitpoulpi/fonts` (Linux),
  `%APPDATA%\GitPoulpi\data\fonts` (Windows) ou `~/Library/Application
  Support/GitPoulpi/fonts` (macOS). Em um computador sem rede, coloque ali o
  mesmo arquivo, da [versão Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  com o próprio nome (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` ou
  `NotoSansKR-Regular.otf`), e reinicie a janela.
- **Espaçamento das linhas** e **Tamanho dos círculos do grafo**
  (Configurações > Log e grafo): o espaço entre duas linhas do Log e o tamanho
  dos círculos do grafo. Chaves:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#aparência-do-log).
- **Aparência dos commits de merge** (Configurações > Log e grafo): como o
  grafo desenha um commit de merge: Ponto com anel (um ponto pequeno cercado
  por um anel), Ponto preenchido (padrão, um ponto preenchido com a cor da sua
  linha, um pouco maior que os círculos pequenos) ou Avatar (a imagem do autor,
  como nos outros commits, só quando **Avatares dos autores** está em graph ou grafo e autor;
  senão, o ponto preenchido). Os outros commits não seguem esta configuração:
  só **Avatares dos autores** decide se eles mostram a imagem do autor. Chave:
  [`ui.log_node_style`](desktop-toml.md#aparência-do-log).
- **Aparência dos commits** (Configurações > Log e grafo): como o grafo desenha
  um commit sem avatar, ou seja, todos os commits, menos os de merge, enquanto
  **Avatares dos autores** não está em graph nem em grafo e autor: Anel (padrão,
  um anel pequeno e vazado), Ponto preenchido (um ponto pequeno preenchido com a
  cor da sua linha, da mesma largura do anel) ou Ponto com anel (um ponto
  pequeno cercado por um anel). Com **Avatares dos autores** em graph ou grafo e
  autor, os commits mostram a imagem do autor no lugar; os commits de merge
  seguem **Aparência dos commits de merge**. Chave:
  [`ui.log_commit_style`](desktop-toml.md#aparência-do-log).

![Configurações > Aparência na janela desktop, com as linhas Barra de menus e Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-BR/desktop-settings.png)

A janela também lembra, em `[ui]` do `desktop.toml`, o que você define
arrastando: o [tamanho e a posição da janela, se ela está maximizada e se a
barra lateral Refs e o painel da direita estão visíveis e com que largura](desktop-toml.md#janela-e-painéis),
as [larguras das colunas do Log e a coluna de commits ao lado de um diff](desktop-toml.md#colunas-do-log-e-coluna-de-commits).
As larguras das colunas do Log também podem ser guardadas
[por repositório](desktop-toml.md#repospath). Um valor fora do intervalo no
arquivo é trazido de volta para o intervalo. Cada chave, seu valor padrão e seu
intervalo: [Referência do `desktop.toml`](desktop-toml.md).

### Configurações que a janela desktop não mostra

Essas configurações existem só por causa do que um terminal é, então as
Configurações do desktop as deixam de fora (`offered_to()` em
`crates/gitpoulpi-app/src/settings/rows.rs`, a partir de
`TERMINAL_ONLY_SETTINGS` em `crates/gitpoulpi-app/src/surface.rs` e das chaves
de `KEY_HOME` exclusivas do `tui.toml`). [Configurações](settings.md) marca cada
uma delas como *(só na interface de terminal)*.

| Página | Configurações |
|---|---|
| Lançador | Terminal dos atalhos, Reabrir nesse terminal com clique duplo |
| Agentes e MCP | Abrir uma janela para agentes, Comando de abertura (custom) |
| Aparência | Cursor de texto, Profundidade de cor |
| Log e grafo | Renderizador do grafo, Protocolo de imagem, Redimensionamento das colunas |
| Diff e editor | Largura das anotações do blame, Editor de merge: lado a lado a partir de (colunas) |
| Abrir em | Seguir a pasta da aba ativa |
| Imagens | Sem protocolo de imagem |
| Teclado e mouse | Protocolo de teclado do Kitty, Mouse ativado, Linhas da roda do mouse |

**Redimensionamento das colunas** só escolhe como se pega a borda de uma
coluna. A janela desktop também redimensiona arrastando as colunas do Log, do
Radar e da coluna de commits, sempre com a alça **line**.

Como todas as linhas da aba **Geral** de **Teclado e mouse** são configurações
de terminal, a janela desktop não lista essa aba: a página abre direto nos
**Atalhos de teclado**. O mesmo vale para qualquer aba das Configurações sem
linhas.

## O que fica na interface de terminal

Alguns comandos só fazem sentido em um terminal e não existem na janela
desktop, nos menus dela nem na paleta dela:

- **Rolar um painel para os lados** (`Alt+Left` / `Alt+Right` na barra lateral
  Refs, nos detalhes do commit, nos arquivos alterados e nas alterações de
  trabalho, e **Exibir: rolar o painel para a esquerda/direita**): os painéis do
  desktop encurtam nomes longos com reticências e são redimensionados
  arrastando o divisor.
- **Aba: sair e cd aqui** e **Seguir a pasta da aba ativa**: deixam o seu shell
  na pasta do repositório quando o GitPoulpi fecha, e uma janela desktop não
  tem shell em volta. Veja
  [Seguindo a pasta da aba ativa](following-the-tab-folder.md).
- As configurações de terminal listadas acima (profundidade de cor, protocolo
  de teclado, captura do mouse, protocolos de imagem e o substituto em texto
  para imagens, forma do cursor de texto, o terminal que o lançador abre).

Todo o resto, do stage de linhas individuais ao painel de reescrita do
histórico, o editor de merge, as revisões, o Radar e a ajuda da IA, está nas
duas.

Uma recusa que propõe ações no lugar (veja [Ações propostas em vez de
recusas](log-and-history.md#ações-propostas-em-vez-de-recusas)) abre seu menu no
botão **Push**, como na interface de terminal. *Criar um branch aqui...* e
*Escolher outro nome...* pedem o nome em uma pequena caixa de diálogo.

![O diff de um arquivo fora do stage, com os botões Stage hunk e Descartar hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-BR/desktop-diff.png)

## Gestos que diferem

As regras de mouse de [Mouse e gestos](mouse-and-gestures.md) valem, com estas
diferenças:

- **As listas suspensas das Configurações escolhem com um único clique**: um
  clique em uma entrada a escolhe e fecha a lista, também nas listas que têm um
  campo de busca.
- **O ponteiro sempre muda de forma**: não é preciso suporte do terminal (as
  formas de ponteiro da interface de terminal dependem do terminal, veja
  [Forma do ponteiro do mouse](mouse-and-gestures.md#forma-do-ponteiro-do-mouse)).
- **Copiar vai direto para a área de transferência do sistema**; a sequência de
  área de transferência do terminal (OSC 52) e seus limites via SSH não se
  aplicam.
- **Nomes longos são encurtados, não rolados**: onde a interface de terminal
  rola um painel para os lados, arraste o divisor do painel para ver mais.
- **A digitação passa pela entrada de texto do sistema**, então teclas mortas e
  a composição de métodos de entrada funcionam no editor.
- **`Alt` e `F10`** mostram a barra de menus enquanto ela está oculta. Um toque
  em `Alt` leva o teclado para a barra: as setas se movem nela, `Down` ou
  `Enter` abre um menu, e `Esc` ou um clique em outro lugar a oculta de novo.
  Com a barra de menus em Nunca, eles não fazem nada.

## Desenvolvedores

Como a janela desktop é compilada, executada e testada está em
[`desktop/README.md`](../../../desktop/README.md); a decisão de design é o
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
