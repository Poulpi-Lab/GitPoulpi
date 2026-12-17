[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · **Italiano** · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Riferimento della configurazione

Quale file di configurazione contiene cosa, dove si trovano i file e come viene scelto un valore. Ogni chiave, il suo valore predefinito e cosa fa sono nella pagina del suo file: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) e [`desktop.toml`](desktop-toml.md). Raramente serve modificare un file a mano: la [schermata Impostazioni](settings.md)
(`Ctrl+,`) li scrive mentre cambi le opzioni, e lo fa anche `gitpoulpi config set`.

## Due file: `config.toml` e `tui.toml`

Le impostazioni stanno in due file della stessa cartella.

| File | Contiene |
|---|---|
| `config.toml` | Tutto ciò che è comune a ogni modo di usare GitPoulpi: repository, account e integrazioni, comportamento di git, IA, MCP, aggiornamenti, installazioni, strumenti esterni e le poche chiavi `[ui]` elencate sotto [`[ui]` in `config.toml`](config-toml.md#ui-in-configtoml). |
| `tui.toml` | Le impostazioni dell'interfaccia del terminale: gran parte di `[ui]` (tema, layout, colonne, visualizzazione di diff e immagini, lingua, opzioni di mouse e terminale, ...), l'intera tabella `[keybindings]` e `merge.side_by_side_min_width`. Sono elencate sotto [`[ui]` in `tui.toml`](tui-toml.md#ui-in-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) e [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) ha un terzo file, [`desktop.toml`](desktop-toml.md), nella stessa cartella:
la propria copia delle chiavi `[ui]` di ciascuna interfaccia e di `[keybindings]`, più alcune chiavi
sue (dimensione della finestra, zoom, barra dei menu). Non legge né scrive mai `tui.toml`. Vedi
[Impostazioni: un file condiviso, un file per interfaccia](desktop.md#impostazioni-un-file-condiviso-un-file-per-interfaccia).

- **Come compare `tui.toml`.** GitPoulpi lo crea da solo, come copia delle
  impostazioni dell'interfaccia trovate in `config.toml`: all'avvio della TUI,
  se `config.toml` esiste, oppure alla prima modifica di un'impostazione
  dell'interfaccia. `config.toml` non viene mai modificato da questa operazione.
- **Una volta che esiste, è l'unica fonte** per le chiavi che possiede. Una chiave
  che non menziona prende il suo valore predefinito, non quello che un vecchio
  `config.toml` può ancora avere per essa. Per reimpostare una chiave così,
  rimuovila da `tui.toml`.
- **Un GitPoulpi più vecchio** installato accanto a questo continua a leggere il
  proprio `config.toml` completo. Un'impostazione cambiata dopo nella versione più
  vecchia non viene recepita da quella più nuova, e viceversa.
- **In quale file si trova una chiave.** `gitpoulpi config get <key>` stampa il file
  nel campo JSON `file` (con `--json`), `gitpoulpi config set <key> <value>` scrive
  in quel file, e `gitpoulpi config path` stampa `path` (`config.toml`) e
  `tui_file` (`tui.toml`). `gitpoulpi config get`, `set` e le variabili
  `GITPOULPI_UI_*` mantengono gli stessi nomi di chiave (`ui.theme`) qualunque
  file contenga la chiave; una variabile vince comunque su entrambi i file.
- **Installazioni.** L'aspetto di un'installazione diversa da quella principale
  resta nella sua voce `[installation.settings.<id>]` di `config.toml` (vedi
  [`[installation]`](config-toml.md#installation-una-voce-per-ogni-gitpoulpi-di-questa-macchina)).

## Dove si trova e come viene scelto un valore

| | |
|---|---|
| File | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), e `tui.toml` e `desktop.toml` accanto. `gitpoulpi config path` li mostra. |
| Un'altra cartella | `GITPOULPI_CONFIG_DIR=<dir>` sposta l'intera cartella di configurazione (i file, `sessions/`, i file delle porte del daemon): un'installazione portatile, un test, o un agente tenuto lontano dalle tue impostazioni. |
| Precedenza | valore predefinito integrato, poi `config.toml` (`tui.toml` per le chiavi che possiede), poi la variabile `GITPOULPI_*`, poi un flag da riga di comando. Vince il più alto. Un valore errato (una scelta scritta male nel file, una variabile non valida) è un errore, mai ignorato in silenzio. |
| Variabili | Metti la chiave in maiuscolo e trasforma i punti in trattini bassi: `general.auto_prune` diventa `GITPOULPI_GENERAL_AUTO_PRUNE`. Solo per le chiavi che GitPoulpi legge davvero (non quelle segnate *non usata* nelle pagine di [`config.toml`](config-toml.md) e [`tui.toml`](tui-toml.md), né elenchi come `ui.log_columns_hidden`). |
| Flag | `--backend git2\|system` imposta il backend di git principale (`git_backend.main`) di un daemon avviato da quel comando, qualunque cosa dicano i file. |
| Token e chiavi | Mai in questo file. I token di hosting e le chiavi API dell'IA vanno nel credential helper del sistema (Git Credential Manager, libsecret / `pass`, Keychain); il file contiene solo un riferimento (`token_ref`). Senza un helper, il salvataggio di un token fallisce con un messaggio e il token dura solo per la sessione. |

```
gitpoulpi config path                          # il file, e se esiste già
gitpoulpi config get general.auto_stash        # il valore, il livello da cui viene (default/file/env/flag) e se qualcosa lo legge
gitpoulpi --json config get ui                 # un'intera sezione
gitpoulpi config set general.auto_stash always # verificato sullo schema, poi scritto
```

`config set` mantiene il file snello (solo le chiavi impostate da qualcuno) e
conserva le chiavi di cui non gli è stato chiesto nulla, ma elimina i commenti.
Rifiuta elenchi e tabelle intere, tranne `keybindings.*` (più combinazioni
separate da spazi; vuoto = nessuna associazione). Modifica `[[profiles]]`,
`[[integrations]]` e `[[ai.profiles]]` in Impostazioni o a mano.

## Impostazioni per repository: `.gitpoulpi/repo-state.toml`

Conservato dentro il repository; la cartella si ignora da sola (un `.gitignore`
con `*`), quindi non compare mai come modifica. Scritto dalla TUI e dalla CLI;
raramente lo modifichi.

| Chiave | Cos'è | Si imposta con |
|---|---|---|
| `[preferences] encoding` | Sostituisce `git.default_encoding` qui | Impostazioni > Git e codifica |
| `[preferences] lfs_enabled` | Sostituisce `git.lfs_enabled` qui | Impostazioni > Git e codifica |
| `[preferences.git_backend]` | `main` e `[preferences.git_backend.operations]`: le scelte di backend di git proprie di questo repository, nella forma di [`[git_backend]`](config-toml.md#git_backend-quale-implementazione-fa-il-lavoro-di-git); prevalgono su quelle globali | Impostazioni > Git e codifica (**Backend di git**, quello principale) |
| `[preferences] profile` | L'id del `[[profiles]]` che firma i commit qui; assente significa `general.active_profile` | il combobox del profilo nella barra degli strumenti, **Repository: Cambia profilo...** |
| `[preferences] autocrlf`, `eol` | *Non ancora usate* | Impostazioni > Git e codifica |
| `[preferences] push_after_commit` | Fa il push del branch verso il suo upstream dopo ogni commit (disattivato se assente) | Impostazioni > Impostazioni specifiche del repository > Commit |
| `[preferences] skip_hooks_by_default` | La casella Salta gli hook del modulo di commit parte selezionata (disattivata se assente) | Impostazioni > Impostazioni specifiche del repository > Commit |
| `[preferences] squash_merge` | Il merge di un branch locale fa uno squash: mette in stage, nessun commit di merge (disattivato se assente) | Impostazioni > Impostazioni specifiche del repository > Opzioni del merge |
| `[preferences] template_apply`, `template_strip_comments` | Precompila un modulo di commit vuoto con il modello; rimuove le righe di commento `#` al momento del commit (entrambi disattivati se assenti) | Impostazioni > Impostazioni specifiche del repository > Modello di messaggio |
| `[preferences] conflict_detection` | Rilevamento proattivo dei conflitti per questo repository; se assente segue `general.conflict_detection` | Impostazioni > Impostazioni specifiche del repository > Prevenzione dei conflitti |
| `[preferences] conflict_base_branches` | I pattern dei Branch base propri del repository, uno per riga (ancora usati come **Lista propria**) | Impostazioni > Impostazioni specifiche del repository > Prevenzione dei conflitti |
| `[preferences] conflict_base_source` | Da dove vengono i Branch base: `default` (la lista predefinita globale), `list` (`conflict_base_list`) oppure `own` (`conflict_base_branches`). Se assente: i pattern propri quando ce ne sono, altrimenti la lista predefinita | Impostazioni > Impostazioni specifiche del repository > Prevenzione dei conflitti |
| `[preferences] conflict_base_list` | Il `[conflict_prevention.lists.<nome>]` che questo repository segue quando la sorgente è `list`; una lista eliminata ripiega sulla lista predefinita | Impostazioni > Impostazioni specifiche del repository > Prevenzione dei conflitti |
| `commit-template.txt` (un file accanto a `repo-state.toml`) | Il modello di commit; il `commit.template` di git punta a lui | Impostazioni > Impostazioni specifiche del repository > Modello di messaggio |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: le istruzioni IA di questo repository | Impostazioni > Impostazioni specifiche del repository > IA |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` per una singola azione qui | Impostazioni > Impostazioni specifiche del repository > IA |
| `default_remote` | Il remoto usato da Push/Pull/Fetch con un clic | menu dei remoti, `gitpoulpi remote default <name>` |
| `hosting_integration` | Il profilo `[[integrations]]` fissato qui | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Il progetto del provider che gli elenchi di PR / issue leggono, come `{ integration, project, filter }`. `filter` è facoltativo: una clausola extra nativa del provider (un frammento JQL di Jira, una condizione WIQL di Azure, nomi di liste di Trello) aggiunta in AND alla query dell'elenco; GitHub e GitLab la ignorano. | sezioni della barra laterale, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Sostituisce qui `git.merge_fast_forward`: `never`, `allowed` o `only` | Impostazioni > Impostazioni specifiche del repository > Opzioni dell'unione |
| `[preferences] default_push_targets` | I remoti a cui un nuovo branch fa push anche, copiati nel branch quando ottiene per la prima volta un upstream | Impostazioni > Impostazioni specifiche del repository > Git e codifica; vedi [Più remoti](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | I valori propri di questo repository per le chiavi di `[ai.review]` e `[ai.hosting_reply]`; le chiavi assenti ereditano quelle globali | Impostazioni > Impostazioni specifiche del repository > IA |
| `hosting_post_as`, `hosting_identity` | Il nome con cui i tuoi messaggi all'host sono pubblicati in questo repository (sostituisce `general.hosting_post_as`), e il login che GitPoulpi impara dal primo messaggio pubblicato con un token di bot quando non ne è impostato uno | Impostazioni > Impostazioni specifiche del repository > SSH e credenziali; vedi [Conversazioni](conversations.md#pubblicare-come) |
| `assignment_blocked` | Da GitPoulpi non si può assegnare nulla nelle issue e nelle pull request di questo repository | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Le etichette che sono le colonne della bacheca delle issue su un host senza workflow, nell'ordine della bacheca | il pulsante **Colonne** della bacheca |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Ciò che hai letto per ultimo di ogni conversazione (il resto è non letto), se gli eventi di sistema sono mostrati, e i commenti pubblicati da questa installazione (quelli che un bot può modificare o eliminare) | scritti dalla vista della conversazione |
| `reviews` | Lo stato locale della revisione nell'app per ogni richiesta: commenti in sospeso, file visti | scritto dalla vista della revisione |
| `ref_visibility` | Ref nascosti / in solo | barra laterale Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remoti nascosti dal grafo per intero (ogni branch, anche quelli recuperati in seguito) | il ⊙ e il menu del remoto, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Sezioni della barra laterale e cartelle di branch e tag compresse. `[folds]` contiene anche `status_folders` (cartelle compresse degli alberi di file non in stage / in stage) e `commit_folders` (cartelle compresse dell'albero dei file modificati di un commit, lo stesso per ogni commit), ciascuno limitato a 500 percorsi, scartando prima i più vecchi | la barra laterale, gli alberi di file |
| `pending_auto_stash` | Uno stash che GitPoulpi ha creato e non ha ancora rimesso a posto | scritto dal daemon; vedi [Auto-stash](log-and-history.md#auto-stash) |

## Altre variabili d'ambiente

| Variabile | Effetto |
|---|---|
| `GITPOULPI_CONFIG_DIR` | La cartella di configurazione (vedi sopra). |
| `GITPOULPI_TOKEN_<ID>` | Un token di hosting per il profilo `<ID>`, con precedenza su quello salvato (CI, uso occasionale). |
| `GITPOULPI_GIT` | L'eseguibile `git` da lanciare (predefinito: `git` nel `PATH`; su Windows il vero `mingw64\bin\git.exe` dietro lo shim `cmd\git.exe` di Git for Windows, che risparmia un processo per chiamata). |
| `GITPOULPI_LANG=fr` | La lingua dell'interfaccia, con precedenza su `ui.language` (qualsiasi valore di `ui.language`; `qps` è una pseudo-lingua per i traduttori). Un valore sconosciuto o vuoto viene ignorato. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Nessuna immagine, qualunque cosa dica la configurazione. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Suggerimenti sulla risoluzione delle immagini (dimensione della cella in pixel; sovracampionamento, predefinito 2, `1` risparmia CPU). |
| `GITPOULPI_NO_BROWSER=1` | Non avvia mai un browser web (l'URL viene comunque mostrato). |
| `GITPOULPI_TIMING=1` | Scrive i tempi delle richieste in `gitpoulpi-timing.log` nella cartella temporanea (rapporti sulle prestazioni). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Non attende `Enter` dopo l'uscita della TUI per un errore. |
