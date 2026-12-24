[English](../settings.md) · [Čeština](../cs/settings.md) · [Deutsch](../de/settings.md) · [Español](../es/settings.md) · [Français](../fr/settings.md) · [Italiano](../it/settings.md) · [日本語](../ja/settings.md) · [한국어](../ko/settings.md) · [Nederlands](../nl/settings.md) · [Polski](../pl/settings.md) · [Português (Brasil)](../pt-BR/settings.md) · **Português (Portugal)** · [Русский](../ru/settings.md) · [Svenska](../sv/settings.md) · [Türkçe](../tr/settings.md) · [Українська](../uk/settings.md) · [简体中文](../zh-CN/settings.md)

# Definições

Abra as Definições com `Ctrl+,`, `Ctrl+N` e depois `,`, a roda dentada na
barra de título (à esquerda do `×`), ou `Ctrl+P` > *Definições*. O ecrã
das Definições substitui a janela enquanto está aberto. Feche-o com o `✕` no canto
superior direito, com `Esc` ou com `q`. Só pergunta antes quando fechar fizesse
perder alguma coisa (veja [Fechar as Definições](#fechar-as-definições)).

As alterações são guardadas de imediato: as definições de interface (tema, disposição,
colunas, apresentação de diffs e imagens, atalhos...) em `tui.toml`, tudo o resto em
`config.toml`, ambos na sua pasta de configuração ([porquê dois ficheiros](config-reference.md#dois-ficheiros-configtoml-e-tuitoml)). Cada chave, o seu valor predefinido e a sua variável de ambiente são descritos na página do seu ficheiro: [`config.toml`](config-toml.md) ou [`tui.toml`](tui-toml.md). Esta página descreve o ecrã das
Definições.

**Ambiente de trabalho.** O [GitPoulpi Desktop](desktop.md) abre o mesmo ecrã e escreve as suas definições de
interface em [`desktop.toml`](desktop-toml.md) em vez de `tui.toml`, pelo que cada interface mantém o seu
próprio tema, idioma, disposição e atalhos de teclado. Uma linha marcada *(só na UI de terminal)* não é
mostrada lá; uma linha marcada *(só na janela de ambiente de trabalho)* só existe lá.

![O ecrã das Definições: uma caixa de pesquisa e a lista de páginas à esquerda, a página Geral à direita](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings.png)

## Usar o ecrã das Definições

| Para | Faça |
|---|---|
| Passar entre a lista de páginas e as opções | `Tab` / `Shift+Tab`, ou clique. |
| Mover | `j` / `k` ou as setas. |
| Alterar uma opção | `Enter` ou `Space`, ou clique no seu valor. Veja abaixo. |
| Fechar | Clique em `✕`, ou prima `Esc` ou `q`. Enquanto um campo, uma lista pendente ou uma confirmação está aberto, `Esc` fecha apenas isso. |

O que `Enter` ou `Space` faz depende da linha:

- Uma caixa de verificação alterna.
- Uma lista pendente abre. As setas escolhem, `Enter` aceita.
- Um campo de texto ou numérico começa a ser editado. As setas, `Home`, `End`,
  `Backspace` e `Delete` funcionam, e um clique coloca o cursor. `Enter`, `Tab`,
  `Up`, `Down` ou um clique noutro sítio guarda o valor. `Esc` cancela. Um valor
  recusado fica no campo, a vermelho, e a barra de estado dá o motivo.
- Uma linha de botões (**Criar**, **Remover**, **Testar**...) mostra apenas os
  botões que se aplicam agora. `Left` / `Right` escolhem um, `Enter` prime-o, ou
  clique nele. Um botão que apaga alguma coisa pergunta primeiro.

Em todas as páginas os valores começam numa só coluna, de modo que as etiquetas
ficam alinhadas à esquerda e os campos à direita. Um texto ou número é uma faixa
com cor, uma escolha é uma faixa que termina em `▾`, uma caixa de verificação é
`[x]`. Uma etiqueta comprida quebra em vez de ser cortada e, numa janela estreita,
o valor passa para baixo da sua etiqueta.

Uma linha a cinzento diz porque está inativa. Por exemplo, **Intensidade do tom
da linha** fica a cinzento enquanto **Fundo das faixas do grafo** está
**Desativado**.

### Listas

As páginas que editam vários itens do mesmo tipo (Perfis, IA, Fluxo de trabalho,
Abrir em, Imagens) mostram-nos como uma **lista à esquerda e os campos do item
selecionado à direita**. Numa janela estreita, a lista fica por cima dos campos. A
lista tem a mesma forma em todo o lado:

- A marca de uma linha indica o seu estado: `●` o perfil ativo, `★` a entrada
  predefinida, `⚠` um item por acabar (um perfil sem e-mail), com o motivo no sítio
  dos detalhes.
- Por baixo da lista: **+ Adicionar**, **Duplicar**, **Remover**, `↑` e `↓`. Um botão
  que não se aplica agora (`↑` na primeira linha) fica esbatido. **+ Adicionar ▾**
  abre uma lista pendente quando a página oferece predefinições ou tipos.
- **Remover** pergunta primeiro, exceto para um item que acabou de adicionar e não
  editou.
- Arraste uma linha para a mover; uma barra mostra onde vai ficar, e `Esc` cancela o
  arrasto. Um duplo clique passa para os campos do item.

| Tecla | Faz |
|---|---|
| `Up` / `Down`, `Home` / `End`, `PageUp` / `PageDown` | Selecionar um item. |
| `Insert` | Adicionar um item (abre a lista pendente quando há uma). |
| `Ctrl+D` | Duplicar o item. |
| `Delete` | Remover o item, depois de uma confirmação. |
| `Alt+Up` / `Alt+Down` | Mover o item para cima ou para baixo. |
| `Enter` ou `Right` | Ir para os campos do item. |
| `Left` | Voltar à lista de páginas. |
| `Alt+Left` / `Alt+Right` | Alternar entre o separador Geral e o separador da lista (em qualquer ponto da página). |

Cada uma destas páginas tem dois **subseparadores** sob o título, para que uma definição da página nunca seja confundida com uma propriedade do item selecionado: **Geral**, as definições da própria página (o perfil ativo, a entrada predefinida, as instruções que cada ação de IA recebe, o modelo de fluxo...), e um separador com o nome dos itens (**Perfis**, **Perfis (ligações)**, **Entradas**, **Editores**, **Regras**) que contém a lista e os campos do item selecionado. Uma página abre em **Geral**; as definições lembram o separador em que deixou cada página até fechar a aplicação, tal como a posição de deslocamento e a linha selecionada de cada página (e separador). Clique num separador ou prima `Alt+Left` / `Alt+Right`. A pesquisa, as linhas de definições da paleta de comandos e as ligações que dizem «defina nas definições» abrem o separador onde a definição está.
[Teclado e rato](#teclado-e-rato) tem os mesmos dois separadores (**Geral**, **Atalhos de teclado**).

As teclas podem ser reatribuídas em **Teclado e rato** (contexto *preferences*,
veja [Atalhos de teclado](keybindings.md)).

### Editores de várias linhas

As definições que guardam várias linhas (como as pastas do checkout parcial, a descrição do modelo de commit, as branches base da prevenção de conflitos e os hooks do fluxo de trabalho) abrem num pequeno editor com `Enter` ou um clique; `Ctrl+S` mantém o texto e `Esc` descarta-o. O rato funciona aí como em qualquer caixa de texto:

- Um clique coloca o cursor onde clicou.
- Arrastar seleciona o texto; a roda desloca.
- Um duplo clique seleciona a palavra sob o ponteiro.
- `Shift` + clique alarga a seleção do cursor até ao ponteiro.

O teclado oferece o mesmo: `Shift` com as setas seleciona, `Ctrl` com as setas salta de palavra em palavra, `Ctrl+A` seleciona tudo, `Ctrl+C` e `Ctrl+X` copiam e cortam.

### Fechar as Definições

O `✕`, `Esc` e `q` fazem o mesmo. As Definições aplicam cada alteração de imediato,
pelo que na maior parte das vezes limitam-se a fechar. Só perguntam **Fechar as
Definições?** quando alguma coisa se perderia:

- a página **Fluxo de trabalho** tem alterações por guardar;
- o modelo de mensagem de commit tem alterações por guardar;
- um perfil não tem e-mail de autor (os commits que faz não podem ser atribuídos a
  si).

A caixa oferece **Ir para lá** (abre essa página), **Descartar e fechar** ou
**Fechar mesmo assim**, e **Cancelar**. Os pequenos editores dentro das Definições
(um texto de instruções de IA, um hook do fluxo de trabalho, os caminhos do
checkout parcial) têm o seu próprio `✕` e só perguntam **Descartar alterações?**
quando o texto foi editado.

### Janelas flutuantes sobre as Definições

A linha do título mostra o polvo e o nome da aplicação, como a janela principal.
Clique no polvo para abrir o Acerca de.

Algumas janelas flutuantes de toda a janela abrem sobre as Definições e devolvem-nas
como estavam (a página, a posição de deslocamento e quaisquer alterações por guardar
do Workflow ou dos modelos mantêm-se):

- a paleta de comandos (`Ctrl+P`),
- o seletor de tema (`Ctrl+N t`, **Aplicação: mudar tema...**), que pré-visualiza cada
  tema nas próprias Definições; `Esc` repõe o tema anterior,
- os seletores de idioma e de cores do grafo (`Ctrl+N` e depois as mesmas letras da janela principal),
- a pesquisa na área de trabalho (`Ctrl+Alt+F`),
- o Acerca de (`Ctrl+N a`, o polvo, ou **Ajuda: acerca do GitPoulpi**) e a sobreposição de ajuda (`?`).

Feche cada uma com `Esc`, com o seu próprio `✕`, ou com um clique fora dela. Os comandos
que atuam sobre o que as Definições cobrem (um separador, uma branch, um diff...) aparecem
na paleta mas esbatidos, com "feche primeiro as Definições", e os atalhos `Ctrl+N` para eles
mostram essa linha na borda inferior das Definições: feche as Definições e execute-os.

`Ctrl+N` mostra um selo em cada controlo da página: a caixa de pesquisa, a lista de páginas (um só selo, na página atual), os subseparadores, a lista e os respetivos botões, cada campo no ecrã e o ✕ de fechar. Prima o caráter de um selo e acontece o mesmo que com um clique nesse controlo: um campo de texto abre para edição, uma caixa de seleção é assinalada, uma lista pendente abre-se, um botão é acionado. `Esc` cancela. Um campo deslocado para fora do ecrã não tem selo. Enquanto escreve num campo, ou há uma lista pendente, um editor ou a pesquisa aberta, `Ctrl+N` pertence-lhes. Veja [Selos](keybindings.md#selos).

### A caixa de pesquisa

A caixa no topo da lista de páginas pesquisa o nome e a descrição de cada opção
de todas as páginas. Clique nela, ou prima `/` ou `Ctrl+F`, e escreva. Abre-se
uma lista de correspondências. Cada correspondência mostra a opção e a sua
página. `Up` / `Down` escolhem, `Enter` vai para a opção, `Esc` fecha a lista.

![Pesquisar "diff" nas Definições: as opções correspondentes das páginas IA e Diff e editor](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-search.png)

## Definições a partir da paleta de comandos

A maioria das definições pode ser alterada sem abrir este ecrã: escreva `Definições:` ou `Settings:` na paleta de comandos (`Ctrl+P`). As linhas são geradas a partir dos campos das páginas, por isso uma definição nova aparece nos dois sítios.

- Uma caixa de verificação é **Definições: alternar ...**. Alterna logo, e a linha mostra `[x]` ou `[ ]`.
- Uma lista pendente é **Definições: ...**. `Enter` reduz a paleta aos seus valores, com o atual marcado como `atual`; `Enter` num valor escolhe-o.
- Um número ou um texto abre um campo preenchido com o valor atual. Um valor que a página recusaria (não é número, fora do intervalo) é recusado da mesma maneira, e o campo fica aberto.
- Uma definição que precisa da página (uma lista, um combo cujas opções são descobertas na execução) abre as Definições nela.

![A paleta de comandos filtrada por Settings: com uma linha por definição e o seu valor atual à direita](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/palette-settings.png)

Um valor é guardado no seu ficheiro (`tui.toml` ou `config.toml`) e aplicado exatamente como a página faz. As palavras inglesas da chave da definição (`remember tabs`) encontram a linha em qualquer idioma.

## As páginas

A lista de páginas tem dois grupos:

- **Definições**: definições globais.
- **Definições do repositório**: definições do repositório do separador
  ativo. Só aparecem enquanto um repositório está aberto.

### Geral

![A lista Idioma da página Geral: Auto e as dezassete línguas, com um campo de pesquisa](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-language.png)

| Opção | O que faz |
|---|---|
| **Idioma** | O idioma da interface: **Auto** (o idioma do seu sistema, senão inglês), English, Français, Español, Português (Brasil), Português (Portugal), Italiano, Deutsch, 简体中文, 日本語, 한국어, Русский, Українська, Polski, Čeština, Nederlands, Svenska, Türkçe. Aplica-se de imediato, sem reiniciar. Os nomes dos meses e as datas do Log seguem-no. A variável de ambiente `GITPOULPI_LANG` (por exemplo `GITPOULPI_LANG=fr`) tem prioridade sobre esta escolha. A saída da CLI e do MCP continua em inglês. |
| **Traduzir termos do git** | Desligado por predefinição: commit, push, pull, stash, tag e os outros termos do git ficam em inglês em todos os idiomas. Ligado: é usado o vocabulário git do próprio idioma (francês: *Tirer*, *Pousser*, *Remiser*, *Étiquette*). Aplica-se de imediato. |
| **Palavras git em inglês** | Apenas para japonês, coreano e chinês: mostra *stage*, *unstage*, *staged* como palavras inglesas em vez da sua transcrição. Sem efeito enquanto **Traduzir termos do git** está ligado. |
| **Lembrar separadores** | Reabre os separadores da última sessão no arranque. Desativado, um arranque dentro de um repositório abre apenas esse repositório, e um arranque fora de um repositório começa em Início sem nenhum separador de repositório. Precisa de reinício. |
| **Ativar o Radar** | Ativado por predefinição ([`general.radar_enabled`](config-toml.md#general)). Desativado oculta o separador do Radar, os seus comandos da paleta e `Alt+R`, e nada é obtido para ele em segundo plano. Aplica-se de imediato. Ver [o Radar](radar.md#fechar-o-separador-ou-desligar-o-radar). Não aparece numa compilação sem Radar. |
| **Separador inicial dentro de um repositório** | O separador em que um arranque abre quando a pasta de onde parte está dentro de um repositório ([`general.startup_tab_in_repo`](config-toml.md#general)): **Repositório atual** (predefinido, o separador desse repositório, aberto se necessário), **Último separador** (o separador ativo no último encerramento), **Início**, **Radar**. Um repositório indicado com `--repo` abre sempre o próprio separador. **Último separador** passa a Início se **Lembrar separadores** estiver desativado ou não houver nada lembrado; **Radar** passa a Início se o Radar estiver desativado ou fora da compilação. Lido uma vez no arranque; exige reinício. |
| **Separador inicial fora de um repositório** | O separador em que um arranque abre quando a pasta de onde parte não é um repositório (uma pasta de utilizador, por exemplo) ([`general.startup_tab_outside_repo`](config-toml.md#general)): **Início** (predefinido), **Último separador**, **Radar**. **Último separador** passa a Início se **Lembrar separadores** estiver desativado ou não houver nada lembrado; **Radar** passa a Início se o Radar estiver desativado ou fora da compilação. Lido uma vez no arranque; exige reinício. |
| **Separador inicial pelo lançador** | O separador em que um arranque abre quando o GitPoulpi é iniciado pelo atalho do ambiente de trabalho ou do menu Iniciar que ele criou (passam `--launcher`), seja qual for a pasta ([`general.startup_tab_launcher`](config-toml.md#general)): **Último separador** (predefinido), **Início**, **Radar**. Tem prioridade sobre as duas definições acima. **Último separador** passa a Início se **Lembrar separadores** estiver desativado ou não houver nada lembrado; **Radar** passa a Início se o Radar estiver desativado ou fora da compilação. Os atalhos de uma versão antiga recebem a opção no arranque seguinte. Lido uma vez no arranque; exige reinício. No Windows, uma cópia que afixou na barra de tarefas também é reescrita no arranque seguinte, e um arranque sem shell à volta (clique duplo, o próprio exe afixado) conta como arranque pelo lançador. |
| **Agrupar os separadores dos worktrees** | Ativado por predefinição ([`general.group_worktree_tabs`](config-toml.md#general)). Os separadores dos worktrees associados de um repositório ficam logo a seguir ao separador do repositório, e um separador de worktree arrastado para longe volta para lá. Desativado deixa os separadores onde os colocar. Ativar reagrupa os separadores abertos. |
| **Pasta de clonagem predefinida** | Onde o diálogo Clonar começa. Vazio: `%USERPROFILE%\source\repos` no Windows, `~/src` nos restantes. |
| **O diálogo Clonar começa em** | A fonte em que o diálogo Clonar abre ([`repos.clone_start_source`](config-toml.md#repos-session)): **Última usada** (predefinição, a fonte que mostrava quando foi fechado da última vez, ao clonar ou ao cancelar), **Clonar por URL**, ou uma das suas integrações ligadas. Uma fonte que já não esteja disponível recorre a Clonar por URL. Um clone iniciado a partir do Radar mantém a sua própria fonte. |
| **Pasta de navegação predefinida** | Onde Procurar abre. Vazio: a última pasta que usou, senão a sua pasta pessoal. |
| **Local dos dados do repositório** | Onde o GitPoulpi guarda os dados de cada repositório ([`session.per_repo_state_dir`](config-toml.md#repos-session)): **Dentro de .git** (predefinição: nada aparece na sua árvore de trabalho e todos os worktrees o partilham), **Na árvore de trabalho** (uma pasta `.gitpoulpi`; necessária para fazer commit de um `workflow.toml` da equipa) ou **Na minha pasta de dados do utilizador** (fora do repositório). Uma pasta `.gitpoulpi` deixada por uma versão mais antiga é movida para o novo local na primeira vez que for precisa, e removida quando fica vazia; um ficheiro que o git acompanha (um `workflow.toml` com commit feito) nunca é movido nem eliminado e continua legível. |
| **Nome da branch predefinida** | A primeira branch de um repositório que cria com Init. Vazio: o git decide. Não renomeia nenhuma branch existente. |
| **Mostrar de imediato as alterações de refs** | Desligado por predefinição ([`general.optimistic_display`](config-toml.md#general), aplica-se de imediato). Ligado, apagar, mudar o nome, criar ou fazer fast-forward de uma branch, e criar, mover ou apagar tags, mostram o resultado antes de a ação terminar: a pílula desaparece, move-se ou aparece de imediato, desenhada em itálico como pendente até chegar o resultado real. Se a ação falhar, o Log e o painel Refs voltam ao estado real e a barra de estado indica que a alteração mostrada antecipadamente foi revertida. Enquanto uma ref está pendente, outra ação sobre ela (um checkout, um merge, um push dessa tag...) não é enviada: a barra de estado diz que ação espera. |
| **Nível do registo**, **Manter os ficheiros de registo**, **Tamanho máximo de um ficheiro de registo** | O registo da aplicação por trás do Registo de atividade: a linha mais detalhada registada ([`log.level`](config-toml.md#log-o-registo-da-aplicação)), durante quanto tempo se mantêm os ficheiros (um número inteiro e uma unidade, dias, semanas, meses ou anos, na mesma linha: clique no número para o escrever, Cima e Baixo mudam-no, Tab passa à unidade e Enter abre a sua lista; no máximo 10 anos, predefinição 1 semana, [`log.retention_days`](config-toml.md#log-o-registo-da-aplicação) e [`log.retention_unit`](config-toml.md#log-o-registo-da-aplicação)) e o tamanho em que o ficheiro de um dia é rodado (um número e MiB ou GiB, de 1 MiB a 1 GiB, [`log.max_file_mb`](config-toml.md#log-o-registo-da-aplicação) e [`log.max_file_unit`](config-toml.md#log-o-registo-da-aplicação)). |
| **Mostrar a duração das operações**, **Registo alargado** | O separador Operações Git do Registo de atividade: a duração de cada operação ([`log.timings`](config-toml.md#log-o-registo-da-aplicação), ligado por predefinição) e também o trabalho em segundo plano, atualização e auto-fetch ([`log.extended`](config-toml.md#log-o-registo-da-aplicação), desligado por predefinição). Veja [Quando algo falha](troubleshooting.md#o-registo-de-atividade). |
| **Mostrar os tempos do git no registo de atividade** | Cada chamada git que a janela faz, com o backend que a executou (libgit2, git do sistema ou git no WSL), cada processo git com os seus argumentos, a operação a que pertence e quanto demorou, e o tempo entre a resposta de uma ação e o redesenho ([`log.git_timings`](config-toml.md#log-o-registo-da-aplicação), desligado por predefinição, aplica-se de imediato). Serve para comparar backends ou definições na mesma máquina. Veja [Quando algo falha](troubleshooting.md#o-registo-de-atividade). |
| **Desfazer ativado**, **Profundidade do histórico de desfazer**, **Registar alterações feitas fora do GitPoulpi** | O grupo **Histórico de desfazer**. Ativa ou desativa o Desfazer, e define quantas operações guarda (predefinição 100, `0` significa ilimitado). Desativar o Desfazer apaga o histórico de desfazer, após uma confirmação. A última opção regista também o que uma shell ou um agente faz às branches, tags, stashes e a HEAD. Veja [Desfazer e refazer](undo-redo.md). |

O comando da paleta **Aplicação: mudar idioma...** (`Ctrl+N l`) abre a mesma
lista de idiomas. Aí, o idioma realçado é pré-visualizado em direto; `Enter`
mantém-no e `Esc` restaura o anterior.

### Lançador

A página **Lançador** (`gitpoulpi ui show settings launcher`) cria um atalho que inicia o GitPoulpi a
partir do lançador do sistema operativo, no terminal escolhido.

**Esta instalação** (primeiro grupo da página). Cada GitPoulpi de um computador (um checkout de desenvolvimento, um pacote, uma cópia portátil) tem o seu próprio nome de lançador, cor, alias e entrada do menu de pastas, guardados na sua própria tabela `[installation.settings.<id>]` do `config.toml`; alterar uma aqui nunca toca noutra instalação. Nada disto fica no diário (é integração com o sistema; **Remover** é o caminho de volta).

| Linha | O que faz |
|---|---|
| **Instalação** | Só de leitura: o tipo, a pasta e o ambiente desta instalação. Numa página estreita a pasta é cortada ao meio com reticências; a linha de ajuda por baixo tem o texto completo. |
| **Nome do lançador** | O nome dos atalhos desta instalação e da entrada do menu de pastas. Recusado quando outra instalação que ainda existe tem esse nome. Alterá-lo muda o nome dos atalhos que esta instalação já tem (menu Iniciar, ambiente de trabalho, a entrada do lançador de aplicações) e volta a etiquetar no local a sua entrada do menu de pastas; nenhum é criado. A principal chama-se sempre `GitPoulpi`. No [GitPoulpi Desktop](desktop.md#a-entrada-do-lançador), esta linha dá antes nome aos lançadores próprios do programa de ambiente de trabalho (vazio: `GitPoulpi Desktop`). |
| **Incluir a versão no nome do lançador** | Acrescenta `<major>.<minor>` ao nome (`GitPoulpi 1.2`); desativado por predefinição, porque os atalhos são renomeados a cada atualização. |
| **Cor do polvo** | A cor do polvo desta instalação e dos seus atalhos (as mesmas opções da janela Acerca de). No [GitPoulpi Desktop](desktop.md#a-entrada-do-lançador), esta linha é a cor própria do programa de ambiente de trabalho (`desktop_logo_color`); as duas cores nunca se alteram uma à outra. |
| **Tornar principal** | A principal fica com o nome simples `GitPoulpi`, os atalhos antigos e as chaves `ui.*` que as compilações anteriores leem; por predefinição ninguém é a principal. Pergunta primeiro quando outra instalação já o é. A principal anterior mantém os seus lançadores com o seu próprio nome (Windows e Linux).Mudar de papel (tornar-se a principal ou deixar de o ser) muda o nome dos atalhos desta instalação no próprio sítio, pelo que nunca há um momento sem atalho, e move a sua entrada do gestor de ficheiros para o novo nome. |
| **Ambiente** | As instalações do mesmo ambiente partilham janelas, daemons e histórico de anulações; por predefinição é o da própria instalação. Alterá-lo exige reiniciar as janelas abertas desta instalação. |
| **Submenu do menu de pastas** | Agrupa a entrada do menu de pastas num submenu com esse nome; as instalações que indicarem o mesmo nome partilham um. Não disponível no macOS; o Nemo e o Thunar listam sempre a entrada na raiz. |
| **Outra: \<nome\>** | As outras instalações deste computador. Uma cuja pasta já não existe tem um botão **Esquecer** (pergunta primeiro) que remove a sua entrada e os lançadores, alias e entradas do menu de pastas que deixou. |
| **Lançadores antigos** | Enquanto ninguém é a principal, os lançadores que uma compilação antiga criou com o nome simples são listados com **Tornar principal** e **Remover os lançadores antigos** (pergunta primeiro). Uma nota única na linha de estado remete para aqui. |

A paleta tem **Lançador: tornar principal a instalação**, **Lançador: remover lançadores antigos** e **Lançador: esquecer instalações desaparecidas**, e cada linha é uma entrada `Definições:`. As linhas de alias de comando abaixo são as desta instalação (`gpd` / `gpda` são sugeridos para um checkout de desenvolvimento); um alias criado por outra instalação mostra **Usado por \<nome\>** e não pode ser criado aqui.

| Linha | O que faz |
|---|---|
| **Terminal dos atalhos** *(só na UI de terminal)* | [`ui.launch_terminal`](tui-toml.md#ui-em-tuitoml): **Automático**, **Predefinição do sistema** ou um dos terminais encontrados neste computador (a mesma deteção de **Abrir em**). Automático: Windows Terminal no Windows (senão WezTerm, Alacritty, a consola simples), `xdg-terminal-exec` no Linux (Omarchy; senão o primeiro terminal encontrado), Terminal no macOS, a menos que o iTerm2, o Ghostty, o WezTerm ou o kitty estejam instalados. |
| **Reabrir nesse terminal com clique duplo** *(só na UI de terminal)* | Apenas Windows ([`ui.relaunch_in_terminal`](tui-toml.md#ui-em-tuitoml)). Um clique duplo no exe abre a consola predefinida, que desenha mal as imagens: o GitPoulpi reabre-se no terminal escolhido e a primeira janela fecha. Não acontece quando foi iniciado a partir de um terminal. |
| **Mostrar a janela aberta ao clicar** | [`ui.reuse_window`](tui-toml.md#ui-em-tuitoml) (ativado por predefinição). Um clique num atalho do GitPoulpi (`gitpoulpi launch`) mostra a janela de um GitPoulpi que já está aberto, em vez de iniciar outro. Só é iniciado um novo terminal quando não há nenhum aberto, a definição está desativada ou a janela não consegue passar para primeiro plano. Passa para primeiro plano no Windows, no WezTerm e no Hyprland; noutros ambientes de trabalho Linux o clique continua a iniciar uma nova janela. Para abrir outra janela de propósito, mantenha **Shift** premido ao clicar (Windows, também no ícone afixado na barra de tarefas) ou use a ação **Nova janela** da entrada do lançador no Linux (clique com o botão direito no ícone); `gitpoulpi launch --new-window` faz o mesmo a partir de um script. Não é usada no macOS (o Dock já o faz). |
| **Alias de comando** | [`ui.command_alias`](config-toml.md#ui-em-configtoml): uma lista com **Nenhum** e `gp`, ou escreva qualquer nome (letras, dígitos, `-`, `_`, `.`; sem espaços nem separadores de caminho). O botão **Criar**, na própria linha, faz com que esse nome inicie o GitPoulpi (passa a **Remover** quando o alias existe, e remove todos os alias que o GitPoulpi criou). Mostra-se um aviso sob a linha quando o nome já executa outra coisa no seu PATH e, no Windows, quando o PowerShell tem um alias incorporado com esse nome (aí `gp` é `Get-ItemProperty`, e prevalece sobre qualquer ficheiro). Um alias ou uma função da shell não se vê a partir daqui: o oh-my-zsh define o próprio `gp` e este prevalece sobre o nosso. Cada instalação tem o seu próprio nome; só a principal parte do `ui.command_alias` partilhado, e nunca com um nome que outra instalação já use. |
| **Alias de novo separador** | [`ui.command_alias_add`](config-toml.md#ui-em-configtoml): um segundo comando, por exemplo `gpa`, que abre a pasta atual num novo separador do GitPoulpi que já está aberto (`gitpoulpi --add`), em vez de iniciar outro; se nenhum estiver aberto, inicia o GitPoulpi normalmente, e se houver vários pergunta a qual juntar-se. Uma lista com **Nenhum**, `gpa` e o nome do alias seguido de `a`, ou escreva qualquer nome (as mesmas regras acima). O único botão **Criar** cria os dois comandos, **Remover** remove todos os comandos que o GitPoulpi criou; cada um tem a sua linha de estado. No Linux e no macOS é um script de duas linhas, no Windows um `.cmd`. Veja a [referência da CLI](cli-reference.md#adicionar-uma-pasta-à-janela-aberta). |
| **Adicionar o GitPoulpi ao PATH** | Coloca no PATH, para os novos terminais, a pasta de onde o GitPoulpi corre e a pasta do alias. O botão da linha diz **Adicionar** ou **Remover**, e **Remover** retira exatamente o que foi adicionado. As pastas que já estão no PATH ficam como estão (a linha diz então **já está no PATH**). |
| **Linux: Lançador de aplicações** | Grava `~/.local/share/applications/gitpoulpi.desktop` (respeita `XDG_DATA_HOME`) e o ícone em `~/.local/share/icons/hicolor/256x256/apps`. No Omarchy a entrada é a que o `omarchy-tui-install` cria (`xdg-terminal-exec --app-id=TUI.tile -e <exe>`); para os outros terminais, o comando correspondente (`kitty --class gitpoulpi`, `wezterm start --class gitpoulpi --`, `alacritty --class gitpoulpi -e`, `foot --app-id=gitpoulpi`, ...). Cada entrada executa o seu comando através de `gitpoulpi launch --`, que mostra um GitPoulpi que já esteja aberto (veja **Mostrar a janela aberta ao clicar**). |
| **Linux: Ambiente de trabalho** | A mesma entrada na sua pasta do ambiente de trabalho, se existir. |
| **Windows: Menu Iniciar** | `GitPoulpi.lnk` em `%APPDATA%\Microsoft\Windows\Start Menu\Programs`. Uma cópia afixada na barra de tarefas acompanha sozinha as alterações de ícone e de cor; se o ícone continuar antigo, desafixe e afixe novamente (clique com o botão direito na entrada do menu Iniciar e **Afixar à barra de tarefas**). |
| **Windows: Ambiente de trabalho** | `GitPoulpi.lnk` no ambiente de trabalho. |
| **macOS: Pasta Aplicações** | `~/Applications/GitPoulpi.app`, um pequeno pacote que abre o terminal a executar o GitPoulpi. |

Cada linha mostra o seu estado: **não criado**, **criado**, **desatualizado**
(o exe mudou de sítio ou foi escolhido outro terminal; o GitPoulpi volta a gravá-lo sozinho
em menos de um segundo, por isso raramente o verá) ou **existe um ficheiro que não é do
GitPoulpi** (existe um ficheiro com esse nome que não foi criado pelo GitPoulpi, por isso
nunca é alterado). **Remover** elimina apenas ficheiros criados pelo GitPoulpi (têm o
marcador `X-GitPoulpi=1`). O ícone é o polvo na cor do seu logótipo (Acerca de > cor); no
Linux cada cor tem o seu próprio nome de ícone, por isso um lançador que guarda os ícones
em cache mostra a cor nova. Depois de criado, um atalho mantém-se atualizado sozinho:
quando muda a cor, o terminal ou o exe muda de sítio, o GitPoulpi volta a gravar os atalhos
que criou (nunca um que não criou, e sem nunca criar um novo), no arranque e enquanto
corre. Não há botão Atualizar; apenas **Criar** (para um atalho que ainda não existe) e
**Remover**.

**Agrupamento na barra de tarefas e no dock.** O GitPoulpi corre dentro de uma janela de terminal, pelo que a barra de tarefas normalmente o mostra sob o ícone do terminal, sem o ponto de “em execução” sob o ícone afixado do GitPoulpi. Windows: os atalhos levam o AppUserModelID `GitPoulpi.GitPoulpi`, e um GitPoulpi iniciado por um deles dá à janela do seu terminal o mesmo ID e o seu ícone (encontra a janela através do programa de terminal que o executa ou, senão, dando-lhe por instantes um título único, e mantém `GitPoulpi` como título da janela; os passos ficam no registo de atividade como `window grouping: ...`), de modo que a janela fica sob o ícone afixado do GitPoulpi. Mantenha **Shift** premido ao clicar no ícone afixado para abrir uma nova janela em vez de mostrar a que está aberta. Uma janela de terminal com vários separadores move-se como um todo: todos os seus separadores se agrupam sob o ícone do GitPoulpi enquanto o GitPoulpi corre nela. Os atalhos e os itens afixados na barra de tarefas criados antes são reescritos pela mesma sincronização; se um item afixado ainda mostrar o ícone do terminal, desafixe-o e afixe-o de novo. O nome do ficheiro do ícone tem um hash da imagem (`gitpoulpi-<hash>.ico` na pasta GitPoulpi dos dados locais das aplicações), pelo que uma nova cor do logótipo chega também ao botão afixado; os ficheiros antigos são apagados quando já nenhum atalho os usa. Linux: kitty, foot, Alacritty, WezTerm e Ghostty são iniciados com a classe de janela `gitpoulpi` e a entrada `.desktop` indica-a (`StartupWMClass`), pelo que um dock agrupa a janela sob o ícone do lançador; os outros terminais mantêm o seu próprio ícone. macOS: nada a fazer, o Dock agrupa por aplicação.

![Definições > Lançador: o terminal dos atalhos, o build do lançador, os alias de comando e de novo separador, o estado dos alias e a verificação do PATH](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-launcher.png)

#### Alias de comando e PATH, por sistema

| Sistema | Alias | PATH |
|---|---|---|
| Linux, macOS | Uma ligação simbólica `~/.local/bin/<nome>` para `gitpoulpi`. Uma ligação não pode guardar um marcador, por isso conta como nossa quando o seu destino é um ficheiro chamado `gitpoulpi` (ou `gitpoulpi-tui`, o destino antigo, que é reescrito para `gitpoulpi` automaticamente); um ficheiro normal, ou uma ligação para outra coisa, **não é nosso** e nunca é substituído nem removido. | Um bloco entre `# >>> GitPoulpi PATH (X-GitPoulpi=1) >>>` e `# <<< GitPoulpi PATH <<<` em `~/.bashrc` e `~/.zshrc` (os que existirem; `~/.zshrc` no macOS e `~/.bashrc` nos restantes quando nenhum existe), e `~/.config/fish/conf.d/gitpoulpi-path.fish` quando o fish está configurado. Remover apaga o bloco (ou o ficheiro do fish) e mais nada. |
| Windows | `%LOCALAPPDATA%\Programs\GitPoulpi\bin\<nome>.cmd`, um atalho curto com `REM X-GitPoulpi=1` (exporta também `GITPOULPI_CMDCMDLINE`, que permite reconhecer um arranque pela barra de endereço). | O PATH do utilizador em `HKCU\Environment`, escrito através do PowerShell, seguido de uma difusão `WM_SETTINGCHANGE` para que os novos programas o vejam. O valor `GitPoulpiPathAdded` regista o que foi adicionado, e Remover retira apenas isso. |

Os novos terminais veem a alteração do PATH, não os que já estão abertos. Nenhuma das ações fica no registo de desfazer: não há Desfazer para elas, **Remover** é o caminho de volta.

A paleta tem as mesmas ações (**Lançador: criar atalho**, **Lançador: criar atalho do ambiente
de trabalho**, **Lançador: remover atalhos**, **Lançador: criar alias de comando**, **Lançador: remover alias de comando**, **Lançador: adicionar ao PATH**, **Lançador: remover do PATH**), e `gitpoulpi desktop shortcut
status|install|remove [--where launcher|desktop|startmenu]` faz o mesmo a partir de um script.

#### Escrever na barra de endereço do Explorador de Ficheiros (Windows)

Escreva o alias (`gp`) ou `gitpoulpi` na barra de endereço de uma janela do Explorador de Ficheiros e carregue em Enter: o GitPoulpi abre no terminal escolhido em **Terminal dos atalhos**, na pasta que a janela mostra, sem abrir o **Último separador**. Com **Mostrar a janela aberta ao clicar** ativado e um GitPoulpi já aberto, a pasta passa a ser um novo separador dessa janela.

- **`gp` (o alias de comando).** Depois de o alias existir, ao criá-lo regista-se também `gp.exe` em `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths`, a apontar para `gitpoulpi-launch.exe`, e Remover apaga essa chave (só quando é nossa). Quando a pasta do alias está no PATH (**Adicionar o GitPoulpi ao PATH**), o Windows executa primeiro o atalho `.cmd` e uma janela de consola pode piscar por instantes antes de o GitPoulpi aparecer. Um atalho escrito por uma versão antiga é reescrito automaticamente quando as Definições leem o alias.
- **`gitpoulpi`.** Funciona com o **Menu do gestor de ficheiros** instalado: Instalar regista também `gitpoulpi.exe` em App Paths. Sem ele, `gitpoulpi` só é encontrado quando a pasta do GitPoulpi está no PATH, e então a consola pode piscar como acima.

O Explorador de Ficheiros mantém o PATH que tinha quando iniciou sessão no Windows: uma pasta adicionada ao PATH mais tarde só é vista aí depois de terminar sessão e iniciá-la de novo. Até lá, só as entradas de App Paths são encontradas, e um nome que o Windows não encontre é aberto como endereço web no seu navegador.

O Linux e o macOS não têm equivalente: as barras de localização dos seus gestores de ficheiros não executam programas. Use a entrada do **Menu do gestor de ficheiros** ou o alias de comando num terminal.

#### Menu do gestor de ficheiros (Abrir no GitPoulpi)

Por baixo dos atalhos, as linhas do **Menu do gestor de ficheiros** acrescentam **Abrir no GitPoulpi** ao menu de contexto das pastas. Há uma linha de estado por gestor de ficheiros (no Linux, uma por cada gestor encontrado aqui e por cada um que ainda tenha a entrada; uma linha **Detetados** indica o que foi encontrado), e depois os botões **Instalar** e **Remover**. **Instalar** grava a entrada para todos os gestores de ficheiros encontrados; **Remover** pergunta primeiro e depois retira exatamente o que Instalar gravou, quer esse gestor de ficheiros ainda esteja instalado ou não.

A entrada executa `gitpoulpi launch --folder <pasta>` (no Windows, `gitpoulpi-launch.exe --folder`, sem consola), e é esse comando que decide no momento do clique: com **Mostrar a janela aberta ao clicar** ativado e uma janela do GitPoulpi aberta, uma pasta dentro de um repositório passa a ser um novo separador da janela usada mais recentemente, que vem para primeiro plano; caso contrário, o terminal escolhido em **Terminal dos atalhos** inicia o GitPoulpi nessa pasta. Por isso, mudar de terminal nunca deixa uma entrada desatualizada; um exe que mudou de sítio ou uma nova cor do logótipo deixam, e o GitPoulpi reescreve sozinho as suas entradas (sem nunca criar uma), como nos atalhos. A entrada precisa do auxiliar de arranque junto ao GitPoulpi (`gitpoulpi`, ou `gitpoulpi-launch.exe` no Windows); sem ele a linha di-lo e os botões ficam desativados.

| Sistema | O que Instalar grava |
|---|---|
| Windows | Chaves por utilizador, sem administrador: `HKCU\Software\Classes\Directory\shell\GitPoulpi`, `Directory\Background\shell\GitPoulpi` e `Drive\shell\GitPoulpi`, cada uma com uma subchave `command`, para que a entrada apareça numa pasta, no fundo de uma pasta aberta e numa unidade. Cada chave leva um valor `X-GitPoulpi`; uma chave sem ele **não é nossa** e nunca é tocada. Regista também `gitpoulpi.exe` em `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths`, a apontar para `gitpoulpi-launch.exe`. No Windows 11 a entrada está apenas no menu clássico: **Mostrar mais opções**, Shift+F10 ou Shift+clique direito (o novo menu de nível superior só lista aplicações empacotadas). Remover apaga as nossas chaves e depois as chaves-mãe que Instalar criou, só se ficarem vazias. |
| Linux | Só para os gestores de ficheiros encontrados no PATH. GNOME Files e Caja: um script com o nome da entrada em `~/.local/share/nautilus/scripts` ou `~/.config/caja/scripts` (no submenu **Scripts**). Dolphin: `~/.local/share/kio/servicemenus/gitpoulpi-open.desktop`, executável (o KDE Frameworks 6 ignora um menu de serviço de utilizador que não o seja; o KDE Frameworks 5 anterior à 5.85 não é suportado). Nemo: duas ações em `~/.local/share/nemo/actions` (uma pasta selecionada, o fundo). Thunar: uma ação integrada em `~/.config/Thunar/uca.xml`; as suas próprias ações ficam, e Remover devolve o ficheiro byte a byte (ou apaga-o se foi o Instalar a criá-lo). PCManFM e PCManFM-Qt: `~/.local/share/file-manager/actions/gitpoulpi-open.desktop`. O ícone vai para `~/.local/share/icons/hicolor/256x256/apps/gitpoulpi-folder.png` e sai com a última entrada. `XDG_DATA_HOME` e `XDG_CONFIG_HOME` são respeitados. A entrada aparece numa pasta selecionada e, onde o gestor de ficheiros o oferece, no fundo da pasta. |
| macOS | Uma Ação Rápida, `~/Library/Services/Open in GitPoulpi.workflow`: clique com o botão direito numa pasta no Finder e depois em **Ações Rápidas**. Só pastas selecionadas (o Finder não tem menu para o fundo da pasta). Na primeira vez que clicar, o macOS pergunta se o serviço de fluxos de trabalho pode controlar o seu terminal (um pedido de Automatização, por exemplo «WorkflowServiceRunner.xpc quer controlar ...»): permita. Se a entrada não aparecer, ative-a em Definições do Sistema > Teclado > Atalhos de teclado > Serviços. |

Todos os ficheiros e chaves que o GitPoulpi grava levam o marcador `X-GitPoulpi=1` (uma linha `# X-GitPoulpi=1` num script), e Remover apaga apenas os marcados. Estas ações alteram o seu sistema, não um repositório: o Desfazer não as cobre, **Remover** é o caminho de volta. As barras de localização dos gestores de ficheiros não executam programas no Linux e no macOS, por isso não há nada para escrever aí; um terminal tem o alias de comando.

A paleta tem **Lançador: instalar o menu Abrir no GitPoulpi** e **Lançador: remover o menu Abrir no GitPoulpi**, e `gitpoulpi desktop folder-menu status|install|remove` faz o mesmo a partir de um script.

### Sincronização

Como o GitPoulpi mantém um repositório em sintonia com os seus remotos, e o que
faz entretanto com as suas alterações locais.

![A página Sincronização: o intervalo do auto-fetch como número e unidade (minutos) numa só linha, e por baixo as restantes opções](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-quantity.png)

| Opção | O que faz |
|---|---|
| **Intervalo do auto-fetch** | Faz fetch de todos os remotos em segundo plano a este intervalo, um número e uma unidade (minutos ou horas) na mesma linha. Predefinição 5 minutos, máximo 60 minutos (1 hora), `0` desliga. [`general.auto_fetch_interval_minutes`](config-toml.md#general) continua em minutos; [`general.auto_fetch_interval_unit`](config-toml.md#general) só regista como é mostrado. Precisa de reinício. |
| **Fetch ao abrir um separador** | Executa Fetch All em segundo plano quando um separador de repositório abre. Ligado por predefinição. Um repositório que tenha feito fetch nos últimos 60 segundos não volta a fazê-lo. |
| **Auto-prune** | Os fetches removem também as branches de acompanhamento remoto que já não existem no remoto. Ligado por predefinição, por isso uma branch eliminada no servidor (por exemplo no GitLab) sai da secção REMOTE após o próximo fetch. Não é desfazível: uma branch podada volta no fetch seguinte se reaparecer no remoto. |
| **Poda automática de tags** | Os fetches eliminam também as tags locais que o remoto eliminou. Só são afetadas as tags que estiveram no remoto: uma tag que nunca enviou (push) é mantida. Desligado por predefinição, como no git. Precisa de git 2.41 ou posterior. CLI: `gitpoulpi fetch --prune-tags`; chave de configuração [`general.auto_prune_tags`](config-toml.md#general). Consulte [Branches, tags e a barra lateral Refs](log-and-history.md#branches-tags-e-a-barra-lateral-refs). |
| **Manter submódulos atualizados** | Depois de um checkout ou de um pull, atualiza os submódulos para os commits que o repositório regista. Veja [Submódulos](submodules.md). |
| **Eliminar ficheiros ".orig" após o merge** | Depois de um merge terminar, elimina os ficheiros de cópia `*.orig`. Desligado por predefinição. |
| **Auto-stash das alterações locais que bloqueiam uma operação** | O que fazer quando alterações locais bloqueiam uma operação, como um checkout, pull, merge ou rebase: **perguntar** (um diálogo oferece-se para fazer stash das alterações, executar a operação e restaurar o stash), **sempre** (fazê-lo sem perguntar) ou **nunca** (recusar). |
| **Incluir ficheiros não acompanhados no auto-stash** | O stash automático também leva os ficheiros não acompanhados. |

Também nesta página, em **Atualizações**:

| Opção | O que faz |
|---|---|
| **Procurar atualizações** | Uma lista ([`updates.mode`](config-toml.md#updates-procurar-uma-versão-mais-recente)): **Notificar** (predefinição) verifica uma vez por dia em segundo plano e mostra `vX.Y.Z disponível` na barra de título; **Auto** também transfere a atualização em segundo plano quando o GitPoulpi foi instalado a partir de um arquivo de versão (continua a ser você a escolher quando reiniciar); **Desativado** nunca faz um pedido. Aplica-se de imediato. Veja [Atualizações](updates.md). |
| **Canal de atualização** | Uma lista ([`updates.channel`](config-toml.md#updates-procurar-uma-versão-mais-recente)): **Estável** (predefinição) ou **Pré-lançamento** (também versões candidatas). Aplica-se de imediato. |
| **Instalado com** | Só de leitura. Como o GitPoulpi chegou a este computador (um arquivo de lançamento, o instalador para este utilizador ou para todos, Chocolatey, Scoop, Homebrew, apt, um pacote MSI, uma imagem Docker, cargo, ou uma compilação de desenvolvimento). Determina como as atualizações são aplicadas, veja [Atualizações](updates.md). |

Uma linha que o seu administrador definiu na política de atualização para toda a máquina mostra **Definido pelo seu administrador** e não pode ser alterada aqui.

Também nesta página, em **Ligações seguras**:

| Opção | O que faz |
|---|---|
| **Troca de chaves pós-quântica** | Oferece a troca de chaves híbrida pós-quântica X25519MLKEM768 nas ligações seguras do próprio GitPoulpi: alojamento e gestores de issues, fornecedores de IA, avatares, tipos de letra e transferências de atualizações. Ativada por predefinição. Desative se um proxy ou um servidor antigo recusar a ligação. O tráfego do próprio git (incluindo SSH) não é afetado. Uma alteração aplica-se a partir da ligação seguinte. ([`general.post_quantum_tls`](config-toml.md#general)) |

Também nesta página, em **Reescrita do histórico**, os limites de tempo dos scripts externos (ver [Reescrita do histórico](history-rewrite.md)):

| Opção | O que faz |
|---|---|
| **Tempo limite de resposta do script** | Quanto tempo um script externo tem para responder a um commit, um número e uma unidade (milissegundos ou segundos) na mesma linha. Predefinição 5 segundos, de 1 milissegundo a 10 minutos ([`rewrite.script_timeout_ms`](config-toml.md#rewrite-reescrita-do-histórico), [`rewrite.script_timeout_unit`](config-toml.md#rewrite-reescrita-do-histórico)). Num timeout, o processo inteiro é interrompido e a reescrita falha sem nada movido. |
| **Tempo limite do script por passagem** | Quanto tempo pode demorar uma passagem completa de um script externo, um número e uma unidade (segundos, minutos ou horas). Predefinição 1 hora, até 24 horas ([`rewrite.script_total_timeout_s`](config-toml.md#rewrite-reescrita-do-histórico), [`rewrite.script_total_timeout_unit`](config-toml.md#rewrite-reescrita-do-histórico)). |

### Perfis

![A página Perfis](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-profiles.png)

Perfis de identidade de commit: o nome e o e-mail usados nos commits feitos a
partir do GitPoulpi. O separador **Geral** contém a lista pendente **Perfil ativo**; o
separador **Perfis** é uma [lista](#listas) (adicionar, duplicar, remover, reordenar) com os
campos do perfil selecionado. Cada perfil tem um **ID do perfil**, um **Nome do perfil**, um
**Nome do autor** e um **E-mail do autor**. Um perfil sem e-mail mostra `⚠` na
lista. Sem perfil ativo, ou com um perfil com nome ou e-mail em branco, aplicam-se
o `user.name` e o `user.email` do próprio repositório.

Com dois ou mais perfis, a barra de ferramentas mostra uma caixa combinada de
perfil na sua extremidade direita. Define o perfil apenas para o repositório
ativo. Depois de escolher, um diálogo oferece-se para escrever também a
identidade na configuração desse repositório. O comando da paleta é
**Repositório: alterar perfil...**.

Estes perfis não são os perfis de alojamento da página Integrações, nem os
perfis de IA da página IA.

### SSH e credenciais

![A página SSH e credenciais](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-ssh.png)

O SSH usa o `ssh` do seu sistema, pelo que o seu ssh-agent e a sua configuração
ssh continuam a funcionar. O GitPoulpi nunca lê material de chaves.

| Opção | O que faz |
|---|---|
| **Caminho da chave privada** | Quando definido, fetch, pull, push e clone executam o git com `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`, pelo que o ssh oferece apenas essa chave. Vazio: o agente e a sua configuração ssh aplicam-se inalterados. |
| **Caminho da chave pública** | Usado apenas quando o caminho da chave privada está vazio: o ssh escolhe a chave correspondente guardada no ssh-agent (ou uma chave de hardware). |
| **Tipo de chave** | O tipo que **Gerar par de chaves** cria: `ed25519`, `rsa` (4096 bits) ou `ecdsa` (NIST P-256). |
| **Credenciais HTTPS** | Como fetch, pull, push e clone se autenticam por HTTPS: **credential_helper** (o helper do próprio git, a predefinição), **prompt** (ignorar helpers; o git pergunta num terminal) ou **none** (sem credenciais, apenas remotos públicos). |
| **Esquecer todos os utilizadores e palavras-passe** | Remove todos os tokens que o GitPoulpi guardou no seu credential helper. Pede confirmação primeiro. |
| **Gerar par de chaves** | Cria um par de chaves do **Tipo de chave** em `~/.ssh/gitpoulpi_<type>`, sem frase-passe, e regista os seus dois caminhos. Nunca substitui um ficheiro. |

Os caminhos das chaves aplicam-se à transferência seguinte. Um prefixo `~/`
significa a sua pasta pessoal.

Uma definição feita noutro sítio ganha sempre a estes caminhos. A ordem, da
maior prioridade para a menor:

0. Uma chave escolhida para um repositório na sua própria página
   [SSH e credenciais](#específico-do-repositório-ssh-e-credenciais) (o grupo específico do repositório).
1. `GIT_SSH_COMMAND` ou `GIT_SSH` no ambiente em que o GitPoulpi corre.
2. `core.sshCommand` na configuração git do repositório ou na sua configuração
   git global. O item *Chave SSH...* do menu do separador, nas versões
   anteriores, escrevia isto para um repositório; SSH e credenciais oferece-se
   para o mover para o GitPoulpi.
3. Os dois caminhos de chaves desta página.
4. Os valores predefinidos do próprio ssh e o agente.

Uma chave também pode pertencer a uma conta de alojamento; veja
[Alojamento e gestores de issues](hosting-integration.md#chave-ssh-por-perfil).

### Integrações

![A página Integrações: os fornecedores à esquerda e o botão Ligar do GitHub](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-integrations.png)

Liga as suas contas. O grupo **Alojamento** tem GitHub, GitHub Enterprise,
GitLab, GitLab Self-Managed, Azure DevOps, Azure DevOps Server, Bitbucket, Bitbucket Data Center, Gitea, Forgejo e Gerrit. O grupo **Gestores de issues** tem Jira Cloud, Jira Data Center, Trello, Linear, YouTrack, Redmine e Local Markdown. Cada fornecedor tem **Ligar**, um campo de token, os âmbitos de
que o token precisa e uma ligação para a página de tokens do host. Esta página
tem o seu próprio guia: [Alojamento e gestores de issues](hosting-integration.md).

Duas opções ficam por cima dos fornecedores. Prima `Up` no primeiro fornecedor
para lá chegar.

| Opção | O que faz |
|---|---|
| **Atualização de Pull Requests e issues** | Com que frequência as listas da barra lateral e o chip da barra de ferramentas se atualizam, um número e uma unidade (minutos ou horas). Predefinição 5 minutos, até 2 horas, `0` desliga o temporizador ([`general.hosting_refresh_minutes`](config-toml.md#general), [`general.hosting_refresh_unit`](config-toml.md#general)). |
| **Publicar como** | O nome com que as mensagens a um host são publicadas quando o token do repositório é o de um bot (um token de GitHub App), por exemplo `my-app[bot]`; serve também para reconhecer os seus próprios comentários. Vazio: pedido ao host, senão aprendido com a primeira mensagem publicada. Um repositório pode substituí-lo em Definições > Definições do repositório > SSH e credenciais > Host ([`general.hosting_post_as`](config-toml.md#general)). |
| **Terminologia de pedido de revisão** | A palavra usada para as revisões alojadas: **Auto (por host)**, **Pull Request** ou **Merge Request**. |
| **Ocultar o chip do pull request quando está fechado ou com merge feito** | Ativado por predefinição ([`ui.hide_finished_pr_chip`](tui-toml.md#ui-em-tuitoml); no GitLab diz "merge request"). O chip da barra de ferramentas mostra o pedido mais recente da branch em checkout; quando esse pedido é fechado ou o merge é feito, fica oculto e aparece em seu lugar o chip esbatido **+ PR** (iniciar um novo pedido), como se a branch não tivesse nenhum. Desativado, o chip mostra sempre o pedido mais recente, seja qual for o estado. Aplica-se de imediato. |

### IA

![A página IA: Ativar IA, instruções globais e os blocos por ação](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-ai.png)

No separador **Geral**: o interruptor que liga a IA, o perfil predefinido, as instruções
que todas as ações recebem, e um perfil e instruções para cada ação. O separador
**Perfis (ligações)** é uma [lista](#listas) dos perfis de IA com uma tabela em linha
para as variáveis de ambiente de um perfil. O bloco *Revisão de código* do separador Geral
contém também as predefinições do [contexto da revisão](ai.md#contexto-da-revisão): **Executar o agente no repositório**
(*Definição do perfil*, *Sim*, *Não*), **Incluir CLAUDE.md**, **Incluir AGENTS.md** e **Ficheiro extra** (um caminho ou uma
ligação; vazio não junta nenhum, com um botão **Procurar...** por baixo que abre um seletor de ficheiros; `Enter` no botão
é a sua forma de teclado). Esta página tem o seu próprio guia: [Assistência de IA](ai.md).

O bloco **Respostas num host** guarda o que redige comentários, respostas e descrições de issues: o seu perfil e as
instruções, o **Prompt base** (vazio usa o incorporado) e um grupo **Acesso ao repositório**: **Deixar a IA ler o
repositório por omissão** (desligado: a escolha em cada caixa de texto começa desmarcada), **Manter a sessão do agente
entre respostas** e **Manter um contexto do repositório durante (minutos)**. Os limites de bytes **Maior conversa a enviar
para uma resposta**, **Maior ficheiro do repositório para uma resposta**, **Maior mapa do repositório para uma resposta**,
**Máximo de resultados de pesquisa por termo numa resposta** e **Máximo de termos de pesquisa numa resposta** estão com os
outros limites de entrada. Veja [Ajuda de escrita num host](ai.md#ajuda-de-escrita-num-host).

Por baixo dos blocos por ação, o grupo **Privacidade**:

| Opção | O que faz |
|---|---|
| **Ocultar segredos antes de enviar** | Ativado (predefinição): os tokens, chaves privadas e palavras-passe encontrados num pedido são substituídos por `[REDACTED:<regra>]` antes de ele sair. Desativado: uma linha vermelha diz que os segredos são enviados tal como estão. |
| **Excluir ficheiros sensíveis** | Ativado (predefinição): as alterações de ficheiros `.env`, chaves privadas e certificados (`[privacy] sensitive_patterns`) nunca fazem parte de um pedido. Desativado: uma linha vermelha diz que são enviadas quando fazem parte de um. |
| **Mostrar o que é enviado antes de...** | Um interruptor por ação (mensagem de commit, explicar, mensagem de stash, descrição de pull request, compositor de commits, resolução de conflitos, revisão de código, dividir commit): mostra o pedido no diálogo **O que é enviado** antes de ele sair. A caixa *Não mostrar de novo* do diálogo desativa um. As ações de reescrita do histórico mostram o seu próprio diálogo. |
| **Mostrar tudo de novo** | Aparece enquanto um interruptor estiver desativado; volta a ativá-los todos. |

Veja [IA > Privacidade](ai.md#privacidade).

### Agentes e MCP

O que os agentes de IA podem fazer nesta janela, se o servidor MCP pode
funcionar e como o seu endpoint HTTP é protegido. As linhas MCP só aparecem em compilações que incluem o
servidor; veja [MCP e agentes](mcp-and-agents.md).

| Opção | O que faz |
|---|---|
| **Servidor MCP** | Ativado (predefinição): um agente pode iniciar o servidor (`gitpoulpi mcp serve`). Desativado: recusa-se a arrancar. Guardado em [`mcp.enabled`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer). Uma alteração aplica-se da próxima vez que um agente iniciar o servidor; um servidor já em execução mantém as suas definições. |
| **Porta do servidor MCP** | A porta em que `--http` escuta quando nenhum endereço é indicado, de 1 a 65535 (predefinição 8808). Guardada na porta de [`mcp.bind`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer); a parte do host é mantida (`127.0.0.1` quando vazia). Aplica-se da próxima vez que um agente iniciar o servidor. Uma instalação com o seu próprio endereço MCP edita esse. |
| **Sugerir uma porta livre** | Procura uma porta livre no mesmo endereço de host e guarda-a como o endereço MCP desta instalação ([`mcp.bind`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer) para a instalação principal sem substituição). Há um servidor HTTP MCP por porta: uma segunda instalação numa porta já em uso recusa-se a arrancar, por isso use isto para escolher outra. Também na paleta como *MCP: sugerir uma porta livre*. |
| **Permitir que agentes de IA controlem a vista** | Deixa os agentes mostrar-lhe um commit, um ficheiro ou um aviso nesta janela (`ui show`). Desligado: nenhum agente chega à janela. |
| **Deixar agentes de IA proporem alterações para eu confirmar** | Deixa os agentes abrir diálogos de Reword, commit, branch ou tag já preenchidos, que o utilizador confirma. Desligado por predefinição. Veja [MCP e agentes](mcp-and-agents.md#permissões). |
| **Abrir uma janela para agentes**, **Comando de abertura (custom)** *(só na UI de terminal)* | Se um agente pode abrir uma janela do GitPoulpi quando nenhuma está aberta, e com que terminal ou multiplexador. Desligado por predefinição. |
| **Autenticação HTTP** | Ativado (predefinição): o endpoint HTTP do MCP só responde a um pedido que traga o token de acesso. Desativado mostra um aviso vermelho: qualquer programa que alcance o endpoint pode executar todas as ferramentas que as definições do MCP permitem, e `--allow-remote` é recusado. Guardado como [`mcp.http_auth`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer). |
| **Token de acesso** | O token, mascarado. O valor mascarado é um botão: `Enter` (ou um clique) mostra-o por inteiro na linha de baixo e volta a ocultá-lo. **Copiar** põe-no na área de transferência sem o repetir na barra de estado, **Renovar** substitui-o após uma confirmação (os clientes que tenham o token antigo são recusados de imediato, sem reiniciar o servidor), **Criar** faz o primeiro. `Left` / `Right` movem entre os botões e `Enter` prime um. O mesmo token é `gitpoulpi mcp token`. |
| **TLS** | **Desativado** (predefinição), **Autoassinado** (o servidor cria um certificado uma só vez e mostra a sua impressão digital) ou **Ficheiros** (o seu certificado e chave). O servidor termina o TLS ele próprio. Guardado como [`mcp.tls`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer); aplica-se da próxima vez que o servidor arrancar. |
| **Caminho do certificado**, **Caminho da chave** | Os ficheiros PEM usados com **Ficheiros** ([`mcp.tls_cert`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer), [`mcp.tls_key`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer)). |
| **Impressão digital do certificado** | Só de leitura: a impressão digital SHA-256 do certificado que o endpoint apresenta, para os clientes verificarem. |
| **Atrás de um túnel ou proxy inverso** | A sua garantia de que um túnel ou proxy à frente do endpoint cifra o tráfego, o que deixa `--allow-remote` funcionar sem TLS. O servidor não o consegue verificar, por isso mostra um aviso vermelho enquanto estiver ativo. Guardado como [`mcp.behind_proxy`](config-toml.md#mcp-o-que-os-agentes-de-ia-podem-fazer). Veja [MCP e agentes](mcp-and-agents.md#aceder-ao-endpoint-a-partir-de-outra-máquina). |

### Aspeto

![A página Aspeto deslocada para baixo: fontes e avatar alternativo, cor dos campos, profundidade de cor, cursor de texto e o início das cores do grafo (os formatos de data vêm a seguir)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-ui.png)

![A lista Tema aberta em Aspeto com Claro realçado: todo o ecrã das Definições já se repinta nesse tema](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-appearance-theme.png)

| Opção | O que faz |
|---|---|
| **Tema** | **Sistema (segue o terminal)**, um tema incluído, ou um dos seus próprios ficheiros de tema. O tema realçado é pré-visualizado em direto: `Enter` mantém-no, `Esc` restaura o anterior. A faixa **Cores** por baixo da linha mostra as cores em vigor. Veja [Temas](themes.md). |
| **Avatares dos autores** | **desativado** (predefinição, sem rede), **grafo** (no ponto do commit), **autor** (na coluna Autor) ou **grafo e autor** (nos dois sítios). Na janela de ambiente de trabalho, a predefinição é **grafo** ([`ui.avatars`](desktop-toml.md#ui-em-desktoptoml) em `desktop.toml`). Quando ligado, é enviado ao Gravatar e ao seu fornecedor de alojamento um hash do e-mail de cada autor. |
| **Fontes de avatar**, **Avatar alternativo** | Onde as imagens são procuradas, e por que ordem. Para autores sem imagem: **identicon** (um padrão gerado) ou **iniciais**. |
| **Mostrar o avatar na dica do autor** | Desativado por predefinição: passar o rato sobre um autor no Log mostra o nome e o e-mail. Ativado: também a imagem do autor (o avatar alternativo num terminal sem imagens). Requer os **Avatares dos autores**. |
| **Cor dos campos**, **Cor personalizada dos campos** | O fundo dos campos de texto: **Seguir o tema** (predefinição), uma cor escura fixa, ou o seu próprio `#rrggbb`. |
| **Cursor de texto** *(só na UI de terminal)* | [`ui.text_cursor`](tui-toml.md#ui-em-tuitoml): **terminal** (predefinição) põe o cursor do próprio terminal na posição do cursor de texto do campo em foco, como uma barra (aplicam-se as definições de cursor do seu terminal, e a janela de candidatos de um método de entrada abre nessa posição); **drawn** desenha o cursor próprio do GitPoulpi e mantém o cursor do terminal oculto. Aplica-se de imediato. Paleta: `Definições: Cursor de texto...`. |
| **Profundidade de cor** *(só na UI de terminal)* | **auto** (predefinição), **truecolor**, **256** ou **16**. Veja [Temas](themes.md). |
| **Tema de cores do grafo** | **Seguir o tema** (predefinição: as cores de faixa do próprio tema) ou qualquer paleta de faixas, incluindo os seus próprios ficheiros de tema (depois das predefinições). Cada paleta mostra algumas das suas cores; um nome configurado que já não existe é marcado *não encontrado* e o grafo usa as faixas do tema. Aplica-se quando as Definições se fecham. O comando da paleta **Aplicação: mudar tema de cores do grafo...** (`Ctrl+N Shift+T`) pré-visualiza cada paleta em direto. |
| **Fundo das faixas do grafo** | **Desativado** (transparente) ou **Tom da linha**: uma banda ténue da cor da faixa por trás da coluna do grafo, com uma barra fina na sua margem. |
| **Intensidade do tom da linha** | Quão esbatida fica a banda do Tom da linha: **Forte**, **Média** (predefinição) ou **Subtil**. A barra da margem mantém a sua cor total. |
| **Posição da barra de ferramentas** | [`ui.toolbar_position`](tui-toml.md#ui-em-tuitoml): Onde fica a barra de ferramentas: Topo, Fundo (predefinição), Esquerda ou Direita. Esquerda e Direita formam uma coluna junto aos painéis; uma janela com menos de 80 colunas desenha-a no fundo. Aplica-se de imediato. |
| **Memorizar posição e tamanho das janelas** | [`ui.dialog_geometry`](tui-toml.md#ui-em-tuitoml): **Nesta sessão** (predefinição), **Guardado em disco** ou **Nunca**: se uma janela que moveu ou redimensionou mantém o seu lugar. Uma única definição para todas as janelas; cada janela memoriza o seu próprio lugar e tamanho. Aplica-se de imediato. |
| **Alinhamento dos botões da barra de ferramentas** | [`ui.toolbar_align`](tui-toml.md#ui-em-tuitoml): Onde ficam os botões ao longo da barra: Início (predefinição), Centro ou Fim. O início é a esquerda de uma linha e o topo de uma coluna; o fim é a direita e o fundo. Aplica-se de imediato. |
| **Fixar o botão de pull request no fim** | [`ui.toolbar_pr_pinned`](tui-toml.md#ui-em-tuitoml) (no GitLab diz “merge request”): Ativado (predefinição), o botão de pull request fica na extremidade da barra de ferramentas (à direita, ou no fundo numa coluna), seja qual for o alinhamento. Desativado, segue os outros botões e alinha com eles. Aplica-se de imediato. |
| **Posição da barra de estado** | [`ui.statusbar_position`](tui-toml.md#ui-em-tuitoml): Onde fica a barra de estado (branch, contagens, mensagens, atalhos): Topo, acima dos separadores de repositório, ou Fundo (predefinição). O separador Início mantém a sua própria barra de estado no fundo. Aplica-se de imediato. |
| **Posição da barra de separadores** | [`ui.tabs_position`](tui-toml.md#ui-em-tuitoml): Onde ficam os separadores de repositório: Topo (predefinição), Fundo ou Esquerda, uma lista com um separador por linha na margem esquerda da janela. Uma janela com menos de 80 colunas desenha-os no topo. Junto a uma barra de ferramentas em coluna, os separadores ficam por fora. Aplica-se de imediato. |
| **Barra de menus** *(só na janela de ambiente de trabalho)* | [`ui.menu_bar`](desktop-toml.md#barra-de-menus-e-zoom) em `desktop.toml`: **Sempre visível**, **Ao premir Alt** (predefinição: oculta até premir `Alt` ou `F10`) ou **Nunca** (nunca aparece: a paleta de comandos continua a chegar a todos os comandos). Aplica-se de imediato. Veja [GitPoulpi Desktop](desktop.md). |
| **Zoom (%)** *(só na janela de ambiente de trabalho)* | [`ui.zoom_percent`](desktop-toml.md#barra-de-menus-e-zoom) em `desktop.toml`: o zoom de toda a janela, de 50 a 300 (predefinição 100). `Ctrl+Plus`, `Ctrl+Minus` e `Ctrl+0` também o alteram. Aplica-se de imediato. |
| **Tipos de letra** *(só na janela de ambiente de trabalho)* | Uma família, um tamanho e um peso para cada parte da janela: a interface, o Log, a barra lateral, os detalhes e o código ([`ui.font_<area>_*`](desktop-toml.md#tipos-de-letra) em `desktop.toml`). Aplica-se de imediato. |
| **Localidade de data/hora** | **sistema** (predefinição): nomes dos meses e dos dias da semana no idioma da interface. **english**: sempre nomes em inglês. |
| **Formato de data**, **Formato de data/hora**, **Formato de data detalhado** | Os padrões de data da coluna de data do Histórico do ficheiro e do Blame, da coluna Data do Log, e dos detalhes do commit. Cada um mostra uma pré-visualização em direto. Veja a [Referência de configuração](tui-toml.md#ui-em-tuitoml) para os tokens. |

![A lista Tema de cores do grafo: Seguir o tema, depois todas as paletas de faixas com algumas das suas cores](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-log-graph-lanes.png)

O tema e as cores do grafo (o Tema, o tema de cores do grafo, a colorização e o fundo das faixas, a intensidade da cor das linhas) pertencem a cada instalação: com várias instalações a partilhar um `config.toml`, alterá-los numa nunca altera as outras. Só a instalação principal escreve também as chaves `ui.*` partilhadas, em `tui.toml`; as outras guardam as suas na sua própria entrada de `config.toml`.

### Teclado e rato

![A página Teclado e rato: cada ação por contexto com as suas teclas, uma caixa de pesquisa e filtros](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-keyboard.png)

**Definições > Teclado e rato** tem dois separadores (clique, ou `Alt+Left` / `Alt+Right`).
**Geral** contém o protocolo de teclado e as definições do rato; **Atalhos de teclado**
lista todos os atalhos por contexto, com uma caixa de pesquisa (`/`) e filtros. Numa linha:

| Tecla | Ação |
|---|---|
| `Enter` ou clique duplo | Captura uma nova tecla. Os conflitos e avisos do terminal aparecem enquanto a prime. |
| `a` | Adiciona uma tecla alternativa. |
| `u` | Retira a tecla da ação. |
| `r` | Repõe a linha na sua predefinição. |
| `R` | Repõe todos os atalhos, após uma confirmação. |
| `c` ou um clique no `!` da linha | Mostra a ação com todas as ações com que a tecla dela entra em conflito; `Esc` mostra tudo de novo. Uma tecla em conflito com a de outra ação fica vermelha, um aviso só sobre a tecla (o terminal não a consegue enviar) laranja. |

Use-a para resolver choques com o tmux, o AutoHotkey, o herdr ou o seu terminal.
As mesmas definições vivem na tabela `[keybindings]` do `tui.toml`; veja a
[referência de configuração](tui-toml.md#keybindings) e
[Atalhos de teclado](keybindings.md).

![A página Teclado e rato depois de premir c em Quit: a tecla q aparece a vermelho em Quit e em Stage or Unstage the Selected Row, as duas ações em conflito](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-keyboard-conflicts.png)

Três opções estão no separador **Geral**. São todas definições de terminal, pelo que a
janela de ambiente de trabalho não tem nenhuma delas e abre esta página no separador
**Atalhos de teclado**, que guarda na tabela [`[keybindings]`](desktop-toml.md#keybindings) de `desktop.toml`.

| Opção | O que faz |
|---|---|
| **Protocolo de teclado do Kitty** *(só na UI de terminal)* | **auto** pede ao terminal o protocolo de teclado do kitty, para que `Ctrl+,`, `Ctrl+Enter` e `Ctrl+Shift+N` cheguem. **off** nunca pede; use-o se um terminal se portar mal. Precisa de reinício. |
| **Rato ativado** *(só na UI de terminal)* | Desligado deixa o rato e a seleção de texto ao seu terminal. Precisa de reinício. |
| **Linhas da roda do rato** *(só na UI de terminal)* | Quantas linhas um passo da roda move no Log. Precisa de reinício. |

### Sequências

**Definições > Sequências** edita as suas [sequências](sequences.md) nomeadas: listas de
comandos da paleta executados um a seguir ao outro, cada uma uma linha da paleta e
associável a uma tecla. É uma [página de lista](#listas) com uma só face: **+ Adicionar** oferece
uma sequência vazia e as predefinições (**Cópia de segurança**, **Compor e push**,
**Worktree e agente**), as linhas são o **Nome**, o **Id**, uma
**Descrição**, o **Âmbito** (esta instalação, todas as instalações neste
computador, ou só este repositório), um botão **Atalho** que abre o popup de
captura de **Teclado e rato**, **Editar passos** e **Executar agora**.
**Editar passos** passa a lista para os passos da sequência, cada um com uma
**Pausa** (**Predefinida**, **Sempre**, **Nunca**) e as suas opções; **+ Adicionar**
aí abre uma lista filtrável dos comandos que um passo pode ser. Cada alteração
aplica-se logo. Veja [Sequências](sequences.md).

### Log e grafo

Como o grafo de commits é desenhado e quantos commits o Log carrega. As cores do
grafo estão na página **Aspeto**.

| Opção | O que faz |
|---|---|
| **Renderizador do grafo** *(só na UI de terminal)* | **auto** desenha uma imagem onde o terminal o suporta, e carateres nos outros casos. **image** força a imagem, **text** força carateres. Precisa de reinício. |
| **Protocolo de imagem** *(só na UI de terminal)* | Como as imagens chegam ao terminal: **auto**, **kitty**, **iterm2**, **sixel** ou **none**. Precisa de reinício. |
| **Mostrar stashes no grafo** | Uma linha por cada stash no Log. Desligado: os stashes só aparecem na barra lateral. |
| **Mostrar uma branch fantasma no commit sob o rato** | Ativado por predefinição ([`ui.graph_ghost_ref`](tui-toml.md#ui-em-tuitoml)). Na coluna Ref, o commit sob o rato que não tem ref própria mostra uma pílula esbatida com o nome da branch a que pertence (senão a branch remota), deduzido do histórico, onde a coluna tem espaço. Uma branch eliminada depois de um merge continua a aparecer, riscada, sob o nome do assunto do commit de merge (`Merge branch 'x'`, `Merge pull request #N from owner/x`, ...); squash merges, rebases e fast-forwards não deixam esse rasto. As tags nunca são mostradas como fantasma. Passar o rato na pílula mostra o tipo. Clicar não faz nada de especial; o comando da paleta `Git: criar branch no commit selecionado...` cria uma branch. |
| **Redimensionamento das colunas** *(só na UI de terminal)* | [`ui.column_resize`](tui-toml.md#ui-em-tuitoml), aplicado de imediato ao Log, ao Radar e à coluna de commits das vistas de diff, de ficheiro e de blame. **Linha** (a predefinição): cada fronteira de coluna é um espaço de uma célula com uma pequena marca no cabeçalho, é desenhada uma linha fina de destaque ao longo de toda a tabela enquanto o ponteiro está na fronteira, e arrastar em qualquer ponto dela redimensiona. **Cabeçalho**: sem marca, o primeiro carácter da célula de cabeçalho a seguir à fronteira acende-se e é o único ponto de onde se arrasta. As teclas de dimensionamento (`Shift+C` no Log, `C` no Radar, `Tab` na coluna de commits) fazem o mesmo nos dois. A janela de ambiente de trabalho também redimensiona estas colunas arrastando, sempre com a pega **line**: só a escolha da pega é exclusiva do terminal. |
| **Conector ref-commit** | Uma linha fina da etiqueta de uma ref até ao ponto do seu commit. |
| **Disposição das colunas** | [`ui.log_columns_layout`](tui-toml.md#ui-em-tuitoml), aplicada de imediato ao Log. **Ajustar ao painel** (a predefinição): cada coluna cabe exatamente no painel e só Mensagem se adapta. **Deslocamento lateral**: as colunas mantêm a largura, Mensagem também, e a tabela desloca-se lateralmente quando é mais larga do que o painel (`Shift+Esquerda` / `Shift+Direita`, a roda horizontal, uma barra na margem inferior). O mesmo interruptor está no seletor de colunas do Log e na paleta. |
| **Mostrar contagens de alterações do WIP na mensagem quando a coluna Alterações está oculta** | Mostra as contagens de alterações (`✎ 3  + 2  − 1`) na mensagem da linha WIP. Quando a coluna Alterações está visível, as contagens vão para lá. |
| **Árvore de pastas de branches** | Agrupa as branches e as tags em `/` em pastas na barra lateral. `y` no painel Refs alterna-a. |
| **Pastas primeiro na vista em árvore** | Ligado por predefinição ([`ui.tree_folders_first`](tui-toml.md#ui-em-tuitoml)). A vista em árvore dos painéis de ficheiros (Alterações, detalhes, comparação) lista as subpastas de uma pasta antes dos seus ficheiros. Desativado, mantém a ordem alfabética simples dos caminhos. A lista plana não é afetada. |
| **Secções do painel esquerdo** | A quem pertence a escolha das secções mostradas ou ocultas do painel esquerdo: **por repositório** (a predefinição; cada repositório guarda o seu conjunto, e o global é o ponto de partida) ou **global** (um só conjunto para todos os repositórios). Mudar de uma para a outra mantém os dois conjuntos. Veja [rato e gestos](mouse-and-gestures.md). ([`ui.sidebar_sections_scope`](tui-toml.md#ui-em-tuitoml)) |
| **Clicar numa ref mostra-a no grafo** | Um único clique numa ref no painel Refs desloca o Log até onde ela aponta e faz a linha piscar (a seleção de commits e o painel direito não mudam). Desativado: um clique só seleciona a linha da barra lateral. **Mostrar no grafo** funciona nos dois casos. |
| **Propostas do compositor** | Se o compositor de commits com IA abre com os ficheiros de cada proposta **expandido** ou **recolhido**. |
| **Commits iniciais no grafo** | Quantos commits o Log carrega quando um repositório abre. Predefinição 5000, mínimo 500. Valores maiores tornam mais lentos os repositórios grandes. |
| **Carregar commits a pedido no grafo** | Ligado: mais commits carregam em segundo plano quando se desloca até ao commit mais antigo carregado. Desligado: o Log pára nos commits iniciais. |
| **Commits por página a pedido** | Quantos commits uma carga em segundo plano obtém. |
| **Máximo de commits no grafo** | O carregamento a pedido pára neste número. `0` significa sem limite. Cada commit usa cerca de 300 bytes de memória. |
| **Contar o total de commits com** | Como a barra de estado obtém o total em `carregados / total` ([`log.commit_count`](config-toml.md#log-o-registo-da-aplicação), uma lista, aplica-se de imediato): **git do sistema** executa um processo `git rev-list --count` (predefinição, normalmente o mais rápido); **libgit2** conta dentro do GitPoulpi e não inicia nenhum processo, para máquinas onde arrancar um processo é lento; **Desativado** nunca conta e mostra só os commits carregados. |
| **Mostrar autores através do .mailmap** | O Log, o blame e o histórico de um ficheiro mostram cada autor como o `.mailmap` do repositório o nomeia ([`log.use_mailmap`](config-toml.md#log-o-registo-da-aplicação), um interruptor, ativo por predefinição, aplica-se de imediato). Os commits guardados nunca são alterados. Desativado, mostra os nomes tal como foram commitados. Veja `history-rewrite.md`, *O separador Identidades*. |
| **Espaçamento das linhas** *(só na janela de ambiente de trabalho)* | [`ui.log_row_spacing`](desktop-toml.md#aspeto-do-log) em `desktop.toml`: o espaço entre duas linhas do Log, **Compacto** (predefinição), **Confortável** ou **Espaçoso**. Aplica-se de imediato. |
| **Tamanho dos círculos do grafo** *(só na janela de ambiente de trabalho)* | [`ui.log_node_size`](desktop-toml.md#aspeto-do-log): o tamanho dos círculos do grafo e dos avatares dentro deles, **Pequeno**, **Normal** (predefinição) ou **Grande**. Aplica-se de imediato. |
| **Aspeto dos commits de merge** *(só na janela de ambiente de trabalho)* | [`ui.log_node_style`](desktop-toml.md#aspeto-do-log): como o grafo desenha um commit de merge, **Ponto com anel**, **Ponto preenchido** (predefinição) ou **Avatar**. Aplica-se de imediato. |
| **Aspeto dos commits** *(só na janela de ambiente de trabalho)* | [`ui.log_commit_style`](desktop-toml.md#aspeto-do-log): como o grafo desenha um commit sem avatar, **Anel** (predefinição), **Ponto preenchido** ou **Ponto com anel**. Aplica-se de imediato. |

### Diff e editor

![A página Diff e editor](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-editor.png)

| Opção | O que faz |
|---|---|
| **Tamanho da tabulação** | Colunas por paragem de tabulação, 1 a 8 (predefinição 4). |
| **Fim de linha** | O que o editor escreve ao guardar: **Auto (manter o do ficheiro)**, **LF** ou **CRLF**. |
| **Realce de sintaxe** | Cores da linguagem no editor. |
| **Números de linha** | A coluna de números de linha do editor e do diff. |
| **Seguir a seleção no editor** | Com o editor aberto, selecionar outro ficheiro no painel direito também o abre no editor, depois de perguntar se as alterações por guardar devem ser guardadas. Um ficheiro que não pode ser editado abre na vista habitual. Só para as alterações de trabalho: um ficheiro escolhido num commit sai do editor para o diff desse commit. Ativado por predefinição ([`editor.follow_selection`](config-toml.md#editor)). |
| **Quebra de linha** | Quebra as linhas compridas do diff. |
| **Destacar palavras alteradas** | Numa linha alterada, pinta as palavras que diferem da linha removida ou adicionada com que forma par com um fundo mais forte, na vista Diff (Inline e Dividido), no diff da revisão e nos ficheiros do commit. Ligado por predefinição ([`ui.diff_intraline`](tui-toml.md#ui-em-tuitoml)); também **Diff: alternar o destaque das palavras alteradas** da paleta. Veja [Palavras alteradas](interface-tour.md#palavras-alteradas-num-diff). |
| **Layout predefinido**, **Só hunks**, **Mostrar alterações só de espaços em branco**, **Minimapa** | O estado inicial da vista diff. A barra da vista diff altera-os e guarda-os. |
| **Anotações do blame**, **Largura das anotações do blame** *(largura: só na UI de terminal)* | Que lado da vista Blame tem a coluna de anotações (avatar, autor, idade, resumo): **right** (a predefinição) ou **left**, e a sua largura em células (24 a 90). Arrastar a margem da coluna na vista Blame, ou as teclas `>` / `<`, guarda a largura aqui ([`ui.blame_side`](tui-toml.md#ui-em-tuitoml), [`ui.blame_width`](tui-toml.md#ui-em-tuitoml)). Veja [Blame](log-and-history.md#blame). |
| **Editor de merge: lado a lado a partir de (colunas)** *(só na UI de terminal)* | A partir desta largura, o editor de merge mostra A e B lado a lado. Predefinição 100, mínimo 40, `0` significa sempre. Abaixo dela, A e B são separadores. Veja [Resolver conflitos de merge](merge-conflicts.md). |
| **Editor externo** | O comando do item *Abrir no editor* de um ficheiro. `{file}` é o caminho. Vazio: o VS Code se estiver instalado, senão o predefinido do sistema. |
| **Ferramenta de diff externa** | O comando de *Abrir na ferramenta de diff externa*. `{local}` e `{remote}` são as duas versões. Vazio: `git difftool`. |
| **Ferramenta de merge externa** | O comando de *Abrir na ferramenta de merge* num cartão de conflito. `{base}`, `{local}`, `{remote}` e `{merged}` são os ficheiros. Vazio: `git mergetool`. |
| **Explorador de ficheiros** | O comando de *Mostrar na pasta*. `{path}` é o ficheiro, `{dir}` é a sua pasta. |

### Abrir em

![A página Abrir em, separador Entradas: a lista de entradas, a entrada em edição com a sua etiqueta e comando, e o botão + Adicionar](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-open-in.png)

Edita a lista do botão **Abrir em** da barra de título. O separador **Geral** contém
os botões **Sair e cd aqui** da pasta, a **Entrada predefinida** e **Repor predefinições
detetadas**. O separador **Entradas** é uma [lista](#listas) (uma etiqueta e um comando
cada): **+ Adicionar ▾** oferece as predefinições e **Personalizada**, e a entrada
predefinida está marcada com `★`. Os campos da entrada selecionada incluem
**Pode abrir um worktree** (marcado por predefinição: a entrada é oferecida no
menu Abrir em de uma linha de worktree, veja [Worktrees](worktrees.md)) e um botão
**Testar**. Veja [Abrir em](open-in.md).

A primeira linha, **Seguir a pasta do separador ativo** *(só na UI de terminal)*, tem dois valores:

- **botões** (predefinição): a linha de separadores mostra **Sair e cd aqui**
  quando o separador ativo não é a pasta onde o GitPoulpi foi iniciado.
- **auto**: sem botão. Cada saída muda a pasta da sua shell para o separador
  ativo, e abrir um novo separador executa a entrada Abrir em predefinida.

Veja [Seguir a pasta do separador ativo](following-the-tab-folder.md).

### Imagens

Como os ficheiros de imagem são mostrados, e que programa **Editar em** usa.
Veja [Imagens](image-view.md). O separador **Geral** contém as opções do visualizador
abaixo, a **Entrada predefinida** e **Repor predefinições detetadas**; o separador
**Editores** é a lista de editores de imagens. Uma compilação sem pré-visualização de
imagens não tem opções do visualizador.

| Opção | O que faz |
|---|---|
| **Pré-visualizar imagens** | Mostra um ficheiro de imagem como imagem na vista Diff e na vista de ficheiro. Desligado: o aviso binário simples. Ligado por predefinição. |
| **Sem protocolo de imagem** *(só na UI de terminal)* | Num terminal sem protocolo de imagem em linha: **Cores de meio bloco** (a predefinição) ou **Só a ficha de informações**. |
| **Tamanho máximo da pré-visualização** | As imagens maiores não são descodificadas; aparece a ficha de informações. Um número e MiB ou GiB, predefinição 32 MiB, até 1 GiB ([`ui.image_view_max_mib`](tui-toml.md#imagens), [`ui.image_view_max_unit`](tui-toml.md#imagens)). |
| **Zoom pixelizado a partir de** | `1x`, `2x` (predefinição) ou `never`: a partir deste zoom, a imagem mostra píxeis quadrados em vez de uma imagem suavizada. |
| **Sincronizar zoom e deslocação antes/depois** | Os dois painéis de um diff de imagens partilham um zoom e uma posição de deslocação. Ligado por predefinição. |

O separador **Editores** é uma [lista](#listas) como a de [Abrir em](open-in.md):
por editor, uma **Etiqueta**, um **Comando**, os chips
de variável `${file}` `${dir}` `${name}` `${repo}` e **Testar com uma imagem de
exemplo**; **+ Adicionar ▾** oferece predefinições e **Personalizada**, e
**Repor predefinições detetadas** repõe a lista. Até a editar, a lista contém os editores instalados neste computador e a aplicação predefinida
do sistema. Cada alteração aplica-se de imediato.

### Backend do git

Que implementação faz o trabalho do git (`gitpoulpi ui show settings git-backend`;
`[git_backend]` em `config.toml`). Cada alteração aplica-se à operação seguinte:
não há nenhum daemon a reiniciar.

| Opção | O que faz |
|---|---|
| **Backend principal** | **libgit2** (a predefinição) trabalha dentro do GitPoulpi e não inicia nenhum processo para a maior parte das leituras; o que não consegue fazer exatamente como o git continua a passar ao git do sistema. **git do sistema** executa o programa `git` instalado no seu computador. **git no WSL** (só Windows) executa o git dentro de uma distribuição Linux do WSL (WSL 1 ou WSL 2), com um único `wsl.exe` para todos os seus comandos; é oferecido assim que o WSL e uma distribuição são encontrados; o git nela tem de ser 2.34 ou mais recente, o que o primeiro comando git executado lá verifica. **Repor a predefinição** volta à libgit2 (e limpa o antigo [`general.default_backend`](config-toml.md#general)). |
| **Distribuição do WSL** | Só Windows. A distribuição em que o git no WSL corre, tal como `wsl --list` a nomeia; vazio: a predefinida do WSL ([`git_backend.wsl_distro`](config-toml.md#git_backend-que-implementação-faz-o-trabalho-do-git)). Por baixo, o que a última verificação encontrou (a distribuição e a sua versão do git, ou porque é que o git no WSL não pode correr: WSL não instalado ou à espera de um reinício, nenhuma distribuição, git em falta ou demasiado antigo). A verificação é feita quando esta página é apresentada e apenas lista as distribuições (`wsl --list`), o que não inicia o WSL: enquanto nenhum comando git tiver corrido na distribuição, o git dela aparece como ainda não verificado. Aparece um aviso quando as operações que leem o índice estão divididas entre o git no WSL e um backend do Windows: cada um volta a ler todos os ficheiros que o outro atualizou. Veja [git no WSL](config-toml.md#git-no-wsl) para caminhos, fins de linha, credenciais, SSH, hooks e LFS. |
| **Total de commits** | Só de leitura: como a barra de estado conta os commits, escolhido em [Log e grafo](#log-e-grafo) (**Contar o total de commits com**). |
| **Operações que os dois backends sabem fazer** | Uma linha por família: abrir e criar repositórios, estado, log e grafo, diff, blame, conteúdo de ficheiros e árvores, listas de branches, tags e remotos, listas e previsão de conflitos, stage e unstage, commit, branches, tags, reset, reword e amend, definições do repositório e URL dos remotos, instantâneos de desfazer. Cada uma fica em **Herdar o principal** (a predefinição), **libgit2** ou **git do sistema**; escolher **Herdar o principal** repõe a linha. A nota sob uma linha diz quando a libgit2 passa mesmo assim o trabalho ao git do sistema porque o faria mal (um repositório LFS, hooks de commit, concluir um merge, um filtro de ficheiro, stage por hunk, reset mixed e hard...): isso mantém-se seja qual for a sua escolha. No Windows, cada uma oferece também **git no WSL**. **Repor todas as operações** volta a pôr cada linha em Herdar o principal. |
| **Operações que só um programa git sabe fazer** | Uma linha por família, cada uma com uma lista pendente: **Herdar o principal** (a predefinição), **git do sistema** ou **git no WSL** (só Windows); a libgit2 nunca responde por elas. **Herdar o principal** usa o backend principal quando é um programa git (git do sistema ou git no WSL); caso contrário, o git do sistema. As famílias: rede (fetch, pull, push, clone), checkout, merge, rebase, cherry-pick e revert, stash, worktrees, submódulos, reescrita do histórico e divisão de commits, Git LFS, patches e descartes parciais, histórico do ficheiro, equivalência por patch-id, acrescentar/mudar o nome/remover remotos, resolução de conflitos, checkout parcial, ficheiros ignorados/atributos/fins de linha, operações interrompidas e recuperação. |

Um repositório pode escolher o seu próprio backend principal na sua página
[Git e codificação](#específico-do-repositório-git-e-codificação). `gitpoulpi config set
git_backend.main system-git` e `gitpoulpi config set
git_backend.operations.status libgit2` fazem o mesmo na linha de comandos (e
a partir de um agente, através da ferramenta MCP `config_set`).

### Prevenção de conflitos

A parte global da deteção proativa de conflitos (`gitpoulpi ui show settings conflict-prevention-global`); a página de um repositório é
[Específico do repositório: Prevenção de conflitos](#específico-do-repositório-prevenção-de-conflitos). O comando da paleta **Conflitos: editar as listas de branches base...** abre esta página.

| Opção | O que faz |
|---|---|
| **Ativar a deteção proativa de conflitos** | Ativada por predefinição ([`general.conflict_detection`](config-toml.md#general)). Avisa no Log quando a integração da branch atual na branch de que partiu daria conflito, antes de a tentar. Um repositório pode desativá-la para si na sua própria página **Prevenção de conflitos**. Veja [Resolver conflitos de merge](merge-conflicts.md#prevenção-de-conflitos). Aplica-se quando as Definições fecham. |
| **Branches base predefinidas** | Por baixo do interruptor. A lista de padrões de branches base que os repositórios usam quando não têm uma própria: **Incorporada (`**`)**, que é todas as branches, ou uma das suas listas com nome ([`conflict_prevention.default_list`](config-toml.md#conflict_prevention-listas-de-branches-base)). Aplica-se aos repositórios abertos quando as Definições fecham. **Repor a predefinição incorporada** volta a `**`. |
| **Listas de branches base** | Também nesta página: as suas listas com nome de padrões de branches base (`[conflict_prevention.lists.<nome>]`), um bloco para cada uma, com o seu **Nome** (mudar o nome mantém-na como predefinida, se já o era; um repositório que seguia o nome antigo usa a lista predefinida até voltar a escolhê-la), os seus **Padrões** (um por linha, `Enter` ou um clique abre o editor, `Ctrl+S` mantém-nos), **Tornar predefinida** e **Eliminar lista** (pergunta primeiro e diz que os repositórios que a seguem passam a usar a lista predefinida). Escreva um nome em **Nova lista** e prima `Enter` para adicionar uma; começa com `**`. Editar uma lista altera todos os repositórios que a seguem. |

![Definições > Prevenção de conflitos: o interruptor global e as branches base predefinidas](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-conflict-prevention.png)

### Específico do repositório: Git e codificação

![A página Git e codificação deste repositório](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-git.png)

| Opção | O que faz |
|---|---|
| **Backend do git** | O backend principal do git próprio deste repositório: **(herdado)** (o backend principal de [Backend do git](#backend-do-git)), **libgit2**, **git do sistema** ou **git no WSL** (só Windows). Também prevalece sobre as operações escolhidas na página Backend do git; o que só um programa git sabe fazer usa sempre o git do sistema ou o git no WSL, nunca a libgit2, e o que a libgit2 faria mal continua a usar o git do sistema. Aplica-se à operação seguinte (`[preferences.git_backend]` em `repo-state.toml`). |
| **Botão Pull** | O que o botão Pull faz: merge (fast-forward se possível), só fast-forward, ou rebase. Global. Os itens do `▾` não o alteram. |
| **Botão Push** | **direto** faz push de imediato; **perguntar** mostra primeiro o menu de remotos. Global. |
| **Verificar cada remoto antes de push** | Ligada por predefinição ([`git.push_group_preflight`](config-toml.md#git-credentials-ssh)). Antes de um push de uma branch que tem destinos de push adicionais, olha primeiro para cada remoto (uma consulta rápida, mais uma transferência desse remoto apenas se diferir), para que um problema no terceiro remoto apareça antes de o primeiro push começar. Desligada: faz push para cada remoto à vez e comunica o que aconteceu. Global. |
| **Manter o ficheiro commit-graph atualizado** | Ligado por predefinição ([`git.commit_graph_maintenance`](config-toml.md#git-credentials-ssh)). O GitPoulpi escreve o ficheiro commit-graph do git (`objects/info/commit-graph`) de cada repositório aberto quando falta ou está atrasado em relação às branches (depois de commits novos, depois de um fetch): em segundo plano, alguns segundos depois de ler o repositório, com prioridade baixa, um repositório de cada vez, nunca enquanto outro programa o escreve. O grafo, o total de commits e o histórico de um ficheiro leem então esse ficheiro em vez de cada commit, o que conta num repositório grande (veja [Orçamentos de desempenho](../../developer/perf-budgets.md), «Repository tuning»). Um repositório com `core.commitGraph = false` não é tocado. Desligado: o GitPoulpi nunca escreve o ficheiro (o `gc` do git ainda o pode fazer). Global. |
| **Destinos de push adicionais para novas branches** | Só este repositório: sob este título, uma caixa por remoto do repositório. Um remoto marcado passa a ser um destino de push adicional de cada nova branch, além do seu upstream, no momento em que a branch recebe um upstream pela primeira vez (um primeiro push que o define, ou uma branch criada a partir de uma branch remota). A escolha é copiada para as chaves `gitpoulpi-push-to` da própria branch, por isso as branches já existentes não são alteradas: edite-as a partir do emblema **Remotos** na sua linha de Refs (ou com `u` na linha). Guardada nos dados do repositório (`default_push_targets` em `repo-state.toml`). |
| **Fast-forward do merge** | O que um merge que inicia faz quando a branch podia simplesmente avançar por fast-forward: **never** (a predefinição) faz sempre um commit de merge, **allowed** faz fast-forward quando possível (a predefinição do próprio git), **only** faz fast-forward ou recusa. Global ([`git.merge_fast_forward`](config-toml.md#git-credentials-ssh)); um repositório substitui-o na sua página [Opções de merge](#específico-do-repositório-opções-de-merge). |
| **Codificação predefinida** | A codificação usada para mostrar texto que **não é UTF-8 válido**: conteúdo de ficheiros, blame, diffs e mensagens de commit. A página tem uma linha global e uma linha para este repositório; a do repositório ganha. O UTF-8 válido nunca é redecodificado, e o staging nunca recodifica nada. |
| **core.autocrlf**, **core.eol** | As definições git próprias deste repositório. A linha escreve `core.autocrlf` ou `core.eol` na configuração git do repositório. **(herdado)** remove o valor do repositório, pelo que se aplica a sua configuração git global. `Ctrl+Z` restaura o valor anterior. O equivalente na CLI é `gitpoulpi repo-config`. |
| **Monitor do sistema de ficheiros (core.fsmonitor)** | Uma definição git própria deste repositório. Ligado, escreve `core.fsmonitor = true` na configuração git do repositório: o git inicia o seu monitor do sistema de ficheiros integrado, um pequeno processo em segundo plano que lhe diz que ficheiros mudaram, para que o git status não percorra toda a árvore de trabalho. Desligado remove a chave (a sua configuração git global volta a aplicar-se); o GitPoulpi nunca a escreve sem este interruptor. Quando o GitPoulpi remove um worktree, para primeiro o monitor desse worktree. Requer um git com o monitor integrado (2.36 ou posterior em Windows e macOS; builds Linux que o incluem, `git version --build-options` lista `feature: fsmonitor--daemon`); com outro git, a linha indica que não está disponível. A libgit2 não lê esta chave nem a cache de ficheiros não seguidos: aceleram o estado onde o git do sistema o calcula ([Backend do git](#backend-do-git), **Estado**). `Ctrl+Z` repõe o valor anterior. |
| **Cache de ficheiros não seguidos (core.untrackedCache)** | Uma definição git própria deste repositório. Ligado, escreve `core.untrackedCache = true`: um cálculo do estado lembra que pastas não tinham ficheiros novos e não as volta a procurar. Funciona com ou sem o monitor. Desligado remove a chave. `Ctrl+Z` repõe o valor anterior. Quando o repositório segue 10 000 ficheiros ou mais e uma das duas está desligada, uma dica de uma linha acima delas indica-o, exceto em Windows, onde as medições mostraram que ambas tornam um estado simples mais lento. O equivalente na CLI é `gitpoulpi repo-config set core.fsmonitor true` (`unset` para remover). |
| **Git LFS** | Mostra o Git LFS na interface. Veja [Git LFS](lfs.md). |
| **Instalar os filtros LFS antes de pull e push** | Antes de um pull ou de um push, executa `git lfs install --local` quando o repositório usa LFS e os seus filtros estão em falta. |
| **Programa git-lfs** | O programa `git-lfs` detetado (só de leitura). |
| **Inicializar o LFS neste repositório** | Executa `git lfs install --local` agora. |

### Específico do repositório: SSH e credenciais

`gitpoulpi ui show settings ssh-credentials`. Como *este repositório* inicia sessão, guardado na pasta privada do GitPoulpi: nada
é escrito no repositório nem na configuração do git, e não se pode anular (como qualquer definição). Só é usado por fetch, pull,
push, submódulos e LFS deste repositório. O equivalente na CLI é `gitpoulpi repo-auth`
(veja a [referência da CLI](cli-reference.md)). A página também se alcança pela paleta de comandos:
**Repositório: SSH e credenciais...**. Nada é enviado até premir **Guardar**; a página pergunta ao daemon, por isso nunca
bloqueia.

| Linha | O que faz |
|---|---|
| **HTTPS: Iniciar sessão com** | **Sistema** (os assistentes do próprio git, a predefinição), **Conta GitPoulpi** (o token de uma integração; as contas cujo host é um dos remotos deste repositório vêm primeiro, e a linha por baixo diz o que a última verificação do token encontrou: âmbitos em falta e a mais), **Assistente de credenciais** ou **Comando de token**. |
| **Nome de utilizador git** | Enviado como nome de utilizador dos remotos HTTPS. Com **Sistema**, permite a um gestor de credenciais escolher uma de várias contas guardadas. |
| **Ignorar os assistentes de credenciais definidos por este repositório** | Só com **Sistema**. Os assistentes que o repositório define para si (o seu `.git/config`, os ficheiros que inclui) são listados por baixo, com o ficheiro de onde vêm cada um; os assistentes do sistema e globais continuam a funcionar. |
| **Assistente**, **Comando**, **Hosts**, **Cache (minutos)** | Um comando que o repositório executa para iniciar sessão. Um *assistente* é um assistente de credenciais do git; um *comando de token* imprime um token (a lista de argumentos é dividida por espaços, com aspas num argumento que contenha espaços, e mostrada em **Executa como**; nenhuma shell o executa, corre na pasta do repositório). **Hosts** limita-o a esses hosts (vazio: o host do remoto principal); **Cache** é durante quanto tempo um token é reutilizado (50 minutos por predefinição). **Usar o assistente atual deste repositório** copia para o campo o assistente que o repositório define. |
| **Usar para a API do host (issues, pull requests)** | Com um comando de token: o mesmo comando dá também o token das chamadas de issues e de pull requests deste repositório, em vez do seu token pessoal (um token de instalação de uma GitHub App, para os comentários aparecerem como a App). Ligar ou desligar pede confirmação. Veja "Agir como um bot de GitHub App" no guia de [integrações de alojamento](hosting-integration.md). |
| **Atribuição** | **Permitida** (predefinição) ou **Bloqueada**, guardada de imediato. Bloqueada, nada pode ser atribuído nas issues e pull requests deste repositório a partir da aplicação, da CLI ou de um agente; os responsáveis existentes continuam visíveis. |
| **SSH: Iniciar sessão com** | **Sistema** (a configuração própria do ssh, o agente e as chaves predefinidas), **Ficheiro de chave** ou **Chave da conta** (a chave de uma integração). |
| **Ficheiro da chave privada** | Escolha uma das chaves encontradas em `~/.ssh` ou escreva um caminho. Só esta chave é oferecida, a todos os remotos SSH do repositório, submódulos incluídos. Quando outras contas podem ler o ficheiro de chave (um bit de permissão para grupo ou outros no Linux e no macOS, uma entrada para Todos, Utilizadores ou Utilizadores autenticados no Windows), um aviso diz que o OpenSSH recusa essa chave («bad permissions») e **Restringir à minha conta** resolve-o (`chmod 600`, ou uma DACL só para a sua conta e o SYSTEM no Windows). |
| **Ficheiro de hosts conhecidos**, **Verificação estrita da chave do host** | Um ficheiro opcional de chaves de host de confiança, e a recusa de um host que não conste dele. |
| **Programa ssh** | O programa que vai correr (só de leitura). |
| **Fixada na configuração do git** | Só quando este repositório define o seu próprio `core.sshCommand` (a antiga fixação «Chave SSH deste repositório», que o GitPoulpi escrevia). O comando é mostrado só de leitura. **Mover para o GitPoulpi** guarda a escolha **Ficheiro de chave** equivalente e depois remove a fixação da configuração do git; é oferecido quando o comando é uma simples fixação `ssh -i <chave>`, e só enquanto a página não tem edições por guardar e a sua escolha SSH ainda é **Sistema**. Qualquer outro comando é mostrado com uma nota: edite-o com `git config`. A mudança não se pode anular, como todas as definições aqui, e a remoção da fixação também não está na pilha do Desfazer (nada se perde: a chave está no perfil). |
| **Remotos** | Só de leitura: cada remoto com o seu protocolo e a identidade que vai usar. As definições que o perfil substitui (`core.sshCommand`, `credential.helper`) são listadas com o seu ficheiro, e um perfil que não pode ser usado diz porquê. |

Botões (uma tecla para cada: `Tab`/`Left`/`Right` entre eles, `Enter` prime):

- **Testar ligação** verifica todos os remotos com as escolhas guardadas, primeiro o fetch e depois o push (nenhum dado se move), e abre
  um painel de resultados: por remoto, ok ou falhou, a identidade que respondeu (a chave que o servidor aceitou, ou a conta
  cujo token foi aceite), a duração e uma leitura simples de uma falha. Corre em segundo plano, com um indicador de atividade
  passado um momento. O painel desloca-se com `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End`, a roda e a sua barra de deslocação, e
  fecha com `Esc` ou a sua cruz. O equivalente na paleta é **Repositório: testar ligação**.
- **Guardar** envia as escolhas. **Repor** descarta as que não foram guardadas. Fechar as Definições com escolhas por guardar pergunta primeiro.
- **Usar predefinições** pergunta e depois esquece o perfil: os assistentes do git para HTTPS e a configuração própria do ssh para SSH. O equivalente
  na paleta é **Repositório: usar credenciais predefinidas**, que também pergunta.

Guardar um **Assistente de credenciais** ou um **Comando de token** pergunta primeiro **Permitir este comando?**: o comando é mostrado palavra
por palavra (os carateres de controlo são escritos por extenso, as linhas longas quebram), com o seu SHA-256 e duas respostas, `1` **Guardar e permitir**
e `2` **Cancelar**. Nenhuma resposta fica escolhida até premir uma seta ou um dígito, por isso um `Enter` perdido não faz nada;
`Esc`, **Cancelar** e a cruz do painel cancelam todos. `PgUp`/`PgDn`/`Home`/`End` e a barra de deslocação deslocam um comando
longo. Se o comando já estiver guardado e inalterado, guardar a outra metade da página não pergunta de novo.

Um perfil que não pode ser usado (um ficheiro de chave em falta, uma origem que esta versão ainda não executa) faz a transferência falhar
com o seu motivo em vez de recorrer à identidade própria da máquina.

Quando o perfil não é todo predefinido, o menu **Push** termina com uma linha que diz com quem o push inicia sessão (**Inicia sessão como: github-corp (token)** ou **Chave SSH: work_ed25519**); abre esta página. A mesma linha é acrescentada às entradas do Registo de atividade de fetch, pull e push. Uma falha causada pelas escolhas desta página (um assistente de credenciais que não pôde correr,
uma chave de host SSH ainda desconhecida, um início de sessão recusado, um comando de token que falhou, um token que não foi enviado
porque o servidor não é o endereço da conta) mostra um botão **SSH e credenciais...** na sua entrada do Registo de atividade
(`r` na entrada), ao lado de **Abrir Integrações** quando uma conta de integração pode ser a origem. A linha **SSH e credenciais...** do menu do separador
também abre a página; substitui o antigo menu da fixação **Chave SSH...** e a sua entrada na paleta.

### Específico do repositório: Checkout parcial

Os mesmos controlos do diálogo Checkout parcial (`Repositório: checkout parcial...`), como página das definições deste repositório
(`gitpoulpi ui show settings sparse-checkout`).

| Opção | O que faz |
|---|---|
| **Estado** | Se esta árvore de trabalho é um checkout parcial. |
| **Pastas a manter** | Uma pasta por linha, relativa à raiz do repositório. `Enter` (ou um clique) abre um editor de várias linhas: `Ctrl+S` mantém o texto, `Esc` descarta-o. Enquanto o checkout parcial está ativado, o campo mostra as pastas atuais. O modo cone do git só conhece pastas (nada de padrões nem ficheiros isolados), os ficheiros da raiz são sempre extraídos e uma lista vazia é recusada. |
| **Iniciar checkout parcial** | Extrai apenas as pastas listadas. Depois de ativado, o mesmo botão passa a **Aplicar lista de pastas** e aplica a lista editada: uma pasta que saiu da lista é removida da sua árvore de trabalho. Fica a cinzento enquanto a lista está vazia. |
| **Parar checkout parcial** | Volta ao checkout completo: todos os ficheiros regressam (depois de uma confirmação). Fica a cinzento enquanto o checkout parcial está desativado. |
| **Atualizar checkout parcial** | Aplica de novo a lista atual (por exemplo depois de um script ou outra ferramenta ter extraído ficheiros fora dela). Envia as pastas atuais, não o texto por enviar do campo. Fica a cinzento enquanto o checkout parcial está desativado. |

Os botões correm como ações normais em segundo plano (a página mostra "a aplicar o checkout parcial..." enquanto uma corre). Tal como
o diálogo, não estão na pilha do Desfazer: nada se perde, e **Parar** traz todos os ficheiros de volta.

### Específico do repositório: LFS

O estado do LFS deste repositório (`gitpoulpi ui show settings lfs`; não existe numa compilação sem LFS).

- **Não configurado:** "O Git LFS não está configurado em `<repositório>`" e o botão **Configurar o LFS aqui**,
  que executa `git lfs install --local` (os filtros e os hooks deste repositório, nunca a sua configuração global; requer
  `git-lfs`). Quando o `.gitattributes` do repositório já encaminha ficheiros pelo LFS mas os seus hooks faltam, a
  página di-lo.
- **Configurado:** "O Git LFS está configurado em `<repositório>`", e os padrões acompanhados em `.gitattributes`
  (`filter=lfs`).

O LFS conta como **inicializado** quando este repositório tem os seus próprios hooks LFS (o hook `pre-push` ou `post-checkout` que
`git lfs install --local` escreve). Os filtros sozinhos não contam: `git lfs install` ao nível do utilizador define-os para todos os
repositórios, pelo que todos os repositórios pareceriam inicializados.

O botão **`LFS ▾`** da barra de ferramentas segue o mesmo estado: só aparece num repositório onde o LFS está inicializado ou
onde o `.gitattributes` já o usa, e fica oculto num repositório simples (e até a primeira leitura LFS de um
repositório ter chegado, pelo que pode aparecer um instante depois de o repositório abrir). Inicializar a partir desta página faz com que
apareça. Os comandos `LFS:` da paleta continuam disponíveis em todo o lado, incluindo **LFS: inicializar neste repositório**.

### Específico do repositório: Commit

Como se comporta um commit feito neste repositório (`gitpoulpi ui show settings commit`). Ambas as opções estão **desativadas** por
predefinição e são guardadas apenas para este repositório (`[preferences]` em
[`repo-state.toml`](config-reference.md#definições-por-repositório-gitpoulpirepo-statetoml)).

| Opção | O que faz |
|---|---|
| **Push em cada commit** | Depois de um commit bem-sucedido, faz push da branch em checkout para o seu upstream, como o push habitual (uma transferência acompanhada, com o texto em curso "a fazer commit e depois push..."). Uma branch sem upstream fica com o commit feito mas sem push, e o aviso di-lo: o primeiro push de uma branch nova continua a ser do botão **Push**, que define o upstream. Um push rejeitado abre o cartão habitual de push rejeitado; o commit fica. |
| **Contornar por predefinição os hooks do git em cada commit** | A caixa **Ignorar hooks** do formulário de commit (junto a **Amend do commit anterior**; `Shift+H` no painel Status, ou **Commit: alternar ignorar hooks** na paleta) começa assinalada, pelo que os hooks `pre-commit` e `commit-msg` não correm (`git commit --no-verify`). Continua a ser uma escolha feita a cada commit: depois de um commit, volta a esta predefinição. |

Sem a predefinição, os hooks de commit de um repositório correm em todos os commits, seja qual for o backend que o GitPoulpi usa (um repositório
com hooks de commit faz o commit através do `git` do sistema, porque a libgit2 não executa nenhum). Um hook que falha mostra a sua
saída na sua entrada do Registo de atividade (a barra de estado diz que o commit falhou) e nada fica com commit feito.

### Específico do repositório: Opções de merge

Duas opções. **Fast-forward** diz o que um merge faz quando a branch podia simplesmente avançar por fast-forward:

| Escolha | Um merge que inicia... |
|---|---|
| **(herdado)** | segue a definição global **Fast-forward do merge** da página Git (predefinição **never**). |
| **never** | faz sempre um commit de merge (`git merge --no-ff`), mesmo que a branch esteja apenas à frente. O primeiro pai do commit é o topo antigo, o segundo a branch cujo merge é feito, e a mensagem é a do próprio git (`Merge branch 'x' into y`). |
| **allowed** | faz fast-forward quando pode e um commit de merge caso contrário (a predefinição do git). |
| **only** | faz fast-forward e recusa com *cannot fast-forward* quando as branches divergiram (`git merge --ff-only`). |

Aplica-se a todos os merges que inicia: o menu da branch, arrastar e largar, `Merge` na paleta e `gitpoulpi merge`
(cujas opções `--ff`, `--no-ff` e `--ff-only` a substituem para um merge). Os menus dizem o que o merge vai fazer:
*Merge de x em y (commit de merge)*, *(avança por fast-forward)* ou *(apenas fast-forward)*, e o item separado
*Fast-forward de y até x* (e o seu comando da paleta) fica a um gesto de distância em qualquer escolha. Um commit de merge é uma
entrada normal do Desfazer, como um fast-forward. As ações do Flow escolhem a sua própria estratégia de merge e ignoram esta definição.

A sua escolha prevalece sobre a do git: um merge que o GitPoulpi inicia em **never** ou **only** passa a opção de forma explícita, por isso um
[`merge.ff`](config-toml.md#git-credentials-ssh) na configuração git do repositório é substituído. Só em **allowed** o `merge.ff` do git continua em vigor, e quando o repositório
o define a página mostra-o por baixo da linha. (Só o `.git/config` do próprio repositório é lido para essa linha, não a sua configuração git global.)

**Squash** (desativada por predefinição). Quando ativada, fazer merge de uma branch local (o menu da branch, arrastar e largar, `Merge`
na paleta) coloca as alterações da branch em stage sem criar um commit de merge (`git merge --squash`): o commit fica a seu cargo.
O formulário de commit abre com a mensagem de squash do git (`SQUASH_MSG`, sem as linhas de comentário), uma vez por
squash. Depois disso nada fica em curso (sem `MERGE_HEAD`), por isso **Abortar** não se aplica: para recuar, descarte as
alterações em stage. Um squash que pára em conflitos deixa-os no painel Status como qualquer merge em conflito.
As alterações em stage não são uma entrada do Desfazer (nenhuma ref se moveu, por isso não há nada a restaurar); o
`gitpoulpi merge <branch> --squash` da CLI faz o mesmo, seja qual for a opção. Um squash prevalece sobre **Fast-forward**.

### Específico do repositório: Modelo de mensagem

Uma mensagem com que o formulário de commit começa (`gitpoulpi ui show settings commit-template`).

- **Preencher um painel de commit vazio com o modelo**: um formulário de commit *vazio* é preenchido com o modelo, uma vez por commit
  (se o limpar à mão, isso é respeitado até ao commit seguinte).
- **Descartar linhas de comentário ao fazer um commit**: quando o commit é feito, as linhas que começam por `#` (ou pelo
  `core.commentChar` do repositório) são removidas da mensagem, como faria `git commit --cleanup=strip`. O GitPoulpi faz commit com
  `-m`, que o git não limpa, por isso fá-lo ele próprio. Com a opção desativada, uma linha `#` fica no commit.
- **Resumo** (a etiqueta conta as 72 colunas que restam, e quantas passam do limite) e uma **Descrição** de várias linhas
  (`Enter` ou um clique abre o editor, `Ctrl+S` mantém-na).
- **Guardar modelo** grava o modelo em `commit-template.txt` na pasta de dados do repositório (veja
  [`session.per_repo_state_dir`](config-toml.md#repos-session)) e define o `commit.template` deste repositório para esse ficheiro, para que `git commit` na
  linha de comandos e outras ferramentas o usem também. Se `commit.template` já apontar para outro ficheiro, a página mostra o caminho desse
  ficheiro, edita *esse ficheiro* e deixa a definição como está.

### Específico do repositório: Prevenção de conflitos

`gitpoulpi ui show settings conflict-prevention`. A página da deteção proativa de conflitos deste repositório
(veja [Resolver conflitos de merge](merge-conflicts.md#prevenção-de-conflitos)):

- **Ativar a deteção proativa de conflitos com a branch de destino**: ativada por predefinição. Desmarcá-la desativa a deteção
  apenas para este repositório; o interruptor global é **Ativar a deteção proativa de conflitos** na página global **Prevenção de conflitos**.
  Os dois têm de estar ativados.
- **Branches base de**: de onde vêm as branches base deste repositório. **Predefinida** segue a predefinição global
  (a `**` incorporada, ou a lista escolhida em **Branches base predefinidas** nas Definições > Prevenção de conflitos); **Lista: <nome>**
  segue uma das suas listas com nome, pelo que editar a lista altera também este repositório; **Lista própria** é uma lista
  só sua (ao escolhê-la parte-se de uma cópia dos padrões em vigor). Um ficheiro de repositório escrito antes de existir esta escolha
  e que tenha padrões próprios é lido como **Lista própria**.
- **Branches base** (um padrão por linha): com **Lista própria**, `Enter` ou um clique abre o editor e `Ctrl+S` mantém-no;
  com **Predefinida** ou **Lista**, os padrões em vigor são mostrados só de leitura. A tabela de padrões por baixo é a
  referência:

  | Padrão | Corresponde a |
  |---|---|
  | `origin/main` | só essa branch |
  | `origin/**` | todas as branches do remoto `origin` |
  | `origin/feature/**` | as branches de `origin` que começam por `feature/` |
  | `!origin/abc` | exclui essa branch |

  Uma branch local é o seu nome simples (`main`), uma de acompanhamento remoto tem o remoto à frente (`origin/main`). `*` e `?`
  ficam dentro de um segmento do caminho, `**` atravessa-os. As linhas em branco e os comentários `#` são ignorados; uma lista só de exclusões
  significa apenas "todas as branches menos estas". A escolha é guardada em `repo-state.toml` e relida quando as Definições
  fecham.
- **Guardar como lista...**: escreva um nome e prima `Enter`; os padrões em vigor passam a ser uma lista com nome (a mesma
  que as Definições > Prevenção de conflitos editam) e este repositório segue-a.
- **Repor a predefinição** (pergunta primeiro): descarta a escolha, a lista e os padrões próprios deste repositório; volta a
  seguir a predefinida.
- **Usar as branches base do fluxo de trabalho** (mostrado quando há um [fluxo de branches](branching-workflows.md) com branches base
  configurado para o repositório): preenche a **Lista própria** com essas bases, cada uma como branch local e como branch de qualquer
  remoto (`main` e `*/main`). Copia-as uma só vez; não segue alterações posteriores do fluxo.

### Específico do repositório: IA

![A página IA do repositório: instruções do repositório, com Somar ao global ou Substituir o global, e um perfil e instruções para cada ação](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/pt-PT/settings-repo-ai.png)

O perfil de IA deste repositório e as instruções para cada ação, e as
*Instruções do repositório* que se aplicam a todas as ações neste repositório.
Os campos vazios usam as definições de IA globais. Veja
[Assistência de IA](ai.md#instruções). O seu bloco *Revisão de código* repete as
quatro linhas do contexto da revisão: cada escolha começa em *Usar o global (valor)*, que mostra o valor global, e um
campo **Ficheiro extra** vazio mostra o global a cinzento (e tem o mesmo botão **Procurar...**; o seletor começa na
raiz do repositório e um ficheiro dentro do repositório é guardado com caminho relativo a ela); o interruptor
**Nenhum ficheiro extra** desliga o ficheiro extra global para este repositório, enquanto um campo vazio continua a
segui-lo; **Voltar ao global** (mostrado quando o repositório já tem valores próprios) repõe-nos todos. São guardados
no `repo-state.toml` deste repositório.

### Específico do repositório: Fluxo de trabalho

`gitpoulpi ui show settings workflow`. O fluxo de branches deste repositório (modelo, deteção, branch base) tem um guia próprio: [Fluxos de branches](branching-workflows.md#definições--fluxo-de-trabalho).
O separador **Geral** contém o que não é uma regra (modelo, deteção, hooks, fluxo de issues, onde é guardado);
o separador **Regras** é uma [lista](#listas) por grupos (**Branches base**, **Tipos de tópico**, **Regras de conclusão**);
**+ Adicionar ▾** escolhe o tipo e os itens movem-se dentro do seu grupo. Ao contrário das outras páginas,
guarda um rascunho (a barra está nos dois separadores): uma barra fixa no fundo da página mostra **● Por guardar** (ou **Sem alterações**)
com **Guardar no ficheiro partilhado**, **Só para mim** e **Descartar alterações**, e fechar as Definições
com um rascunho por guardar pergunta primeiro.

## Ficheiros, variáveis de ambiente e a CLI

- Os ficheiros de definições são `config.toml` (definições comuns) e `tui.toml` (as
  definições de interface da UI de terminal) na pasta de configuração do seu SO.
  `gitpoulpi config path` imprime as suas localizações; `gitpoulpi config get <chave>`
  diz em que ficheiro está uma chave.
- O estado por repositório vive em `.gitpoulpi/repo-state.toml` dentro do
  repositório.
- `gitpoulpi config get <key>` e `gitpoulpi config set <key> <value>` leem e
  escrevem todas as definições.
- As variáveis de ambiente e as opções da linha de comandos têm prioridade sobre
  o ficheiro.

A [referência de configuração](config-reference.md) dá os pormenores.
