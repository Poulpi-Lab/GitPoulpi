[English](../installation.md) · [Čeština](../cs/installation.md) · [Deutsch](../de/installation.md) · [Español](../es/installation.md) · [Français](../fr/installation.md) · [Italiano](../it/installation.md) · [日本語](../ja/installation.md) · [한국어](../ko/installation.md) · [Nederlands](../nl/installation.md) · [Polski](../pl/installation.md) · [Português (Brasil)](../pt-BR/installation.md) · **Português (Portugal)** · [Русский](../ru/installation.md) · [Svenska](../sv/installation.md) · [Türkçe](../tr/installation.md) · [Українська](../uk/installation.md) · [简体中文](../zh-CN/installation.md)

# Instalação

O GitPoulpi é um único programa, `gitpoulpi`. Executado sem subcomando abre a interface de terminal; com um subcomando é a interface de linha de comandos (`--json` para scripts); `gitpoulpi mcp serve` é o servidor MCP para agentes de IA (veja [MCP e agentes](mcp-and-agents.md)). Ao lado dele, o arquivo contém `gitpoulpi-updater`, o pequeno programa separado que atualiza uma instalação (veja [Atualizações](updates.md)).

Por compatibilidade, o arquivo contém ainda três pequenos relays que apenas iniciam o `gitpoulpi`: `gitpoulpi-tui` (abre a interface; será removido numa versão futura), `gitpoulpi-mcp` (inicia o servidor MCP; mantém-se durante toda a linha 1.x, pelo que as configurações de agentes existentes continuam a funcionar) e `gitpoulpi-launch` (o que os atalhos executam para mostrar uma janela do GitPoulpi já aberta, `gitpoulpi launch`; no Windows não tem janela de consola, pelo que um clique nunca faz piscar uma). Tudo é instalado, atualizado e removido em conjunto.

O [GitPoulpi Desktop](desktop.md) é o mesmo GitPoulpi na sua própria janela
nativa, para quem prefere um ambiente de trabalho gráfico. É distribuído nas mesmas
versões, com o mesmo número de versão, pelos mesmos canais: veja
[GitPoulpi Desktop](#gitpoulpi-desktop) abaixo.

## O que precisa

- Um **`git` do sistema** no seu `PATH`. O GitPoulpi usa a libgit2 para a maior
  parte das operações e o seu `git` para as restantes.
  É necessária a versão **2.34 ou mais recente**. No macOS, o `git` das Command Line Tools da Apple funciona, tal como o do Homebrew.
- Um **terminal** com suporte de rato. O kitty, o Ghostty, o WezTerm, o Rio, o iTerm2 e
  os terminais sixel (Windows Terminal, foot, Tabby) desenham o grafo de commits como imagens. Os outros terminais (a consola
  do Windows, o zellij, o screen e a maioria dos restantes) mostram um grafo de carateres. Veja
  [Escolher um terminal](terminals.md) e [Multiplexadores](multiplexers.md).
- Uma **Nerd Font** ou um tipo de letra com emoji, para os ícones da barra de
  ferramentas e da barra lateral.
- Opcional: **`git-lfs`** 3.0 ou posterior, para repositórios Git LFS. Sem ele,
  os ficheiros LFS aparecem como pequenos ficheiros de ponteiro e o GitPoulpi
  diz-lhe porquê. Veja [Git LFS](lfs.md) para saber como o instalar.
- Opcional: um **credential helper** (Git Credential Manager, libsecret, `pass`,
  Keychain), para guardar tokens de alojamento e chaves de API de IA. Veja
  [Integrações de alojamento e de gestores de issues](hosting-integration.md).

## A partir de um arquivo de lançamento

Um arquivo de lançamento é `gitpoulpi-<version>-<target>.zip` (Windows) ou
`.tar.gz` (Linux, macOS), com um ficheiro `.sha256` ao lado. Verifique o arquivo
com o ficheiro `.sha256`, descompacte-o e coloque os executáveis
(`gitpoulpi`, `gitpoulpi-updater` e os relays `gitpoulpi-tui`, `gitpoulpi-mcp` e `gitpoulpi-launch`) numa pasta
do seu `PATH` (mantenha o `gitpoulpi-updater` e o marcador `.gitpoulpi-dist` ao lado deles:
o marcador diz `channel=archive`, para que a compilação se possa atualizar
sozinha, veja [Atualizações](updates.md)). O `INSTALL.txt` dentro do arquivo dá os mesmos passos.

### Verificar uma transferência

Todos os ficheiros de uma versão são assinados com a chave [minisign](https://jedisct1.github.io/minisign/) do projeto, e o GitPoulpi verifica essa assinatura ele próprio antes de instalar uma atualização. Para um ficheiro que transferiu à mão, o `.minisig` ao lado dele é a assinatura. A chave pública (id de chave `B461FFCBF6F6A4F2`) está no repositório como `packaging/minisign.pub`:

```
untrusted comment: minisign public key B461FFCBF6F6A4F2
RWTypPb2y/9htNMSQTZUXq/V/RpK04Y9Ca5ub3SgALrpMbywtSM1UAoL
```

```
minisign -Vm gitpoulpi-<version>-<target>.tar.gz -P RWTypPb2y/9htNMSQTZUXq/V/RpK04Y9Ca5ub3SgALrpMbywtSM1UAoL
```

Leia o comentário de confiança que o comando mostra: tem de ser `file:<nome do ficheiro> version:<a versão que espera>`. Uma assinatura válida mas que indica outro ficheiro ou outra versão não é uma assinatura para o seu.

Quando a versão foi compilada com atestados de proveniência de compilação (a variável `ATTESTATIONS` do repositório), a CLI do GitHub verifica onde um ficheiro foi compilado:

```
gh attestation verify gitpoulpi-<version>-<target>.tar.gz --repo <owner>/gitpoulpi
```

O ficheiro `.sha256` só deteta uma transferência danificada. A assinatura é o que mostra que o ficheiro é do projeto.

## Com um instalador

Cada versão traz também um instalador por SO. Ambos fazem as mesmas escolhas
(atalhos, PATH, um alias de comando como `gp`) chamando o próprio `gitpoulpi`
instalado, o código por trás de Definições > Lançador, pelo que o que o
instalador configura e o que as Definições mostram estão sempre de acordo.

### Windows: `gitpoulpi-<version>-x86_64-pc-windows-msvc-setup.exe`

A primeira caixa de diálogo pergunta para quem é a instalação:

| Escolha | Onde | Direitos de administrador | O que significa para as atualizações |
|---|---|---|---|
| **Só para mim** (predefinição) | `%LOCALAPPDATA%\Programs\GitPoulpi` | nenhum | O GitPoulpi substitui os seus próprios ficheiros: **Atualizar e reiniciar** no [painel de atualizações](updates.md), sem pedido de confirmação. |
| **Para todos os utilizadores** | `Program Files\GitPoulpi` | um pedido na instalação | Cada atualização pede aprovação de administrador (um pedido do Windows), e as sessões do GitPoulpi de outros utilizadores no computador são fechadas primeiro. |

A mesma escolha funciona em modo silencioso: `gitpoulpi-<version>-...-setup.exe /CURRENTUSER` ou `/ALLUSERS`.

Caixas de seleção: atalho no menu Iniciar, atalho no ambiente de trabalho, adicionar ao PATH. Uma página pergunta o **alias de comando**: `gp` por predefinição, o nome que quiser, ou vazio para nenhum (`/ALIAS=nome` ou `/ALIAS=` na linha de comandos). O PowerShell já usa `gp` para `Get-ItemProperty`, por isso escolha outro nome aí ou use `gitpoulpi`.

O instalador copia os executáveis (incluindo o `gitpoulpi-updater`, o pequeno programa que troca os ficheiros durante uma atualização) e o marcador `.gitpoulpi-dist`. O marcador regista como o GitPoulpi foi instalado (`inno-user` ou `inno-machine`), que é o que o painel de atualizações mostra como **Instalado com**. Executar o instalador de novo mantém as suas escolhas (âmbito, atalhos, alias).

Desinstale em Definições do Windows > Aplicações: executa `gitpoulpi uninstall` (alias, entradas do PATH, atalhos) e elimina os ficheiros, incluindo os restos `.old` do atualizador. As suas definições e os seus repositórios ficam.

### Linux e macOS: `install.sh`

```
curl -fsSL https://github.com/Poulpi-Lab/GitPoulpi/releases/latest/download/install.sh | sh
```

Escolhe o arquivo para o seu SO e CPU, verifica o respetivo `.sha256`, instala
(canal `archive`: o GitPoulpi atualiza-se a si próprio no sítio) em `~/.local/opt/gitpoulpi` e liga `gitpoulpi` (que abre a interface de terminal quando executado sem subcomando) e `gitpoulpi-mcp` (o relay) em
`~/.local/bin`. Não precisa de root e nada fora da sua pasta pessoal é tocado.
Sem `--yes`, pergunta pelo alias (predefinição `gp`), pelo PATH e pelos atalhos.

| Opção | Efeito |
|---|---|
| `--prefix DIR` | Instala os ficheiros do programa em `DIR` (absoluto). |
| `--version X.Y.Z` | Instala esta versão em vez da mais recente. |
| `--archive FILE` | Usa um arquivo local; `FILE.sha256` tem de estar ao lado dele (`--no-verify` dispensa-o). Não usa a rede. |
| `--alias NAME` / `--no-alias` | Faz com que `NAME` inicie o GitPoulpi (`gitpoulpi alias create`), ou nenhum. |
| `--no-path` | Não adiciona o GitPoulpi ao PATH das novas shells (caso contrário, `gitpoulpi path add`). |
| `--desktop` | Cria também os atalhos do menu de aplicações e do ambiente de trabalho. |
| `--yes` | Nunca pergunta: aplicam-se as opções e as predefinições (alias `gp`, PATH sim, atalhos não). |
| `--uninstall` | Executa `gitpoulpi uninstall` e depois remove as ligações e a pasta. |

Procurar a versão mais recente exige que o repositório seja público; num
repositório privado, transfira o arquivo num navegador e use `--archive`.

## Com um gestor de pacotes

Cada canal abaixo escreve o mesmo marcador `.gitpoulpi-dist` ao lado dos programas, com o seu próprio nome de canal. O GitPoulpi lê-o para saber quem é dono das atualizações: o gestor de pacotes, pelo que o GitPoulpi nunca troca ficheiros nas suas costas. O painel de atualizações (clique na versão na barra de título) executa então o comando do próprio gestor de pacotes, ou mostra-o para o copiar. Veja [Atualizações](updates.md).

| Canal | Instalar | Notas |
|---|---|---|
| **Chocolatey** (Windows) | `choco install gitpoulpi` | Instala para todos os utilizadores, por isso as atualizações pedem aprovação de administrador. |
| **Scoop** (Windows) | `scoop bucket add gitpoulpi https://github.com/Poulpi-Lab/scoop-gitpoulpi` e depois `scoop install gitpoulpi` | Por utilizador, sem direitos de administrador. |
| **Homebrew** (macOS, Linux) | `brew install Poulpi-Lab/gitpoulpi/gitpoulpi` | O tap é `Poulpi-Lab/homebrew-gitpoulpi`. |
| **apt** (Debian, Ubuntu) | veja [o repositório apt](#apt-debian-e-ubuntu) | Repositório assinado; um `.deb` também vem anexado a cada versão. |
| **MSI** (Windows, gerido) | `msiexec /i gitpoulpi-<version>-x86_64-pc-windows-msvc.msi /qn` | Para administradores: todos os utilizadores, sem atualizações na aplicação. Veja [Distribuição empresarial](enterprise-distribution.md#msi-com-intune-ou-política-de-grupo). |
| **cargo** | `cargo binstall gitpoulpi-cli` | Transfere o arquivo da versão em vez de compilar. |
| **cargo, a partir do crates.io** | `cargo install --locked gitpoulpi-cli` | Compila; precisa de uma toolchain Rust. Instala o `gitpoulpi`, que abre a interface de terminal quando executado sem subcomando e também serve MCP (`gitpoulpi mcp`). |
| **cargo, a partir do código-fonte** | `cargo install --locked --git https://github.com/Poulpi-Lab/GitPoulpi --tag releases/v<version> gitpoulpi-cli` | Compila; precisa de uma toolchain Rust. |
| **Docker** | `docker pull poulpilab/gitpoulpi` | Veja [Executar no Docker](docker.md). |

Os nomes acima são aqueles para onde o processo de lançamento publica (veja [Lançamentos](../../developer/releasing.md)): um canal que ainda não está ativo responde "não encontrado", e o arquivo da versão ou o instalador funcionam sempre.

Aplica-se o tratamento do PATH do próprio gestor de pacotes: o Chocolatey, o Scoop e o Homebrew colocam eles próprios os programas no PATH, e nenhum deles cria o alias `gp` (execute `gitpoulpi alias create gp`, ou Definições > Lançador).

### apt (Debian e Ubuntu)

```
sudo install -d /etc/apt/keyrings
curl -fsSL https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi-archive-keyring.gpg | sudo tee /etc/apt/keyrings/gitpoulpi.gpg >/dev/null
sudo curl -fsSL -o /etc/apt/sources.list.d/gitpoulpi.sources https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi.sources
sudo apt update && sudo apt install gitpoulpi
```

O repositório suporta `amd64` e `arm64` e é assinado com uma chave que pertence ao projeto. Os programas vão para `/usr/lib/gitpoulpi`, com ligações em `/usr/bin`. O pacote depende de `git` e recomenda `git-lfs`. Sem o repositório, instale o `.deb` de uma versão com `sudo apt install ./gitpoulpi_<version>_<arch>.deb`: o GitPoulpi diz-lhe então que transfira você próprio o `.deb` seguinte, porque só oferece comandos `apt` quando encontra o repositório em `/etc/apt/sources.list.d/gitpoulpi.*`.

## GitPoulpi Desktop

Cada versão traz também o GitPoulpi Desktop, a janela nativa, como um pacote próprio chamado
`gitpoulpi-desktop`. É compilado para Windows x86_64, Linux x86_64 e macOS (Apple silicon e Intel);
não há compilação para Linux arm64. O seu arquivo e todos os pacotes contêm a janela (`gitpoulpi-desktop`) e uma
cópia de todos os programas do produto de terminal (`gitpoulpi` e os restantes), que a janela usa para o seu
processo em segundo plano, os seus lançadores e as suas atualizações. Os dois produtos instalam-se lado a lado: cada um tem
a sua própria pasta, entrada de desinstalação e atualizações, e os pacotes do ambiente de trabalho nunca colocam o seu `gitpoulpi` no PATH,
pelo que o de uma instalação de terminal continua a ser o que a sua shell executa. O que precisa é o
[mesmo](#o-que-precisa), exceto o terminal e a Nerd Font.

| Canal | Instalar | Notas |
|---|---|---|
| **Arquivo de lançamento** | `gitpoulpi-desktop-<version>-<target>.zip` (Windows) ou `.tar.gz`, com o respetivo `.sha256` e `.minisig` | Linux: os programas na raiz, a entrada de menu e os ícones em `share/`. macOS: o pacote `GitPoulpi Desktop.app`. O `INSTALL.txt` indica os passos. |
| **Instalador do Windows** | `gitpoulpi-desktop-<version>-x86_64-pc-windows-msvc-setup.exe` | As mesmas escolhas do instalador do terminal (só para mim ou todos os utilizadores, `/CURRENTUSER`, `/ALLUSERS`), um atalho no menu Iniciar por predefinição, atalho no ambiente de trabalho e entrada no PATH opcionais, sem alias. Instala em `GitPoulpi Desktop` dentro de `%LOCALAPPDATA%\Programs` ou de `Program Files`. |
| **MSI** (Windows, gerido) | `msiexec /i gitpoulpi-desktop-<version>-x86_64-pc-windows-msvc.msi /qn` | Todos os utilizadores, uma entrada no menu Iniciar para todos os utilizadores, `ADDTOPATH=1` para acrescentar a pasta ao PATH (desativado por predefinição), as mesmas propriedades de política de atualização do MSI do terminal. |
| **`install.sh`** (Linux, macOS) | `curl -fsSL https://github.com/Poulpi-Lab/GitPoulpi/releases/latest/download/install.sh \| sh -s -- --product desktop` | Linux: `~/.local/opt/gitpoulpi-desktop`, uma ligação `~/.local/bin/gitpoulpi-desktop` e, salvo se recusar, a entrada no menu de aplicações. macOS: `~/Applications/GitPoulpi Desktop.app`. `--product desktop --uninstall` remove-o. |
| **Chocolatey** | `choco install gitpoulpi-desktop` | Executa o instalador do ambiente de trabalho para todos os utilizadores. |
| **winget** | `winget install GitPoulpi.GitPoulpiDesktop` | Executa o instalador do ambiente de trabalho. |
| **Scoop** | `scoop install gitpoulpi/gitpoulpi-desktop` (depois de `scoop bucket add gitpoulpi ...` como acima) | Um atalho no menu Iniciar; só o `gitpoulpi-desktop` recebe um shim. |
| **Homebrew** (macOS) | `brew install --cask Poulpi-Lab/gitpoulpi/gitpoulpi-desktop` | Um cask no mesmo tap. A aplicação não está assinada com um Developer ID: o cask retira-lhe a marca de quarentena. |
| **apt** (Debian, Ubuntu, amd64) | `sudo apt install gitpoulpi-desktop` a partir do [repositório apt](#apt-debian-e-ubuntu) | Programas em `/usr/lib/gitpoulpi-desktop`, uma ligação `/usr/bin/gitpoulpi-desktop`, a entrada de menu e os ícones. Um `.deb` também vem anexado a cada versão. |
| **AUR** (Arch) | `yay -S gitpoulpi-desktop-bin` | A partir do arquivo de lançamento; a mesma estrutura do `.deb`. |
| **cargo, a partir do crates.io** | `cargo install --locked gitpoulpi-desktop` | Compila; precisa de uma toolchain Rust. Instala apenas o `gitpoulpi-desktop`, na pasta `bin` do Cargo; `cargo install --locked gitpoulpi-cli` acrescenta os programas de terminal. Veja [GitPoulpi Desktop](desktop.md#a-partir-do-cratesio). |

Não há imagem Docker do ambiente de trabalho: um contentor não tem ecrã onde desenhar uma janela, e a
[imagem](docker.md) do produto de terminal já cobre aí a CLI e o servidor MCP.

No macOS, um arquivo de lançamento descompactado à mão fica em quarentena como qualquer transferência: da primeira vez, clique com o botão direito
na aplicação e escolha **Abrir**, ou execute `xattr -dr com.apple.quarantine "/Applications/GitPoulpi Desktop.app"`.

O marcador do ambiente de trabalho regista `product=desktop` ao lado do canal, pelo que uma atualização transfere o arquivo
do ambiente de trabalho (ou executa o gestor de pacotes sobre `gitpoulpi-desktop`), nunca o do terminal; veja [Atualizações](updates.md).

## A partir do código-fonte

Precisa de uma toolchain Rust estável recente (<https://rustup.rs>).

```
git clone https://github.com/Poulpi-Lab/GitPoulpi.git
cd GitPoulpi
cargo build --release
```

Os executáveis ficam em `target/release/`. O perfil `release` compila
depressa. Para os executáveis mais pequenos e mais rápidos, use o perfil
`dist`. Demora mais a compilar:

```
cargo build --profile dist
```

Os scripts `build-opti` na raiz do repositório executam esta compilação e mostram os
tamanhos dos executáveis:

```
./build-opti.sh                  # Linux, macOS
build-opti                       # Windows (cmd ou PowerShell)
```

Para compilar apenas os idiomas e as funcionalidades que usa, veja
[Compilações personalizadas](custom-builds.md).

## Criar o seu próprio arquivo de lançamento

```
cargo run -p xtask -- dist
```

Isto compila o perfil `dist` e escreve
`target/dist/gitpoulpi-<version>-<target>.zip` (Windows) ou `.tar.gz` (outros
sistemas). O arquivo contém os executáveis, `INSTALL.txt`, `README.md`,
`LICENSE` e `CHANGELOG.md`. Um ficheiro `.sha256` é escrito ao lado.

A seguir compila o GitPoulpi Desktop (o workspace `desktop/`, mesmo perfil; a primeira compilação demora bastante)
e escreve `target/dist/gitpoulpi-desktop-<version>-<target>.zip` ou `.tar.gz`, com o seu próprio `.sha256`.
`--only terminal` ou `--only desktop` compila apenas um dos dois. No Linux, a janela precisa dos ficheiros de
desenvolvimento do xcb e do xkbcommon (Debian e Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev`).

## Atualizações

A barra de título mostra a versão em execução (`v1.0.0`) entre o nome da aplicação e o caminho do repositório. Quando se conhece uma versão mais recente (ou há uma atualização em curso), um clique nela abre o painel de atualizações com a versão, como o GitPoulpi foi instalado e o que fazer perante a nova versão; caso contrário, um clique abre o separador Notas de versão. `Ctrl+N` e depois `u`, ou **Atualizações: mostrar atualização** na paleta de comandos (`Ctrl+P`), abrem sempre o painel de atualizações, e **Ajuda: notas de versão** abre sempre o registo de alterações.

Uma vez por dia, em segundo plano, o GitPoulpi verifica no sítio onde as suas versões são publicadas (por predefinição o GitHub) se existe uma mais recente (`updates.mode`, [Definições > Sincronização](settings.md#sincronização)). Quando existe, o indicador passa a dizer `v0.2.0 disponível` na cor de destaque.

O que o painel faz depende de como o GitPoulpi foi instalado: um arquivo de lançamento ou o instalador do Windows substitui os seus próprios ficheiros, um gestor de pacotes executa o seu próprio comando, uma instalação gerida ou de contentor diz como as atualizações lhe chegam. Uma compilação feita com `cargo build` nunca se atualiza. A descrição completa, com reverter, `auto` contra `notify` e o que um administrador pode bloquear, está em [Atualizações](updates.md).

## Verificar que funciona

```
gitpoulpi --version
cd path/to/a/git/repository
gitpoulpi
```

`--version` mostra a versão e o commit a partir do qual a compilação foi feita.
Depois siga os [Primeiros passos](getting-started.md).

## Várias instalações lado a lado

Um pacote, um checkout de desenvolvimento, uma compilação com cargo e um arquivo descompactado podem estar todos instalados ao mesmo tempo. Cada um é a sua própria instalação: tem o seu próprio nome de lançador (`GitPoulpi (Chocolatey)`, `GitPoulpi (dev)`, ...), cor do polvo, alias de comando, entrada do menu "Abrir em" e daemons, por isso duas versões correm em paralelo e nunca se apoderam das janelas uma da outra. As definições, os repositórios e os tokens são partilhados. Ninguém fica com o nome de lançador simples `GitPoulpi` até o escolher com **Tornar principal** em Definições > Lançador. As [Definições](settings.md#lançador) listam as outras instalações e têm um botão **Esquecer** para uma que já não existe.

## Desinstalar

`gitpoulpi uninstall` remove os alias de comando (e as respetivas chaves App Paths
no Windows), as entradas do PATH, os atalhos e as entradas do menu do gestor de ficheiros
**só desta instalação**: os das outras ficam, e o `PATH` mantém as pastas delas
e a pasta de alias partilhada enquanto uma delas ainda tiver lá um alias. As
fixações na barra de tarefas e na Dock ficam (o Windows não permite desafixar
a partir de fora) e as suas definições mantêm a entrada desta instalação, por isso reinstalar
na mesma pasta devolve-lhe o aspeto. Depois apaga os ficheiros do programa de uma instalação
a partir de uma versão; essa parte recusa-se a correr numa compilação sem o marcador
`.gitpoulpi-dist` (uma compilação com cargo). Com `--keep-files` deixa os ficheiros do programa
e funciona em qualquer compilação, incluindo um checkout de desenvolvimento. Não está
disponível para os agentes MCP.

| Como instalou | O que remove os lançadores e os alias |
|---|---|
| Instalador do Windows (utilizador ou todos os utilizadores), winget | O desinstalador executa `gitpoulpi uninstall --keep-files` e depois apaga os ficheiros. |
| Chocolatey | O desinstalador automático executa o desinstalador do instalador. |
| Scoop | `scoop uninstall gitpoulpi` executa primeiro `gitpoulpi uninstall --keep-files`. |
| MSI | A remoção executa-o como o utilizador que instalou. Se for removido por outra conta, os lançadores do utilizador ficam e aparecem como órfãos nas Definições das outras instalações (**Esquecer**). |
| apt, AUR, Homebrew, cargo, um checkout de desenvolvimento | Nenhum gancho corre por si: execute `gitpoulpi uninstall --keep-files` antes de remover o pacote. |
| Arquivo, `install.sh --uninstall` | Execute `gitpoulpi uninstall`, ou `install.sh --uninstall`, e depois apague a pasta. |
| GitPoulpi Desktop | O mesmo que o produto de terminal, para cada canal. O seu instalador e `install.sh --product desktop --uninstall` removem também os atalhos da própria janela (`gitpoulpi-desktop --shortcut remove`). |

O GitPoulpi também guarda estes ficheiros:

| O quê | Onde |
|---|---|
| Definições (`config.toml`, `tui.toml` e, para o [GitPoulpi Desktop](desktop.md), `desktop.toml`) e sessões | A pasta de configuração do seu sistema operativo. `GITPOULPI_CONFIG_DIR` altera-a. |
| Estado por repositório | Por predefinição, `gitpoulpi/` dentro da pasta `.git` do repositório (`session.per_repo_state_dir` pode movê-lo para `.gitpoulpi/` na árvore de trabalho ou para a pasta de dados do utilizador). |
| Caches (avatares) | A pasta de cache do seu SO. |
| Tokens e chaves de API | O seu credential helper. **Definições > SSH e credenciais > Esquecer todos os utilizadores e palavras-passe** remove-os. |

Veja a [Referência de configuração](config-reference.md) para os caminhos exatos.
