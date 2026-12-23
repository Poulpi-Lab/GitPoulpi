[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · **Italiano** · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop è GitPoulpi in una finestra nativa tutta sua. Non è un
prodotto separato: ha le stesse funzioni, gli stessi nomi, la stessa palette dei
comandi e le stesse scorciatoie dell'interfaccia del terminale, e dialoga con lo
stesso processo in background per sessione, quindi una modifica fatta dalla
finestra desktop, dall'interfaccia del terminale, dalla CLI o da un agente IA
(MCP) compare subito negli altri.

Tutto il resto di questa documentazione vale anche per la finestra desktop.
Questa pagina elenca solo ciò che le è proprio: come ottenerla, dove si trovano
le sue impostazioni, le convenzioni desktop che aggiunge e le poche funzioni del
terminale che lascia fuori. Dove un gesto o una schermata cambia davvero, le
altre pagine riportano una breve nota **Desktop** che rimanda qui.

## Cosa aggiunge all'interfaccia del terminale

![La finestra desktop su un repository: la barra laterale Refs, il grafo dei commit e le modifiche di lavoro con il modulo di commit](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/it/desktop-main.png)

La finestra mantiene il layout dell'interfaccia del terminale (schede, barra
degli strumenti, barra laterale Refs, Log, pannello destro, barra di stato) e
ogni comando, e aggiunge le convenzioni di un'applicazione desktop:

- **Una barra dei menu**: File, Modifica, Vista, Repository, Branch, Git,
  Hosting, Strumenti e Aiuto. Ogni voce è un comando della palette, con la sua
  scorciatoia a destra; i comandi di un gruppo stanno in un sottomenu che si
  apre accanto. Una voce che al momento non si può eseguire appare attenuata, e
  lasciandoci sopra il puntatore se ne vede il motivo. Per impostazione
  predefinita la barra resta nascosta finché non premi `Alt` o `F10`; `Alt` + la
  lettera sottolineata apre direttamente un menu. **Impostazioni > Aspetto >
  Barra dei menu** la tiene sempre visibile, o non la mostra mai. La colonna
  delle scorciatoie mostra solo combinazioni di tasti: un comando raggiungibile
  in un solo punto (un tasto della scheda di gestione, un doppio clic) non ne
  mostra nessuna, e lasciandoci sopra il puntatore si vede dove.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` e `Ctrl+0` (anche sul tastierino
  numerico) ridimensionano il testo dell'intera finestra; il menu Vista e la
  palette hanno le stesse righe. **Impostazioni > Aspetto > Zoom (%)** lo
  imposta da 50 a 300.
- **Il mouse ovunque**, con le forme del puntatore del sistema: una mano sui
  controlli, una barra a I dove il trascinamento seleziona testo, le forme di
  ridimensionamento su divisori e bordi delle colonne. Niente dipende dal
  supporto di un terminale.
- **Trascina e rilascia**: ref su ref, file tra le liste Unstaged e Staged,
  righe del piano di rebase e degli elenchi delle Impostazioni, schede della
  bacheca tra le colonne. Ciò che trascini segue il puntatore come una copia
  sbiadita di sé: la stessa pillola di ref, riga, scheda o intestazione di
  colonna.
- **Finestre di dialogo spostabili e ridimensionabili**: trascina una finestra
  dalla barra del titolo, ridimensiona quelle più grandi da uno qualsiasi dei
  quattro bordi e dei quattro angoli, e fai doppio clic sulla barra del titolo
  per riportare una finestra alla sua dimensione e al suo posto. L'equivalente
  da tastiera è lo stesso dell'interfaccia del terminale (`Ctrl+N` e poi `m`).
  Vedi
  [Spostare e ridimensionare le finestre](mouse-and-gestures.md#spostare-e-ridimensionare-le-finestre).
- **Selezione del testo** con il mouse nel diff, nel messaggio di commit dei
  dettagli del commit e nell'editor, copiata negli appunti di sistema con
  `Ctrl+C` (o `y` nel diff).
- **I pulsanti della finestra nella barra del titolo**: riduci a icona,
  ingrandisci e chiudi, e un pulsante **Palette** subito a sinistra di Ricerca
  globale che apre la palette dei comandi (`Ctrl+P`); la riga delle schede
  mantiene il suo elenco delle schede `…` ma non ha il pulsante `⌘`.
- **Font propri**: il font dell'interfaccia e quello a spaziatura fissa sono
  integrati nel programma, quindi per le icone non serve alcun Nerd Font né
  font emoji. Cinque parti della finestra (interfaccia, Log, barra laterale,
  dettagli, codice) possono avere ciascuna la propria famiglia, dimensione e
  peso.
- **Immagini disegnate dalla finestra**: il grafo dei commit, gli avatar degli
  autori e la vista immagine non hanno bisogno di alcun protocollo grafico del
  terminale.

![La barra dei menu mostrata con F10, con il menu Git aperto: ogni voce con la sua scorciatoia, le voci che ora non si possono eseguire in grigio](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/it/desktop-menu-bar.png)

Resta lo stesso approccio incentrato sulla tastiera: `?` elenca ogni tasto,
`Ctrl+P` trova ogni comando, `Ctrl+,` apre le Impostazioni.

![La palette dei comandi filtrata su «stage»](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/it/desktop-palette.png)

## Come ottenerla

Ogni release distribuisce GitPoulpi Desktop accanto al prodotto terminale, con
la stessa versione: un archivio di release per sistema (Windows x86_64, Linux
x86_64, macOS su Apple silicon e Intel), un installer Windows e un MSI,
`install.sh --product desktop` per Linux e macOS, e il pacchetto
`gitpoulpi-desktop` per Chocolatey, Scoop, apt e Homebrew (un cask),
`GitPoulpi.GitPoulpiDesktop` per winget e `gitpoulpi-desktop-bin` su AUR. La
tabella e i passaggi sono in [Installazione](installation.md#gitpoulpi-desktop).
Ognuno di questi installa la finestra con la propria copia del programma
`gitpoulpi`, accanto a un'installazione terminale (mai sopra di essa), e si
aggiorna attraverso il proprio canale come il prodotto terminale (vedi
[Aggiornamenti](updates.md)).

Ti serve quello che serve all'interfaccia del terminale (un `git` di sistema
2.34 o più recente, vedi [Cosa serve](installation.md#cosa-serve)), tranne il
terminale e il Nerd Font.

### Da crates.io

Con una toolchain Rust stabile e recente:

```
cargo install --locked gitpoulpi-desktop
```

Questo compila il programma `gitpoulpi-desktop` nella cartella `bin` di Cargo.
Non ha bisogno di nient'altro accanto: la finestra avvia da sé il proprio
processo in background. I launcher dell'interfaccia del terminale nelle sue
Impostazioni cercano `gitpoulpi` nella stessa cartella; `cargo install --locked
gitpoulpi-cli` lo mette lì. Su Linux la compilazione richiede i file di sviluppo
di xcb e xkbcommon (Debian e Ubuntu: `libxcb1-dev libxkbcommon-dev
libxkbcommon-x11-dev libwayland-dev libvulkan-dev libfontconfig-dev`). Per
aggiornare, esegui di nuovo lo stesso comando; il pannello degli aggiornamenti
lo mostra quando esce una nuova versione.

### Compilarla dai sorgenti

Ti serve anche una toolchain Rust stabile e recente. Poi, da un clone del
repository:

```
cd desktop
cargo build --release
```

Il programma è `desktop/target/release/gitpoulpi-desktop` (`.exe` su Windows).
Dalla radice del clone, `./build-desktop.sh` (Windows: `build-desktop`) fa lo
stesso e ne mostra la dimensione; `build-desktop-opti` e `build-desktop-custom`
producono le build ottimizzata e personalizzata (vedi
[Build personalizzate](custom-builds.md#la-finestra-desktop)).
La prima compilazione costruisce il toolkit dell'interfaccia grafica e richiede
diversi minuti. Il codice desktop ha un proprio workspace Cargo in `desktop/`,
quindi non fa parte della compilazione della cartella radice. Un programma
compilato dai sorgenti non si aggiorna da solo (vedi [Aggiornamenti](updates.md)).

## Primo avvio

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (o `--repo PATH`, la forma dell'interfaccia del terminale) è un
  repository o una cartella al suo interno; senza, la cartella corrente. La
  scheda che si apre segue le stesse regole dell'interfaccia del terminale (le
  impostazioni **Scheda di avvio** di
  [Impostazioni > Generali](settings.md#generali)).
- Una sola finestra: avviare di nuovo il desktop mentre una delle sue finestre
  è aperta (da un terminale, da un alias di comando o da un collegamento) apre
  la cartella come scheda di quella finestra, mostra la scheda se la cartella è
  già aperta, porta la finestra in primo piano e termina. Un avvio da un
  collegamento, o da una cartella fuori da qualsiasi repository, porta solo la
  finestra in primo piano. **Riutilizza la finestra aperta**
  (Impostazioni > Launcher, [`ui.reuse_window`](desktop-toml.md#ui-in-desktoptoml),
  attivo per impostazione predefinita) lo disattiva: ogni avvio apre allora una
  finestra propria.
- `-a`, `--add [PATH]` apre PATH (predefinito: la cartella corrente) come scheda
  della finestra aperta anche quando **Riutilizza la finestra aperta** è
  disattivato; se nessuna finestra è aperta, ne avvia una su quella cartella.
  `--no-raise` lascia la finestra dov'è, `--new-window` apre una finestra
  propria per quella volta.
- `-s`, `--session NAME` si unisce a un'altra sessione con nome, come fa
  `--session` per la CLI (vedi il [Riferimento della CLI](cli-reference.md));
  con una delle opzioni sopra, si usa solo una finestra di quella sessione.
- `--theme`, `--lane-theme` e `--lang` sostituiscono il tema, la tavolozza dei
  colori del grafo e la lingua solo per questa esecuzione. `-h` mostra le
  opzioni, `-V` la versione; un'opzione sconosciuta viene rifiutata con
  l'elenco.
- `--shortcut install|remove [launcher|desktop|startmenu]` crea o rimuove il
  collegamento della finestra, esattamente come **Impostazioni > Launcher**, e
  termina senza aprire una finestra. Gli installer lo usano; `launcher` (il
  valore predefinito) è il menu delle applicazioni, il menu Start o
  Applicazioni.
- Su macOS, aprire il bundle `GitPoulpi Desktop.app` dal Finder o dal Dock
  conta come un avvio da un collegamento (`--launcher`).

Su Windows la finestra passa in primo piano. Su Linux chiede all'ambiente
desktop di portarla in primo piano; a seconda del desktop, passa in primo
piano o viene solo segnalata come in attesa di attenzione. Si usano solo
finestre del desktop: un'interfaccia del terminale aperta non riceve mai la
scheda.

La finestra desktop non ha bisogno di nessun altro programma GitPoulpi: avvia da
sé il processo in background della sessione quando non ce n'è uno in
esecuzione. Il desktop e l'interfaccia del terminale sono due programmi
separati, ciascuno con i propri processi in background, quindi nessuno dei due
trova, porta in primo piano o arresta l'altro, anche quando entrambi vengono da
una stessa installazione o da una stessa copia dei sorgenti. Una CLI
`gitpoulpi` o un agente IA avviato dalla finestra desktop (un terminale o un
agente che essa apre) si unisce alla sessione del desktop, quindi ciò che fa
l'agente compare nella finestra; avviati altrove, lavorano con le sessioni
dell'interfaccia del terminale.

## La voce del launcher

**Impostazioni > Launcher** funziona come nell'interfaccia del terminale (vedi
[Impostazioni](settings.md#launcher)), con una differenza: i collegamenti creati
dalla finestra desktop avviano la finestra desktop.
**Launcher: Crea collegamento** e **Launcher: Crea collegamento sul desktop**
scrivono la voce propria del programma desktop, chiamata `GitPoulpi Desktop`
(`GitPoulpi Desktop (dev)` per un programma compilato da un clone dei sorgenti,
seguito da un numero quando un'altra installazione ha già quel nome; la riga
**Nome del launcher** di **Impostazioni > Launcher** la rinomina), nel launcher
delle applicazioni o nel menu Start e sul Desktop. La voce esegue direttamente
`gitpoulpi-desktop --launcher`, senza terminale, quindi le si applica
**Scheda di avvio dal launcher**. I suoi file hanno nomi propri, quindi i
collegamenti dell'interfaccia del terminale non vengono mai toccati. Su Linux la
voce porta la classe della finestra (`gitpoulpi-desktop`), così un dock
raggruppa la finestra sotto di essa. Come quella dell'interfaccia del terminale,
la voce segue da sola un programma spostato o un nuovo colore del polpo, a ogni
avvio. Il programma desktop ha il proprio colore del polpo: la riga **Colore del
polpo** delle sue Impostazioni e la sua finestra Informazioni lo impostano
(`desktop_logo_color`), e né il colore dell'interfaccia del terminale né quello
del desktop cambiano mai l'altro.

Gli alias dei comandi, la voce del PATH e il menu **Apri in GitPoulpi** del gestore
file appartengono all'installazione e avviano l'interfaccia del terminale,
come quando li si crea dalle Impostazioni dell'interfaccia del terminale.

## Impostazioni: un file condiviso, un file per interfaccia

La finestra desktop apre la stessa schermata Impostazioni dell'interfaccia del
terminale (stesse pagine, nomi, ricerca e righe della palette) e scrive in tre
file della stessa cartella di configurazione:

| File | Contiene | Scritto da |
|---|---|---|
| `config.toml` | Tutto ciò che è comune: repository, account e integrazioni, comportamento di git, IA, MCP, aggiornamenti, installazioni, strumenti esterni. | Entrambe le interfacce, la CLI. |
| `tui.toml` | Le impostazioni dell'interfaccia del terminale e le sue `[keybindings]`. | Solo l'interfaccia del terminale. |
| [`desktop.toml`](desktop-toml.md) | Le impostazioni dell'interfaccia della finestra desktop e le sue `[keybindings]`. | Solo la finestra desktop. |

Un'impostazione dell'interfaccia (lingua, tema, colori del grafo, layout,
colonne, visualizzazione di diff e immagini, date, scorciatoie...) ha quindi
**un valore per interfaccia**: cambiare il tema nella finestra desktop non
cambia quello dell'interfaccia del terminale, e viceversa. La classificazione di
ogni chiave è `KEY_HOME` in `crates/gitpoulpi-config/src/split.rs`.

- **Un primo avvio usa i valori predefiniti integrati.** `desktop.toml` non
  viene copiato da `tui.toml`: senza il file la finestra parte con la lingua
  **Auto** e il tema **Sistema** (`DesktopUiConfig::default()` in
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, che prende ogni valore
  predefinito condiviso da `UiConfig::default()` in
  `crates/gitpoulpi-config/src/schema/ui.rs`). Un valore predefinito è diverso
  da quello dell'interfaccia del terminale: **Avatar degli autori**
  ([`ui.avatars`](desktop-toml.md#ui-in-desktoptoml)) vale **grafo** (nell'interfaccia
  del terminale è disattivato). Un valore esplicito nel file ha la precedenza.
- **Terminal (16 colors) resta nell'interfaccia del terminale.** Quel tema
  (`terminal`) usa solo i 16 colori del terminale e in una finestra non è
  leggibile: la finestra desktop non lo elenca, e
  `gitpoulpi config set desktop.ui.theme terminal` lo rifiuta. Un
  `desktop.toml` o un `--theme` che lo nomina ancora riceve il tema
  predefinito **Sistema**; il file resta com'è.
- **Le modifiche fatte altrove si applicano entro un secondo**: da un editor di
  testo, dalla CLI o da un'altra finestra.
- **Dalla CLI**, le chiavi desktop si scrivono `desktop.ui.<chiave>`:
  `gitpoulpi config set desktop.ui.theme nord` scrive `desktop.toml`, e
  `gitpoulpi config path` ne mostra il percorso come `desktop_file`. La
  variabile `GITPOULPI_DESKTOP_UI_<KEY>` sostituisce una chiave per una sola
  esecuzione, come `GITPOULPI_UI_<KEY>` per l'interfaccia del terminale.
- **Scorciatoie**: **Impostazioni > Tastiera e mouse** modifica la tabella
  [`[keybindings]`](desktop-toml.md#keybindings) di `desktop.toml`, con la
  stessa sintassi e le stesse regole di quella dell'interfaccia del terminale
  (vedi [Scorciatoie da tastiera](keybindings.md#riassegnare-i-tasti)).
- `GITPOULPI_CONFIG_DIR` indirizza la finestra a un'altra cartella di
  configurazione, come per ogni programma GitPoulpi.

### Impostazioni che ha solo la finestra desktop

- **Barra dei menu** (Impostazioni > Aspetto): Sempre visibile, Alla pressione
  di Alt (predefinito: nascosta fino ad `Alt` o `F10`) oppure Mai (la palette
  dei comandi raggiunge comunque ogni comando). Chiave:
  [`ui.menu_bar`](desktop-toml.md#barra-dei-menu-e-zoom).
- **Zoom (%)** (Impostazioni > Aspetto): lo zoom dell'intera finestra, da 50 a
  300. Chiave: [`ui.zoom_percent`](desktop-toml.md#barra-dei-menu-e-zoom).
- **Caratteri** (Impostazioni > Aspetto): una famiglia, una dimensione e un
  peso per ciascuna delle parti interfaccia, Log, barra laterale, dettagli e
  codice. Chiavi: [`ui.font_<area>_*`](desktop-toml.md#caratteri).
- **Testo cinese, giapponese e coreano**: in queste tre lingue la finestra
  disegna i caratteri e la loro punteggiatura con un solo font della regione
  giusta, il primo installato tra quelli abituali del sistema (Microsoft YaHei,
  PingFang SC o Noto Sans CJK SC per il cinese, per esempio). Un carattere
  scelto in **Caratteri** viene sempre prima. Per ognuna di queste lingue
  GitPoulpi propone anche un carattere che la mostra bene: Noto Sans SC (8 MB),
  Noto Sans JP (5 MB) o Noto Sans KR (5 MB), da `raw.githubusercontent.com`
  (progetto Noto CJK, SIL Open Font License). È facoltativo. Una striscia sopra
  il Log lo propone una sola volta, come consiglio quando nessun carattere
  adatto è installato; nulla viene scaricato senza il tuo clic, e **No,
  grazie** viene ricordato. **Dettagli...** apre la spiegazione completa nelle
  Impostazioni. Una volta scaricato, viene prima dei caratteri del sistema. Lo
  usa solo GitPoulpi: non viene installato nel sistema. Su Windows e macOS
  disegna anche le lettere latine dell'interfaccia, e il codice mantiene i
  caratteri del sistema. **Impostazioni > Aspetto > Caratteri** e le righe
  `Caratteri:` della palette dei comandi permettono ancora di scaricare il
  carattere più tardi o di rimuoverlo. Il file viene verificato prima dell'uso
  e resta con la sua licenza in `~/.local/share/gitpoulpi/fonts` (Linux),
  `%APPDATA%\GitPoulpi\data\fonts` (Windows) o `~/Library/Application
  Support/GitPoulpi/fonts` (macOS). Su un computer senza rete, metti lì lo
  stesso file, dalla [versione Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  con il suo nome (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` o
  `NotoSansKR-Regular.otf`), e riavvia la finestra.
- **Spaziatura delle righe** e **Dimensione dei cerchi del grafo**
  (Impostazioni > Log e grafo): lo spazio tra due righe del Log e la dimensione
  dei cerchi del grafo. Chiavi:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#aspetto-del-log).
- **Aspetto dei commit di merge** (Impostazioni > Log e grafo): come il grafo
  disegna un commit di merge: Punto cerchiato (un piccolo punto circondato da
  un anello), Punto pieno (predefinito, un punto riempito con il colore della
  sua linea, un po' più grande dei cerchi piccoli) o Avatar (l'immagine
  dell'autore, come sugli altri commit, solo se **Avatar degli autori** è
  impostato su graph o grafo e autore; altrimenti il punto pieno). Gli altri commit non seguono
  questa impostazione: solo **Avatar degli autori** decide se mostrano
  l'immagine dell'autore. Chiave:
  [`ui.log_node_style`](desktop-toml.md#aspetto-del-log).
- **Aspetto dei commit** (Impostazioni > Log e grafo): come il grafo disegna un
  commit senza avatar, cioè tutti i commit tranne quelli di merge finché
  **Avatar degli autori** non è impostato né su graph né su grafo e autore:
  Anello (predefinito, un piccolo anello vuoto), Punto pieno (un piccolo punto
  riempito con il colore della sua linea, largo quanto l'anello) o Punto
  cerchiato (un piccolo punto circondato da un anello). Con **Avatar degli
  autori** su graph o grafo e autore, i commit mostrano invece l'immagine
  dell'autore; i commit di merge seguono **Aspetto dei commit di merge**.
  Chiave: [`ui.log_commit_style`](desktop-toml.md#aspetto-del-log).

![Impostazioni > Aspetto nella finestra desktop, con le righe Barra dei menu e Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/it/desktop-settings.png)

La finestra ricorda anche, in `[ui]` di `desktop.toml`, ciò che imposti
trascinando: la
[dimensione e la posizione della finestra, se è ingrandita, e se la barra laterale Refs e il pannello destro sono visibili e quanto sono larghi](desktop-toml.md#finestra-e-pannelli),
le
[larghezze delle colonne del Log e la colonna dei commit accanto a un diff](desktop-toml.md#colonne-del-log-e-colonna-dei-commit).
Le larghezze delle colonne del Log si possono anche conservare
[per repository](desktop-toml.md#repospath). Un valore fuori intervallo nel file
viene riportato nel suo intervallo. Ogni chiave, il suo valore predefinito e il
suo intervallo: [Riferimento di `desktop.toml`](desktop-toml.md).

### Impostazioni che la finestra desktop non mostra

Queste impostazioni esistono solo per via di ciò che è un terminale, quindi le
Impostazioni desktop le lasciano fuori (`offered_to()` in
`crates/gitpoulpi-app/src/settings/rows.rs`, a partire da
`TERMINAL_ONLY_SETTINGS` in `crates/gitpoulpi-app/src/surface.rs` e dalle
chiavi solo di `tui.toml` di `KEY_HOME`). [Impostazioni](settings.md) segna
ciascuna di esse con *(solo interfaccia del terminale)*.

| Pagina | Impostazioni |
|---|---|
| Launcher | Terminale dei collegamenti, Riapri in quel terminale con doppio clic |
| Agenti e MCP | Apri una finestra per gli agenti, Comando di avvio (custom) |
| Aspetto | Cursore di testo, Profondità colore |
| Log e grafo | Rendering del grafo, Protocollo immagini, Ridimensionamento delle colonne |
| Diff ed editor | Larghezza delle annotazioni del blame, Editor di merge: affiancato da (colonne) |
| Apri in | Segui la cartella della scheda attiva |
| Immagini | Senza protocollo immagini |
| Tastiera e mouse | Protocollo tastiera Kitty, Mouse attivo, Righe della rotella del mouse |

**Ridimensionamento delle colonne** sceglie solo come si afferra il bordo di
una colonna. Anche la finestra desktop ridimensiona trascinando le colonne del
Log, del Radar e della colonna dei commit, sempre con la presa **Linea**.

Poiché ogni riga della scheda **Generali** di **Tastiera e mouse** è
un'impostazione del terminale, la finestra desktop non elenca quella scheda: la
pagina si apre direttamente sulle sue **Scorciatoie da tastiera**. Lo stesso
vale per ogni scheda delle Impostazioni senza righe.

## Cosa resta nell'interfaccia del terminale

Alcuni comandi hanno senso solo in un terminale e mancano nella finestra
desktop, nei suoi menu e nella sua palette:

- **Scorrere un pannello in orizzontale** (`Alt+Left` / `Alt+Right` nella barra
  laterale Refs, nei dettagli del commit, nei file modificati e nelle modifiche
  in corso, e **Vista: Scorri il pannello a sinistra/destra**): i pannelli
  desktop accorciano i nomi lunghi con i puntini di sospensione e si
  ridimensionano invece trascinando il loro divisore.
- **Scheda: Esci e cd qui** e **Segui la cartella della scheda attiva**:
  lasciano la tua shell nella cartella del repository quando GitPoulpi si
  chiude, e una finestra desktop non ha una shell attorno. Vedi
  [Seguire la cartella della scheda attiva](following-the-tab-folder.md).
- Le impostazioni del terminale elencate sopra (profondità colore, protocollo
  della tastiera, cattura del mouse, protocolli immagini e il sostituto
  testuale delle immagini, forma del cursore di testo, il terminale che avvia il
  launcher).

Tutto il resto, dallo stage di singole righe al pannello di riscrittura della
cronologia, all'editor di merge, alle revisioni, al Radar e all'aiuto IA, c'è in
entrambe.

Un rifiuto che propone invece delle azioni (vedi [Azioni proposte invece di
rifiuti](log-and-history.md#azioni-proposte-invece-di-rifiuti)) apre il suo menu
sul pulsante **Push**, come nell'interfaccia del terminale. *Crea un branch
qui...* e *Scegli un altro nome...* chiedono il nome in una piccola finestra di
dialogo.

![Il diff di un file non in stage, con i pulsanti Stage dell'hunk e Scarta l'hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/it/desktop-diff.png)

## Gesti diversi

Le regole del mouse di [Mouse e gesti](mouse-and-gestures.md) valgono, con
queste differenze:

- **I menu a tendina delle Impostazioni scelgono con un solo clic**: un clic su
  una voce la sceglie e chiude l'elenco, anche nei menu a tendina che hanno un
  campo di ricerca.
- **Il puntatore cambia sempre forma**: non serve alcun supporto del terminale
  (le forme del puntatore dell'interfaccia del terminale dipendono dal
  terminale, vedi
  [Forma del puntatore del mouse](mouse-and-gestures.md#forma-del-puntatore-del-mouse)).
- **La copia va direttamente negli appunti di sistema**; la sequenza degli
  appunti del terminale (OSC 52) e i suoi limiti via SSH non si applicano.
- **I nomi lunghi vengono accorciati, non fatti scorrere**: dove l'interfaccia
  del terminale fa scorrere un pannello in orizzontale, trascina il divisore del
  pannello per vedere di più.
- **La digitazione passa per l'input di testo del sistema**, quindi i tasti
  morti e la composizione dei metodi di input funzionano nell'editor.
- **`Alt` e `F10`** mostrano la barra dei menu mentre è nascosta. Un tocco su
  `Alt` porta la tastiera sulla barra: le frecce si spostano, `Down` o `Enter`
  apre un menu, e `Esc` o un clic altrove la nasconde di nuovo. Con la barra dei
  menu impostata su Mai non fanno nulla.

## Sviluppatori

Come si compila, si avvia e si testa la finestra desktop è descritto in
[`desktop/README.md`](../../../desktop/README.md); la decisione di progetto è
l'[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
