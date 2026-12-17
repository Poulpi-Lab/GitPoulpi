[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · **Italiano** · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Riferimento di `tui.toml`

Ogni chiave di `tui.toml`, il suo valore predefinito e cosa fa: le impostazioni dell'interfaccia del terminale. Dove si trova il file, come compare e come viene scelto un valore: [Riferimento della configurazione](config-reference.md). Le impostazioni comuni sono in [`config.toml`](config-toml.md).

Nelle tabelle, **Riavvio** significa che il valore viene letto all'avvio; tutto il
resto si applica subito (o al successivo aggiornamento, recupero o chiusura di
Impostazioni).

## `[ui]` in `tui.toml`

**Log e grafo**

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (un'immagine dove il terminale può disegnarla, caratteri altrove), `image`, `text`. **Riavvio.** |
| `ui.image_protocol` | `"auto"` | Come le immagini (grafo, avatar) arrivano al terminale: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = protocollo Kitty in kitty, Ghostty, iTerm2 3.7.7 o successivo e in un herdr con `kitty_graphics = true`; protocollo iTerm2 in WezTerm e Rio (trasparenza fusa), nelle versioni precedenti di iTerm2 e in mintty (sfondo opaco); sixel (la colonna del grafo e gli avatar) in Windows Terminal, foot, Tabby, Konsole, mlterm, in tmux quando il terminale sottostante accetta sixel e in ogni terminale le cui risposte all'avvio nominano sixel (un xterm avviato con `-ti vt340`, un terminale di VS Code con le immagini attive); caratteri in zellij, screen e terminali sconosciuti. In tmux, le immagini kitty richiedono qui `kitty` più `allow-passthrough on` ([Multiplexer](multiplexers.md)). Dove lo pseudo-terminale del terminale perde o sposta le immagini (WezTerm 20240203, Rio e mintty su Windows) usa `ui.graph_renderer = "text"` ([Scegliere un terminale](terminals.md#windows)). **Riavvio.** |
| `ui.theme` | `"system"` | Il tema di colori: uno slug integrato (`gitpoulpi theme list` li elenca tutti), lo slug di un file in `<config>/themes/`, oppure `system` (segue lo sfondo chiaro o scuro del terminale, rilevato all'avvio; il vecchio valore `default` significa lo stesso). `config set` rifiuta i nomi sconosciuti. Vedi [Temi](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Palette delle corsie: `theme` (segue il tema) o il nome di una palette di corsie: `gitpoulpi`, `light`, `material`, `serie`, e le palette degli altri temi. |
| `ui.graph_lane_background` | `"off"` | `off` o `row_tint` (una leggera fascia del colore della corsia dietro il grafo, più una barra al suo bordo). **App: Attiva/disattiva tinta righe del grafo** (`Ctrl+N Shift+Y`) lo commuta; **App: Cambia tema colori del grafo...** (`Ctrl+N Shift+T`) sceglie `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (solo con `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` e `right` disegnano una colonna; una finestra sotto le 80 colonne torna a `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: se una finestra che hai spostato o ridimensionato (trascina la barra del titolo o i bordi, oppure `Ctrl+N m`) mantiene la sua posizione. Un'unica impostazione per tutte le finestre (ognuna conserva la propria posizione e dimensione): fino alla chiusura di GitPoulpi (predefinito), su disco per il prossimo avvio (tutte le finestre nell'unico `dialog_geometry.txt` nella cartella dei dati), oppure per niente (ogni finestra si apre nella posizione e con la dimensione predefinite). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: dove stanno i pulsanti lungo la barra (sinistra, centro, destra di una riga; alto, centro, basso di una colonna). |
| `ui.toolbar_pr_pinned` | `true` | Il pulsante della pull request è fissato all'estremità della barra degli strumenti; `false` lo lascia scorrere con gli altri pulsanti. |
| `ui.statusbar_position` | `"bottom"` | `top` (sopra le schede dei repository) o `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (l'ultima riga della finestra, sotto la barra di stato) o `left` (una colonna al bordo sinistro; sotto le 80 colonne resta in alto). |
| `ui.graph_show_stashes` | `true` | Una riga per ogni stash nel Log. |
| `ui.ref_connector` | `true` | Una linea sottile da un'etichetta di ref al suo commit. |
| `ui.column_resize` | `"line"` | Come si afferra il bordo di una colonna nel Log, nel Radar e nella colonna dei commit delle viste diff, file e blame. `line`: ogni bordo è uno spazio di una cella con un piccolo segno nell'intestazione; mentre il puntatore è sul bordo, nell'intestazione o in qualsiasi punto della tabella, viene disegnata una linea sottile d'accento su tutta l'altezza e un trascinamento da qualsiasi punto di essa ridimensiona. `header`: nessuno spazio e nessun segno; il primo carattere della cella d'intestazione dopo il bordo si accende e un trascinamento da lì ridimensiona (solo dall'intestazione). I tasti di dimensionamento da tastiera e le voci della palette sono gli stessi nelle due modalità. |
| `ui.ref_tree` | `true` | Raggruppa branch e tag in cartelle sul carattere `/` nella barra laterale Refs (`y` lo commuta). |
| `ui.tree_folders_first` | `true` | Nella vista ad albero dei pannelli dei file (Modifiche, dettagli, confronto) una cartella elenca le sottocartelle prima dei file; `false` mantiene il semplice ordine dei percorsi. L'elenco piatto non cambia (Impostazioni > Log e grafo). |
| `ui.graph_ghost_ref` | `true` | La colonna Ref del Log mostra una pillola sbiadita con il nome del branch (altrimenti il branch remoto) a cui appartiene un commit evidenziato, quando il commit non ha un ref proprio e la colonna ha spazio; mai un tag. Un branch eliminato viene dedotto dall'oggetto del commit di unione che lo ha unito e disegnato barrato. Passando sulla pillola se ne vede il tipo. |
| `ui.reveal_on_ref_click` | `true` | Un singolo clic su un ref (branch, tag, branch remoto, stash) nel pannello Refs scorre il Log fino al suo commit e fa lampeggiare la riga; la selezione del commit non si sposta. |
| `ui.log_wip_counts_in_message` | `true` | I conteggi delle modifiche WIP nel messaggio WIP mentre la colonna Changes è nascosta. |
| `ui.sidebar_sections_scope` | `"repository"` | Di chi è la scelta delle sezioni del pannello sinistro: `repository` (ogni repository ha la propria, con `ui.sidebar_sections_hidden` come valore predefinito) oppure `global` (ogni repository mostra `ui.sidebar_sections_hidden` e una modifica viene scritta lì). Passare dall'uno all'altro non fa perdere nessuno dei due insiemi: finché `global` è attivo, le scelte dei singoli repository restano nei loro file di stato. Impostazioni: *Sezioni della barra laterale*. |
| `ui.sidebar_sections_hidden` | vuoto | Le sezioni della barra laterale che hai nascosto (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), scritte dal menu del clic destro della barra o dalla palette. Almeno una sezione esistente resta sempre visibile. È il valore predefinito: ogni repository può nascondere le proprie sezioni (salvate nel suo file di stato) e questa chiave vale per un repository senza scelta propria; la scrive *Usa per tutti i repository*. |
| `ui.log_columns_layout` | `"fit"` | Come il Log dispone le sue colonne. `fit`: ogni colonna visibile sta esattamente nel pannello e solo `message` si adatta; quando il pannello è stretto cedono intere colonne. `scroll`: le colonne mantengono le loro larghezze (anche `message`), nessuna cede, e la tabella scorre lateralmente quando è più larga del pannello. |
| `ui.log_column_widths_scroll` | vuoto | Obsoleta: le larghezze delle colonne del Log sono ora per repository, nel suo `repo-state.toml` (`[log_columns]`, mappe `fit` e `scroll`, nome -> celle; `scroll` può contenere `message`, `fit` mai). Un repository senza larghezze salvate usa le obsolete `ui.log_column_widths` / `ui.log_column_widths_scroll` se le hai, altrimenti viene adattato al suo contenuto alla prima apertura. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vuoto | Le colonne del Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) mostrate e il loro ordine, scritte quando nascondi o trascini una colonna; condivise da ogni repository. `message` non può essere nascosta. `ui.log_column_widths` è obsoleta (vedi sopra). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | vuoto | Le parti della [colonna dei commit](interface-tour.md#la-colonna-dei-commit) accanto a un diff, a sé stanti e separate da quelle del Log: le parti mostrate per nome (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; vuoto significa corsie, messaggio, autore e data), il loro ordine da sinistra a destra con gli stessi nomi (vuoto è l'ordine appena elencato; un nome omesso segue in quell'ordine) e le larghezze trascinate in celle per parte (una parte omessa è automatica), scritte quando scegli, sposti o dimensioni le parti. `message` non si può nascondere. Un file di sessione scritto prima che queste chiavi esistessero viene letto una volta al loro posto. |
| `ui.language` | `"auto"` | La lingua dell'interfaccia: `auto` (la lingua del sistema, altrimenti inglese), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Immediato.** `GITPOULPI_LANG` la sostituisce. Una lingua non presente in questa build mostra l'inglese. Anche **App: Cambia lingua...** (`Ctrl+N l`) la imposta, con anteprima in tempo reale. L'output di CLI e MCP resta in inglese. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... restano in inglese in ogni lingua. `true`: il vocabolario git della lingua scelta (in francese "remiser", "étiquette", "valider"...). **Immediato.** |
| `ui.git_terms_english` | `false` | Solo ja, ko e zh-CN: mostra le parole git inglesi (stage, unstage, staged, unstaged...) invece della loro trascrizione. Nessun effetto finché `ui.translate_git_terms` è `true`. **Immediato.** |
| `ui.mouse_enabled` | `true` | `false` lascia il mouse (e la selezione del testo) al terminale. **Riavvio.** |
| `ui.mouse_scroll_lines` | `3` | Righe del Log per scatto della rotella, da 1 a 20. **Riavvio.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` chiede al terminale il protocollo tastiera di kitty (così arrivano `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N`; solo Unix, tmux non risponde mai: vedi [Multiplexer](multiplexers.md#tmux)); `off` non lo chiede mai. **Riavvio.** |

**Avatar** (disattivati per impostazione predefinita; attivarli invia a Gravatar un
hash SHA-256 delle email degli autori e interroga il tuo account GitHub/GitLab
collegato)

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (nel cerchio del commit del grafo a immagine), `author` (nella colonna Author), `both` (entrambi: il cerchio del commit e la colonna Autore), `off`. Il vecchio `ui.show_avatars` (`true`) vale ancora come `author` finché `ui.avatars` è assente. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (generata in locale) o `initials`. Su un terminale senza protocollo di immagini si usa sempre il badge con le iniziali. |
| `ui.author_tooltip_avatar` | `false` | `true` mostra l'avatar dell'autore nel tooltip della cella Autore del Log (e dell'immagine nel grafo), accanto a nome ed e-mail; dove il terminale non sa disegnare immagini, l'avatar di riserva al suo posto. Nessun effetto finché `ui.avatars` è `off`. |

**Diff ed editor**

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` o `split` (`m` in un diff). |
| `ui.diff_hunks_only` | `true` | `false` mostra l'intero file con le modifiche al loro posto (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): disegna uno spazio come `·`, una tabulazione come `→` e il fine riga come `¬`, in un colore tenue, sulle righe del diff e della vista File. Una copia dà sempre il testo reale. |
| `ui.diff_ignore_whitespace` | `false` | Ignora gli spazi (il menu `⋯` della barra del diff, `Shift+S`): una riga eliminata e la riga aggiunta in cui si è trasformata, uguali una volta tolti gli spazi, si mostrano come un'unica riga invariata, e un hunk senza altre modifiche scompare. Disattivato: le modifiche di soli spazi si vedono. |
| `ui.diff_word_wrap` | `false` | Manda a capo le righe lunghe del diff (`w`; Impostazioni > Diff ed editor). |
| `ui.diff_intraline` | `true` | Colora con uno sfondo più marcato le parole modificate di una riga modificata (palette `Diff: Attiva/disattiva l'evidenziazione delle parole modificate`; Impostazioni > Diff ed editor). |
| `ui.minimap` | `false` | Una minimappa accanto alla barra di scorrimento del diff e dell'editor (`M`). |
| `ui.text_cursor` | `"terminal"` | Dove si mostra il punto di inserimento di un campo di testo attivo: `terminal` ci mette il cursore del terminale stesso (una barra lampeggiante, così le impostazioni del cursore del terminale e la finestra dei candidati di un metodo di input lo seguono; nascosto quando nessun campo ha la tastiera e ripristinato al tuo stile di cursore all'uscita), `drawn` disegna il glifo del cursore di GitPoulpi e tiene nascosto il cursore del terminale. Immediato. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` o `16`: con quanti colori disegnare. `auto` è truecolor tranne su Apple Terminal (256), sulla console Linux (16) e sui terminali `*-256color` senza `COLORTERM` (256). Immediato. Vedi [Temi](themes.md). |
| `ui.input_color` | `"theme"` | Sfondo dei campi di testo: `theme` (quello del tema), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | Il colore `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Il compositore di commit IA si apre con i file di ogni proposta `expanded` (espansi) o `collapsed` (compressi). |
| `ui.blame_side` | `"right"` | Quale lato della vista Blame ospita la colonna di annotazioni (avatar, autore, età, riepilogo): `right` (predefinito) o `left`. |
| `ui.blame_width` | `46` | Larghezza della colonna di annotazioni di Blame in celle (da 24 a 90). Trascina il suo bordo o premi `<` / `>` nella vista; la nuova larghezza è salvata qui. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request su GitHub, merge request su GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Nasconde il chip della barra degli strumenti con l'ultima pull request o merge request del branch attivo quando è chiusa o ne è avvenuto il merge; al suo posto compare il chip attenuato «+ PR» (avvia una nuova richiesta), come se il branch non ne avesse una. `false`: il chip mostra sempre l'ultima richiesta, qualunque sia il suo stato. |

Le opzioni del diff che cambi dentro un diff vengono salvate qui subito e usate da
ogni diff aperto in seguito.

**Date**: `ui.date_format` (`"YYYY-MM-DD"`, la colonna data di Blame / Cronologia del file),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, la colonna Data del Log) e
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, i dettagli del commit, il
tooltip della data e *Copia > Data*). Token: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (giorno della settimana, esteso / abbreviato) `HH` `mm` `ss`; tutto
il resto viene copiato così com'è. I nomi dei mesi e dei giorni seguono
`ui.language`, e un mese scritto dopo il numero del giorno è in forma genitiva
dove la lingua ce l'ha (russo, ucraino, polacco, ceco). Una sequenza `D MMMM YYYY`
è scritta con l'anno per primo in giapponese, cinese e coreano (`2024年3月5日`).
`ui.date_locale` (`"system"`, il predefinito, oppure `"english"`) mantiene i nomi
in inglese qualunque sia la lingua.

**Agenti, terminali e cartella della scheda**

| Chiave | Predefinito | Valori ed effetto |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | La finestra accetta del tutto `ui show` / `ui propose` dagli agenti (Impostazioni > Agenti e MCP > *Consenti agli agenti IA di pilotare la vista*). Disattivato, nessun agente la raggiunge. Vedi [MCP e agenti](mcp-and-agents.md#mostrare-le-cose-allutente). |
| `ui.launch` | `"off"` | Se un agente può aprire una finestra di GitPoulpi quando non ce n'è nessuna aperta: `off`, un preset (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) oppure `custom`. |
| `ui.launch_command` | `""` | Il modello `custom`: `{repo}`, `{session}`, `{gitpoulpi}`. Suddiviso in argomenti, senza shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (la riga delle schede offre *Esci e cd qui*) oppure `auto` (ogni uscita cambia la cartella della shell, e una nuova scheda esegue la voce *Apri in* predefinita). Vedi [Seguire la cartella della scheda](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | Il terminale in cui i collegamenti del desktop (Impostazioni > Launcher) e la riapertura su Windows avviano GitPoulpi. `auto` sceglie tra quelli installati (Windows: Windows Terminal, altrimenti WezTerm, Alacritty, la console semplice; Linux: `xdg-terminal-exec`, altrimenti il primo terminale trovato; macOS: iTerm2, Ghostty, WezTerm o kitty se installati, altrimenti Terminal), `default` è quello del sistema, oppure un id di terminale come `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Solo Windows: quando l'exe viene avviato con un doppio clic in una console tutta sua, GitPoulpi si riapre in `ui.launch_terminal` ed esce. Un terminale che esegue direttamente l'exe (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) è anch'esso una console tutta sua, ma non una finestra di console classica: non viene mai rilanciato. Disattivato: resta in quella console. |
| `ui.reuse_window` | `true` | Un clic su un collegamento di GitPoulpi (`gitpoulpi launch`) mostra la finestra di un GitPoulpi già aperto invece di avviarne un altro. Disattivato: ogni clic avvia una nuova finestra. |

### Immagini

| Chiave | Predefinito | Significato |
|---|---|---|
| `ui.image_view` | `true` | Mostra come immagine un file binario che è un'immagine (PNG, JPEG, GIF, WebP, BMP, ...) nella vista Diff e nella Vista file. Disattivato: il semplice avviso di file binario. |
| `ui.image_view_max_mib` | `32` | Le immagini più grandi di questo valore (MiB) non vengono decodificate; compare invece una scheda informativa. |
| `ui.image_view_max_unit` | `"auto"` | L'unità in cui le Impostazioni mostrano il limite: `mib`, `gib` (1024 MiB) o `auto`. Solo visualizzazione: il limite è sempre `image_view_max_mib` MiB, da 1 a 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | Su un terminale senza protocollo per immagini: `halfblock` (caratteri a mezzo blocco colorati) o `card` (solo scheda informativa). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom da cui l'ingrandimento mostra pixel quadrati invece di sfumarli: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | I pannelli prima e dopo condividono lo stesso zoom e la stessa posizione di scorrimento. |

**Non ancora usate** (accettate, salvate, ma nulla le legge):
`ui.graph_colorization` (rimosse da Impostazioni;
ancora accettate al caricamento), `ui.date_word_format` (rimossa da Impostazioni;
ancora accettata al caricamento). Il vecchio `ui.diff_view_mode`
viene letto una volta come `diff_layout` / `diff_hunks_only`.
Il vecchio `ui.diff_show_whitespace` (che voleva dire «mostra le modifiche di
soli spazi») si legge come `diff_ignore_whitespace = true` quando vale `false` e
il file non imposta da sé `diff_ignore_whitespace`; non attiva mai i simboli e
non viene mai riscritto. La sua variabile d'ambiente
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE` si legge allo stesso modo.

## `[merge]`

File: `tui.toml`.

L'editor dei conflitti di merge ([Risolvere i conflitti di merge](merge-conflicts.md)). Lo mostra Impostazioni > Diff ed editor.

| Chiave | Predefinito | Significato |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | La larghezza, in colonne, dell'area dell'editor a partire dalla quale A e B vengono mostrati affiancati (le righe lunghe scorrono di lato: Shift+rotella, Shift+frecce). Più stretta, mostra un lato alla volta dietro delle schede. `40` è il valore minimo, `0` significa sempre affiancati (l'avviso sotto le 40 colonne resta). L'editor nasconde i pannelli Refs e Status mentre è aperto, quindi la sua area è di solito l'intera finestra. |

## `[keybindings]`

File: `tui.toml`.

Riassegna le scorciatoie della TUI; le modifichi in Impostazioni > Tastiera e mouse.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # predefinito Ctrl+G
nav_prefix = "Alt+n"             # predefinito Ctrl+N
settings   = ["Ctrl+,", "F2"]    # un elenco = alternative
tab_menu   = []                  # senza associazione

[keybindings.git_prefix]         # il tasto premuto dopo il prefisso git
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; un valore sostituisce i
predefiniti di quell'azione, rimuovere la riga li ripristina. Combinazioni:
`Ctrl+Shift+N`, `Alt+n`, `F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Una
voce errata non blocca mai nulla: la TUI la ignora, mantiene il predefinito e lo
segnala nella barra di stato. `[keybindings.sequence]` associa le tue [`[[sequences]]`](config-toml.md#sequences) tramite id.
Contesti, id delle azioni, predefiniti e regole sui
conflitti: [Scorciatoie da tastiera](keybindings.md).
