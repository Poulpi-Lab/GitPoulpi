[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · **Italiano** · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Riferimento di `desktop.toml`

Ogni chiave di `desktop.toml`, il suo valore predefinito e cosa fa: le impostazioni dell'interfaccia di [GitPoulpi Desktop](desktop.md). Dove si trova il file e come viene scelto un valore: [Riferimento della configurazione](config-reference.md). Le impostazioni comuni sono in [`config.toml`](config-toml.md); l'interfaccia del terminale tiene la propria copia delle impostazioni dell'interfaccia in [`tui.toml`](tui-toml.md).

Solo la finestra desktop scrive questo file. Senza di esso la finestra parte con i valori predefiniti integrati: il file non viene mai copiato da `tui.toml`. Dalla CLI le chiavi si scrivono `desktop.ui.<chiave>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` mostra il file come `desktop_file` e la variabile `GITPOULPI_DESKTOP_UI_<CHIAVE>` sostituisce una chiave per un solo avvio. Una modifica fatta dall'esterno (un editor di testo, la CLI) si applica entro un secondo.

Nelle tabelle, **Riavvio** significa che il valore viene letto all'avvio; tutto il
resto si applica subito (o al successivo aggiornamento, recupero o chiusura di
Impostazioni).

## `[ui]` in `desktop.toml`

Queste chiavi hanno gli stessi nomi, valori e significato che in `tui.toml`, e gli stessi valori predefiniti tranne `ui.avatars`. Ogni interfaccia tiene il proprio valore.

**Log e grafo**

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.theme` | `"system"` | Il tema dei colori: uno slug integrato (`gitpoulpi theme list` li elenca tutti), lo slug di un file in `<config>/themes/`, oppure `system` (GitPoulpi Dark o Light secondo l'aspetto del sistema, seguito in tempo reale). Il tema **Terminal (16 colors)** (`terminal`) dell'interfaccia del terminale non è offerto: un file che lo nomina riceve `system`. Vedi [Temi](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Tavolozza delle corsie: `theme` (segue il tema) o qualsiasi nome di tavolozza delle corsie. |
| `ui.graph_lane_background` | `"off"` | `off` o `row_tint` (una fascia tenue del colore della corsia dietro il grafo, più una barra sul suo bordo). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (solo con `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` e `right` disegnano una colonna. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: dove stanno i pulsanti lungo la barra degli strumenti. |
| `ui.toolbar_pr_pinned` | `true` | Il pulsante della pull request è fissato all'estremità della barra degli strumenti; `false` lo lascia scorrere con gli altri pulsanti. |
| `ui.statusbar_position` | `"bottom"` | `top` (sopra le schede dei repository) o `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` o `left` (una colonna sul bordo sinistro). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: una finestra di dialogo che hai spostato o ridimensionato mantiene il suo posto finché GitPoulpi resta aperto (predefinito), su disco per il prossimo avvio, oppure mai. |
| `ui.graph_show_stashes` | `true` | Una riga per stash nel Log. |
| `ui.ref_connector` | `true` | Una linea sottile da un'etichetta di ref al suo commit. |
| `ui.ref_tree` | `true` | Raggruppa branch e tag su `/` in cartelle nella barra laterale Refs. |
| `ui.tree_folders_first` | `true` | Nella vista ad albero dei pannelli dei file una cartella elenca le sottocartelle prima dei file; `false` mantiene l'ordine dei percorsi. |
| `ui.graph_ghost_ref` | `true` | La colonna Ref del Log mostra un'etichetta sbiadita con il branch a cui appartiene il commit sotto il puntatore, quando il commit non ha una ref propria. |
| `ui.reveal_on_ref_click` | `true` | Un singolo clic su una ref nel pannello Refs fa scorrere il Log fino al suo commit e fa lampeggiare la riga; la selezione non si sposta. |
| `ui.log_wip_counts_in_message` | `true` | Contatori delle modifiche WIP nel messaggio WIP mentre la colonna Modifiche è nascosta. |
| `ui.log_columns_layout` | `"fit"` | `fit`: ogni colonna visibile sta nel pannello e solo `message` si adatta. `scroll`: le colonne mantengono la loro larghezza e la tabella scorre in orizzontale quando è più larga del pannello. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vuoto | Le colonne del Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) mostrate e il loro ordine, scritti quando nascondi o trascini una colonna. `message` non si può nascondere. Le larghezze sono in [`ui.column_widths_px`](#colonne-del-log-e-colonna-dei-commit). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | vuoto | Le parti della [colonna dei commit](interface-tour.md#la-colonna-dei-commit) accanto a un diff, distinte da quelle del Log: le parti mostrate per nome (vuoto: corsie, messaggio, autore e data) e il loro ordine. `message` non si può nascondere. Le larghezze sono in [`ui.commit_column_widths_px`](#colonne-del-log-e-colonna-dei-commit). |
| `ui.sidebar_sections_hidden` | vuoto | Le sezioni del pannello sinistro che hai nascosto (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). Il valore predefinito per un repository senza una scelta propria. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (ogni repository tiene la propria scelta) o `global` (ogni repository mostra `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | La lingua dell'interfaccia: `auto` (la lingua del sistema, altrimenti inglese), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Immediato.** `GITPOULPI_LANG` e `--lang` la sostituiscono. |
| `ui.translate_git_terms` | `false` | `true`: il vocabolario git della lingua scelta invece delle parole inglesi. **Immediato.** |
| `ui.git_terms_english` | `false` | Solo ja, ko e zh-CN: le parole git inglesi invece della loro trascrizione. Nessun effetto finché `ui.translate_git_terms` è `true`. **Immediato.** |

**Avatar** (attivarli invia un hash SHA-256 delle email degli autori a Gravatar e
interroga il tuo account GitHub/GitLab collegato)

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (nel cerchio del commit del grafo; anche sui commit di merge con `ui.log_node_style = "avatar"`), `author` (nella colonna Autore), `both` (entrambi: il cerchio del commit e la colonna Autore), `off`. Il predefinito del desktop è `graph`; quello dell'interfaccia del terminale è `off`. Il vecchio `ui.show_avatars` (`true`) vale come `author` finché `ui.avatars` manca. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generato in locale) o `initials`. |
| `ui.author_tooltip_avatar` | `false` | Il tooltip dell'autore di una riga del Log mostra l'avatar dell'autore accanto al nome e all'indirizzo. Disattivato, solo il nome e l'indirizzo. Impostazioni > Aspetto > **Mostra l'avatar nel tooltip dell'autore**. |

**Visualizzazione del diff e dell'editor**

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` o `split`. |
| `ui.diff_hunks_only` | `true` | `false` mostra l'intero file con le modifiche al loro posto. |
| `ui.diff_whitespace_glyphs` | `false` | WS: disegna uno spazio come `·`, una tabulazione come `→` e il fine riga come `¬`, in un colore tenue. Una copia dà sempre il testo reale. |
| `ui.diff_ignore_whitespace` | `false` | Ignora gli spazi (il menu `...` della barra del diff, `Shift+S`): le modifiche che differiscono solo negli spazi si mostrano come righe invariate. Il vecchio `ui.diff_show_whitespace` a `false` si legge qui come `true` finché questa chiave manca; la vecchia chiave non viene mai riscritta e non attiva mai i simboli. |
| `ui.diff_word_wrap` | `false` | Manda a capo le righe lunghe del diff. |
| `ui.diff_intraline` | `true` | Colora le parole cambiate di una riga cambiata con uno sfondo più marcato. |
| `ui.minimap` | `false` | Una minimappa accanto alla barra di scorrimento del diff e dell'editor. |
| `ui.input_color` | `"theme"` | Sfondo dei campi di testo: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Il colore `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Il compositore di commit con IA si apre con i file di ogni proposta `expanded` o `collapsed`. |
| `ui.blame_side` | `"right"` | Su quale lato della vista Blame sta la colonna delle annotazioni: `right` o `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request su GitHub, merge request su GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Nasconde il chip della barra degli strumenti con l'ultima richiesta del branch attivo quando è chiusa o ne è avvenuto il merge; al suo posto compare il chip attenuato «+ PR». |

Gli interruttori del diff che cambi dentro un diff vengono salvati qui subito.

**Date**: `ui.date_format` (`"YYYY-MM-DD"`, la colonna della data di Blame / Cronologia del file),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, la colonna Data del Log) e
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, i dettagli del commit). I token sono
quelli di [`tui.toml`](tui-toml.md#ui-in-tuitoml). `ui.date_locale` (`"system"`, il
predefinito, o `"english"`) mantiene in inglese i nomi dei mesi e dei giorni qualunque
sia la lingua.

**Agenti e finestre**

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | La finestra accetta `ui show` / `ui propose` dagli agenti. Vedi [MCP e agenti](mcp-and-agents.md#mostrare-le-cose-allutente). |
| `ui.reuse_window` | `true` | **Riutilizza la finestra aperta** (Impostazioni > Launcher). Avviare di nuovo il desktop mentre una delle sue finestre è aperta apre la cartella come scheda di quella finestra e porta quella finestra in primo piano. Disattivato: ogni avvio apre una nuova finestra. `gitpoulpi-desktop --add` usa sempre la finestra aperta. |

**Immagini**

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.image_view` | `true` | Mostra un file binario che è un'immagine come immagine nella vista Diff e nella vista File. |
| `ui.image_view_max_mib` | `32` | Le immagini più grandi (MiB, da 1 a 1024) non vengono decodificate; al loro posto compare una scheda informativa. |
| `ui.image_view_max_unit` | `"auto"` | L'unità in cui Impostazioni mostra il limite: `mib`, `gib` o `auto`. Solo visualizzazione. |
| `ui.image_view_pixelated_from` | `"2x"` | Lo zoom da cui l'ingrandimento mostra pixel quadrati invece di sfumare: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | I pannelli prima e dopo condividono zoom e posizione di scorrimento. |

**Conservate ma non lette dalla finestra desktop**: `ui.graph_colorization` (accettata al
caricamento, nulla la legge) e `ui.tab_dir_follow` (seguire la cartella della scheda
richiede una shell attorno a GitPoulpi, che una finestra desktop non ha).

## Chiavi solo del desktop

Queste chiavi `[ui]` esistono solo in `desktop.toml`. Dimensioni e posizioni sono in
pixel logici (scalano con lo zoom). Un valore fuori intervallo nel file viene riportato
nel suo intervallo alla lettura; `gitpoulpi config set desktop.ui.<chiave>` invece lo
rifiuta.

### Barra dei menu e zoom

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: sempre visibile. `auto`: nascosta finché non premi `Alt` o `F10` (un tocco su `Alt` la mostra con la tastiera sopra). `never`: mai mostrata, `Alt` e `F10` non fanno nulla, la palette dei comandi raggiunge comunque ogni comando. Impostazioni > Aspetto > **Barra dei menu**. |
| `ui.zoom_percent` | `100` | Lo zoom dell'intera finestra (scala dell'interfaccia e dimensione del carattere), da 50 a 300. `Ctrl+Plus`, `Ctrl+Minus` e `Ctrl+0` lo cambiano. Impostazioni > Aspetto > **Zoom (%)**. |

### Caratteri

Cinque parti della finestra hanno un carattere proprio, ciascuna con tre chiavi:
`ui.font_<area>_family`, `ui.font_<area>_size` e `ui.font_<area>_weight`, dove
`<area>` è una delle parole qui sotto. Sono in Impostazioni > Aspetto, sotto
**Caratteri**, e si applicano subito. Una chiave mancante è il valore
predefinito. Un valore che non si può leggere (un peso che non è una delle
cinque parole, una dimensione che non è un numero o è fuori dal suo intervallo,
una famiglia vuota o su più righe) è anch'esso il valore predefinito, senza
toccare il resto del file; `gitpoulpi config set` invece lo rifiuta. Una famiglia
non installata su questo computer viene disegnata con il carattere integrato.

| Area | Cosa copre | Dimensione predefinita | Dimensioni |
|---|---|---|---|
| `ui` | La barra degli strumenti, i menu, le schede, le finestre di dialogo, le Impostazioni e la riga di stato: il testo base della finestra, da cui si calcolano le etichette più piccole | `16` | da 12 a 22 |
| `log` | Le righe del Log (Messaggio, Autore, Data, SHA) e le sue intestazioni di colonna | `13` | da 10 a 18 |
| `sidebar` | Il pannello Refs e gli elenchi del pannello destro (il loro testo base) | `16` | da 12 a 22 |
| `details` | I dettagli e il messaggio del commit selezionato (il testo del messaggio) | `13` | da 10 a 20 |
| `code` | Diff, viste dei file, l'editor e l'editor di merge (a spaziatura fissa; le righe crescono con il testo) | `12` | da 9 a 24 |

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Una famiglia di caratteri installata su questo computer; vuota è il carattere integrato (Adwaita Sans, JetBrains Mono per `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | vedi sopra | La dimensione in pixel logici con zoom al 100 % (lo zoom la scala). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` o `bold`. Il testo che è in grassetto per un motivo (un titolo, il branch corrente) resta in grassetto. |

### Aspetto del Log

In Impostazioni > Log e grafo; si applicano subito. Un valore che non si può
leggere è il valore predefinito.

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | Lo spazio tra due righe del Log: `compact` (righe da 22 px), `comfortable` (4 px in più) o `spacious` (8 px in più). Il testo, le corsie e i cerchi del grafo e i connettori dei ref restano centrati. Impostazioni > Log e grafo > **Spaziatura delle righe**. |
| `ui.log_node_size` | `"normal"` | La dimensione dei cerchi del grafo e degli avatar al loro interno: `small`, `normal` o `large`. Un cerchio non supera mai la sua riga: uno grande ottiene la sua dimensione piena con una spaziatura più ampia. Impostazioni > Log e grafo > **Dimensione dei cerchi del grafo**. |
| `ui.log_node_style` | `"dot"` | Come il grafo disegna un commit di merge: `ringed` (un piccolo punto circondato da un anello), `dot` (un punto riempito con il colore della sua linea, un po' più grande dei cerchi piccoli) o `avatar` (l'immagine dell'autore, come sugli altri commit, solo finché `ui.avatars` è `graph` o `both`; altrimenti `dot`). Gli altri commit non seguono questa impostazione: solo `ui.avatars` decide se mostrano un'immagine. I valori precedenti si leggono ancora: `dots` e `large_dots` come `dot`, `avatars` come `avatar`. Impostazioni > Log e grafo > **Aspetto dei commit di merge**. |
| `ui.log_commit_style` | `"ring"` | Come il grafo disegna un commit senza avatar, cioè tutti i commit tranne quelli di merge finché `ui.avatars` non è né `graph` né `both`: `ring` (un piccolo anello vuoto), `dot` (un piccolo punto riempito con il colore della sua linea, largo quanto l'anello) o `ringed` (un piccolo punto circondato da un anello). Con `ui.avatars = "graph"` o `"both"` i commit mostrano invece l'immagine dell'autore; i commit di merge seguono `ui.log_node_style`. Impostazioni > Log e grafo > **Aspetto dei commit**. |

### Finestra e pannelli

Scritte quando sposti, ridimensioni o massimizzi la finestra, o trascini un divisore.

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | La dimensione della finestra, da 900 x 560 fino a 16000 x 16000. **Riavvio.** |
| `ui.window_x`, `ui.window_y` | assenti | L'angolo in alto a sinistra della finestra, da -32000 a 32000. Assenti: la posiziona il gestore delle finestre. **Riavvio.** |
| `ui.window_maximized` | `false` | La finestra si apre massimizzata. **Riavvio.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Se la barra laterale Refs e il pannello destro sono mostrati. |
| `ui.left_pane_width` | `260` | La larghezza della barra laterale Refs, da 180 a 520. |
| `ui.right_pane_width` | `380` | La larghezza del pannello destro, da 280 a 760. |

### Colonne del Log e colonna dei commit

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | La colonna Ref del Log, da 64 a 420. |
| `ui.column_widths_px.graph_w` | `180` | La colonna Grafo, da 48 a 700. |
| `ui.column_widths_px.author_w` | `130` | La colonna Autore, da 72 a 400. |
| `ui.column_widths_px.date_w` | `132` | La colonna Data, da 124 a 240. |
| `ui.column_widths_px.sha_w` | `72` | La colonna SHA, da 72 a 160. |
| `ui.column_widths_px.message_w` | assente | La colonna Messaggio nel layout `scroll` del Log, da 80 a 4000, una volta trascinata o adattata lì; assente, prende ciò che le altre lasciano. Il layout `fit` la ignora. |
| `ui.commit_column` | `"auto"` | La colonna dei commit accanto a una vista di diff, di file o di blame: `auto` (mostrata quando la finestra è abbastanza larga), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Quale elenco mostra: `file` (i commit del file aperto) o `all` (tutti i commit, con il grafo). |
| `ui.commit_column_widths_px` | vuoto | Le larghezze trascinate delle parti della colonna dei commit, per nome (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), da 24 a 800; una parte omessa è automatica e un nome sconosciuto viene scartato. |

La colonna Messaggio prende ciò che le altre lasciano, tranne nel layout
`scroll` una volta dimensionata. `ui.column_widths_px` contiene le larghezze di
un repository che non ha le proprie (vedi sotto).

## `[repos."<path>"]`

Ciò che la finestra ricorda per ogni repository, sotto il percorso del repository:
`column_widths_px` (le stesse cinque chiavi di [`ui.column_widths_px`](#colonne-del-log-e-colonna-dei-commit),
con gli stessi limiti), le larghezze delle colonne del Log proprie del repository. Senza di
esse il repository usa `ui.column_widths_px`. Non raggiungibile da `gitpoulpi config get|set`.

## `[keybindings]`

Le scorciatoie proprie della finestra desktop; Impostazioni > Tastiera e mouse (la sua
scheda **Scorciatoie da tastiera**) le modifica. Sintassi e regole sono quelle di
`tui.toml`: `[keybindings.<context>] <action> = "<chord>"`, una lista per le
alternative, `[]` per togliere l'assegnazione, e rimuovere una riga ripristina i
predefiniti.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Contesti, identificativi delle azioni, predefiniti e conflitti: [Scorciatoie da tastiera](keybindings.md#riassegnare-i-tasti).
