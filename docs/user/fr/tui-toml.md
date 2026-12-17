[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · **Français** · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# Référence de `tui.toml`

Chaque clé de `tui.toml`, sa valeur par défaut et ce qu'elle fait : les paramètres de l'interface terminal. Où se trouve le fichier, comment il apparaît et comment une valeur est choisie : [Référence de configuration](config-reference.md). Les paramètres communs sont dans [`config.toml`](config-toml.md).

Dans les tableaux, **Redémarrage** signifie que la valeur est lue au démarrage ; tout le
reste s'applique aussitôt (ou à la prochaine actualisation, au prochain fetch ou à la
fermeture des Paramètres).

## `[ui]` dans `tui.toml`

**Log et graphe**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (une image là où le terminal peut en dessiner une, des caractères ailleurs), `image`, `text`. **Redémarrage.** |
| `ui.image_protocol` | `"auto"` | Comment les images (graphe, avatars) parviennent au terminal : `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = protocole Kitty dans kitty, Ghostty, iTerm2 3.7.7 ou plus récent et un herdr avec `kitty_graphics = true` ; protocole iTerm2 dans WezTerm et Rio (transparence mélangée), iTerm2 plus ancien et mintty (fond opaque) ; sixel (la colonne du graphe et les avatars) dans Windows Terminal, foot, Tabby, Konsole, mlterm, dans tmux quand le terminal derrière lui accepte sixel, et dans tout terminal dont la réponse au démarrage cite sixel (un xterm lancé avec `-ti vt340`, un terminal VS Code avec les images activées) ; des caractères dans zellij, screen et les terminaux inconnus. Dans tmux, les images kitty demandent `kitty` ici plus `allow-passthrough on` ([Multiplexeurs](multiplexers.md)). Là où la pseudo-console du terminal perd ou déplace les images (WezTerm 20240203, Rio et mintty sous Windows), utilisez `ui.graph_renderer = "text"` ([Choisir un terminal](terminals.md#windows)). **Redémarrage.** |
| `ui.theme` | `"system"` | Le thème de couleurs : un slug intégré (`gitpoulpi theme list` les liste tous), le slug d'un fichier de `<config>/themes/`, ou `system` (suit le fond clair ou sombre du terminal, détecté au démarrage ; l'ancienne valeur `default` signifie la même chose). `config set` rejette les noms inconnus. Voir [Thèmes](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Palette de voies : `theme` (suivre le thème) ou n'importe quel nom de palette de voies : `gitpoulpi`, `light`, `material`, `serie`, et les palettes des autres thèmes. |
| `ui.graph_lane_background` | `"off"` | `off` ou `row_tint` (une bande légère de la couleur de la voie derrière le graphe, plus une barre à son bord). **Application : Basculer la teinte de ligne du graphe** (`Ctrl+N Shift+Y`) le bascule ; **Application : Changer le thème de couleurs du graphe...** (`Ctrl+N Shift+T`) choisit `ui.graph_color_theme`. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (seulement avec `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` et `right` dessinent une colonne ; une fenêtre de moins de 80 colonnes revient à `bottom`. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never` : si un dialogue que vous avez déplacé ou redimensionné (glissez sa barre de titre ou ses bordures, ou `Ctrl+N m`) garde sa place. Un seul réglage pour tous les dialogues (chacun garde sa propre place et sa propre taille) : jusqu'à la fermeture de GitPoulpi (par défaut), sur disque pour le prochain lancement (tous les dialogues dans l'unique `dialog_geometry.txt` du dossier de données), ou pas du tout (chaque dialogue s'ouvre à sa place et à sa taille par défaut). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end` : où se placent les boutons le long de la barre (gauche, milieu, droite d'une ligne ; haut, milieu, bas d'une colonne). |
| `ui.toolbar_pr_pinned` | `true` | Le bouton de pull request est épinglé à l'extrémité de la barre d'outils ; `false` le laisse suivre les autres boutons. |
| `ui.statusbar_position` | `"bottom"` | `top` (au-dessus des onglets de dépôt) ou `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (la dernière ligne de la fenêtre, sous la ligne d'état) ou `left` (une colonne au bord gauche ; sous 80 colonnes elle reste en haut). |
| `ui.graph_show_stashes` | `true` | Une ligne par stash dans le Log. |
| `ui.graph_ghost_ref` | `true` | La colonne Ref du Log affiche une pastille estompée avec le nom de la branche (sinon la branche distante, jamais un tag ; une branche supprimée est déduite du sujet du commit de fusion et barrée) à laquelle appartient un commit survolé, quand ce commit n'a pas de ref propre et que la colonne a la place. Survoler la pastille indique son type. |
| `ui.ref_connector` | `true` | Un trait fin d'une pastille de ref à son commit. |
| `ui.column_resize` | `"line"` | Comment une frontière de colonne se saisit dans le Log, le Radar et la colonne des commits des vues de diff, de fichier et de blame. `line` : chaque frontière est un espace d'une cellule avec un petit repère dans l'en-tête ; quand le pointeur est sur la frontière, dans l'en-tête ou n'importe où le long du tableau, un trait fin d'accent est tracé sur toute la hauteur et un glissement depuis n'importe quel point du trait redimensionne. `header` : pas d'espace ni de repère ; le premier caractère de la cellule d'en-tête après la frontière s'allume et un glissement depuis là redimensionne (l'en-tête seulement). Les touches de dimensionnement et les lignes de la palette sont les mêmes dans les deux modes. |
| `ui.ref_tree` | `true` | Regroupe les branches et les tags sur `/` en dossiers dans le panneau Refs (`y` le bascule). |
| `ui.tree_folders_first` | `true` | Dans la vue arbre des volets de fichiers (Modifications, détails, comparaison), un dossier liste ses sous-dossiers avant ses fichiers ; `false` garde l'ordre alphabétique des chemins. La liste à plat ne change pas (Paramètres > Journal et graphe). |
| `ui.reveal_on_ref_click` | `true` | Un simple clic sur une ref (branche, tag, branche distante, stash) du volet Refs fait défiler le Log jusqu'à son commit et fait clignoter la ligne ; la sélection de commit ne bouge pas. |
| `ui.log_wip_counts_in_message` | `true` | Compteurs de modifications WIP dans le message WIP tant que la colonne Modifs est masquée. |
| `ui.log_columns_layout` | `"fit"` | Comment le Log dispose ses colonnes. `fit` : chaque colonne visible tient exactement dans le volet et seule `message` s'adapte ; quand le volet est étroit, des colonnes entières cèdent la place. `scroll` : les colonnes gardent leur largeur (`message` aussi), rien ne cède, et le tableau défile latéralement quand il est plus large que le volet. |
| `ui.log_column_widths_scroll` | vide | Hérité : les largeurs de colonnes du Log sont désormais propres à chaque dépôt, dans son `repo-state.toml` (`[log_columns]`, tables `fit` et `scroll`, nom -> cellules ; `scroll` peut contenir `message`, `fit` jamais). Un dépôt sans largeurs enregistrées utilise l'ancien `ui.log_column_widths` / `ui.log_column_widths_scroll` si vous en avez, sinon ses colonnes sont ajustées à leur contenu à la première ouverture. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vide | Les colonnes du Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) affichées et leur ordre, écrits quand vous masquez ou glissez une colonne ; communs à tous les dépôts. `message` ne peut pas être masquée. `ui.log_column_widths` est hérité (voir ci-dessus). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | vide | Les parties de la [colonne des commits](interface-tour.md#la-colonne-des-commits) à côté d'un diff, à part de celles du Log : les parties affichées par nom (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha` ; vide, ce sont les voies, le message, l'auteur et la date), leur ordre de gauche à droite par les mêmes noms (vide, c'est l'ordre qui vient d'être donné ; un nom omis suit dans cet ordre) et les largeurs glissées en cellules par partie (une partie omise est automatique), écrites quand vous choisissez, déplacez ou dimensionnez les parties. `message` ne peut pas être masquée. Un fichier de session écrit avant l'existence de ces clés est lu une fois dedans. |
| `ui.sidebar_sections_hidden` | vide | Les sections du volet gauche que vous avez masquées (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`), écrit depuis le menu clic droit du volet ou la palette. Au moins une section existante reste toujours affichée. C'est la valeur par défaut : chaque dépôt peut masquer ses propres sections (conservées dans son fichier d'état), et cette clé s'applique à un dépôt sans choix propre ; *Utiliser pour tous les dépôts* l'écrit. |
| `ui.sidebar_sections_scope` | `"repository"` | À qui appartient le choix des sections du volet gauche : `repository` (chaque dépôt garde le sien, `ui.sidebar_sections_hidden` étant la valeur par défaut) ou `global` (tous les dépôts affichent `ui.sidebar_sections_hidden`, et un changement y est écrit). Basculer ne perd jamais aucun des deux jeux : les choix par dépôt restent dans leurs fichiers d'état tant que `global` est actif. Paramètres : *Sections du volet gauche*. |
| `ui.language` | `"auto"` | La langue de l'interface : `auto` (la locale du système, sinon l'anglais), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **En direct.** `GITPOULPI_LANG` l'emporte. Une langue absente de ce build affiche l'anglais. **Application : Changer de langue...** (`Ctrl+N l`) la règle aussi, avec un aperçu en direct. La sortie de la CLI et de MCP reste en anglais. |
| `ui.translate_git_terms` | `false` | `false` : commit, push, pull, stash, tag... restent en anglais dans toutes les langues. `true` : le vocabulaire git de la langue choisie (français « remiser », « étiquette », « valider »...). **En direct.** |
| `ui.git_terms_english` | `false` | Seulement ja, ko et zh-CN : affiche les mots git anglais (stage, unstage, staged, unstaged...) au lieu de leur transcription. Sans effet tant que `ui.translate_git_terms` vaut `true`. **En direct.** |
| `ui.mouse_enabled` | `true` | `false` laisse la souris (et la sélection de texte) au terminal. **Redémarrage.** |
| `ui.mouse_scroll_lines` | `3` | Lignes du Log par cran de molette, 1 à 20. **Redémarrage.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` demande au terminal le protocole clavier kitty (pour que `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` arrivent ; Unix seulement, tmux ne répond jamais : voir [Multiplexeurs](multiplexers.md#tmux)) ; `off` ne demande jamais. **Redémarrage.** |

**Avatars** (désactivés par défaut ; les activer envoie un hash SHA-256 des e-mails
d'auteurs à Gravatar, et interroge votre compte GitHub/GitLab connecté)

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (dans le cercle du commit du graphe en images), `author` (dans la colonne Auteur), `both` (les deux : le cercle du commit et la colonne Auteur), `off`. L'ancien `ui.show_avatars` (`true`) se lit encore comme `author` tant que `ui.avatars` est absent. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (généré localement) ou `initials`. Sur un terminal sans protocole d'images, la pastille d'initiales est toujours utilisée. |
| `ui.author_tooltip_avatar` | `false` | `true` affiche l'avatar de l'auteur dans l'infobulle de la cellule Auteur du Log (et de l'image dans le graphe), à côté du nom et de l'e-mail ; là où le terminal ne sait pas dessiner d'images, l'avatar de repli à la place. Sans effet tant que `ui.avatars` vaut `off`. |

**Affichage du diff et de l'éditeur**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ou `split` (`m` dans un diff). |
| `ui.diff_hunks_only` | `true` | `false` montre tout le fichier avec les modifications en place (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | Esp. (`s`) : dessine un espace en `·`, une tabulation en `→` et la fin de ligne en `¬`, dans une couleur atténuée, sur les lignes du diff et de la vue Fichier. Une copie donne toujours le vrai texte. |
| `ui.diff_ignore_whitespace` | `false` | Ignorer les espaces (le menu `⋯` de la barre du diff, `Shift+S`) : une ligne supprimée et la ligne ajoutée qu'elle est devenue, égales une fois leurs blancs retirés, s'affichent comme une seule ligne inchangée, et un hunk sans autre modification disparaît. Désactivé : les modifications d'espaces seuls s'affichent. |
| `ui.diff_word_wrap` | `false` | Replie les longues lignes du diff (`w` ; Paramètres > Diff et éditeur). |
| `ui.diff_intraline` | `true` | Peint les mots modifiés d'une ligne modifiée avec un fond plus marqué (palette *Diff : Basculer la mise en évidence des mots modifiés* ; Paramètres > Diff et éditeur). |
| `ui.minimap` | `false` | Une minimap à côté de la barre de défilement du diff et de l'éditeur (`M`). |
| `ui.text_cursor` | `"terminal"` | Où s'affiche le point d'insertion d'un champ de texte actif : `terminal` y place le curseur du terminal lui-même (une barre clignotante, si bien que les réglages de curseur du terminal et la fenêtre de candidats d'une méthode de saisie le suivent ; masqué quand aucun champ n'a le clavier et rétabli à votre propre style de curseur à la sortie), `drawn` dessine le curseur propre à GitPoulpi et garde le curseur du terminal masqué. En direct. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` ou `16` : avec combien de couleurs dessiner. `auto` est truecolor sauf sur Apple Terminal (256), la console Linux (16) et les terminaux `*-256color` sans `COLORTERM` (256). En direct. Voir [Thèmes](themes.md). |
| `ui.input_color` | `"theme"` | Fond des champs de texte : `theme` (celui du thème), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | La couleur `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Le compositeur de commits IA s'ouvre avec les fichiers de chaque proposition `expanded` ou `collapsed`. |
| `ui.blame_side` | `"right"` | Quel côté de la vue Blame porte la colonne d'annotation (avatar, auteur, ancienneté, résumé) : `right` (par défaut) ou `left`. |
| `ui.blame_width` | `46` | Largeur de la colonne d'annotation du Blame en cellules (24 à 90). Faites glisser sa bordure, ou appuyez sur `<` / `>` dans la vue ; la nouvelle largeur est enregistrée ici. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request sur GitHub, merge request sur GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Masque la pastille de la barre d'outils qui montre la dernière pull request ou merge request de la branche extraite une fois celle-ci fermée ou mergée ; c'est la pastille atténuée « + PR » (créer une nouvelle demande) qui s'affiche alors, comme si la branche n'en avait aucune. `false` : la pastille montre toujours la dernière demande, quel que soit son état. |

Les bascules du diff que vous changez dans un diff sont enregistrées ici aussitôt et
utilisées par chaque diff ouvert ensuite.

**Dates** : `ui.date_format` (`"YYYY-MM-DD"`, la colonne de date du Blame / de l'Historique du fichier),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, la colonne Date du Log) et
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, les détails du commit, l'infobulle de
Date et *Copier > Date*). Jetons : `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D` `dddd` `ddd`
(jour de la semaine, complet / abrégé) `HH` `mm` `ss` ; tout le reste est copié tel quel.
Les noms de mois et de jours suivent `ui.language`, et un mois écrit après un numéro de
jour prend le génitif quand la langue en a un (russe, ukrainien, polonais, tchèque). Une
séquence `D MMMM YYYY` s'écrit année d'abord en japonais, chinois et coréen
(`2024年3月5日`). `ui.date_locale` (`"system"`, le défaut, ou `"english"`) garde les noms
en anglais quelle que soit la langue.

**Agents, terminaux et dossier de l'onglet**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | La fenêtre accepte ou non `ui show` / `ui propose` des agents (Paramètres > Agents et MCP > *Laisser les agents IA piloter la vue*). Désactivé, aucun agent ne l'atteint. Voir [MCP et agents](mcp-and-agents.md#montrer-des-choses-à-lutilisateur). |
| `ui.launch` | `"off"` | Si un agent peut ouvrir une fenêtre GitPoulpi quand aucune n'est ouverte : `off`, un préréglage (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) ou `custom`. |
| `ui.launch_command` | `""` | Le modèle `custom` : `{repo}`, `{session}`, `{gitpoulpi}`. Découpé en arguments, sans shell. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (la barre d'onglets propose *Quitter & cd ici*) ou `auto` (chaque sortie change le dossier du shell, et un nouvel onglet lance l'entrée *Ouvrir dans* par défaut). Voir [Suivre le dossier de l'onglet](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | Le terminal dans lequel les raccourcis de bureau (Paramètres > Lanceur) et la relance sous Windows démarrent GitPoulpi. `auto` choisit parmi ce qui est installé (Windows : Windows Terminal, sinon WezTerm, Alacritty, la console simple ; Linux : `xdg-terminal-exec`, sinon le premier terminal trouvé ; macOS : iTerm2, Ghostty, WezTerm ou kitty s'il est installé, sinon Terminal), `default` est celui du système, sinon un identifiant de terminal comme `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal`. |
| `ui.relaunch_in_terminal` | `true` | Windows uniquement : quand l'exe est lancé par un double-clic dans une console à lui, GitPoulpi se rouvre dans `ui.launch_terminal` et quitte. Un terminal qui lance l'exe directement (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) est aussi une console à lui, mais pas une fenêtre de console classique : il n'est jamais relancé. Désactivé : il reste dans cette console. |
| `ui.reuse_window` | `true` | Un clic sur un raccourci GitPoulpi (`gitpoulpi launch`) affiche la fenêtre d'un GitPoulpi déjà ouvert au lieu d'en démarrer un autre. Désactivé : chaque clic démarre une nouvelle fenêtre. |

### Images

| Clé | Défaut | Signification |
|---|---|---|
| `ui.image_view` | `true` | Affiche un fichier binaire qui est une image (PNG, JPEG, GIF, WebP, BMP, ...) comme une image dans la vue Diff et la vue Fichier. Désactivé : l'avis binaire simple. |
| `ui.image_view_max_mib` | `32` | Les images plus grandes (en Mio) ne sont pas décodées ; une fiche d'information s'affiche à la place. |
| `ui.image_view_max_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent la limite : `mib`, `gib` (1024 Mio) ou `auto`. Affichage seulement : la limite est toujours de `image_view_max_mib` Mio, de 1 à 1024. |
| `ui.image_view_text_fallback` | `"halfblock"` | Sur un terminal sans protocole d'image : `halfblock` (caractères demi-blocs colorés) ou `card` (fiche d'information seule). |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom à partir duquel l'agrandissement montre des pixels carrés au lieu de lisser : `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Les volets avant et après partagent un zoom et une position de défilement. |

**Pas encore utilisées** (acceptées, enregistrées, mais rien ne les lit) :
`ui.graph_colorization` (retiré des Paramètres ; encore
accepté au chargement), `ui.date_word_format` (retiré des Paramètres ; encore accepté au
chargement). L'ancien
`ui.diff_view_mode` est lu une fois comme `diff_layout` / `diff_hunks_only`.
L'ancien `ui.diff_show_whitespace` (qui voulait dire « montrer les modifications
d'espaces seuls ») se lit comme `diff_ignore_whitespace = true` quand il vaut
`false` et que le fichier ne définit pas lui-même `diff_ignore_whitespace` ; il
n'active jamais les symboles et n'est jamais réécrit. Sa variable
d'environnement `GITPOULPI_UI_DIFF_SHOW_WHITESPACE` est lue de la même façon.

## `[merge]`

Fichier : `tui.toml`.

L'éditeur de conflits de merge ([Résoudre les conflits de merge](merge-conflicts.md)). Paramètres > Diff et éditeur le montre.

| Clé | Défaut | Signification |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | La largeur, en colonnes, de la zone de l'éditeur à partir de laquelle A et B sont montrés côte à côte (les longues lignes défilent latéralement : Shift+molette, Shift+flèches). Plus étroit, il montre un côté à la fois derrière des onglets. `40` est la valeur minimale, `0` signifie toujours côte à côte (l'avis sous 40 colonnes reste). L'éditeur masque les panneaux Refs et Status tant qu'il est ouvert, sa zone est donc le plus souvent toute la fenêtre. |

## `[keybindings]`

Fichier : `tui.toml`.

Réaffecte les raccourcis de la TUI ; Paramètres > Clavier et souris la modifie.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # default Ctrl+G
nav_prefix = "Alt+n"             # default Ctrl+N
settings   = ["Ctrl+,", "F2"]    # a list = alternatives
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # the key pressed after the git prefix
stage_file = "z"
```

`[keybindings.<contexte>] <action> = "<enchaînement>"` ; une valeur remplace les défauts
de cette action, supprimer la ligne les restaure. Enchaînements : `Ctrl+Shift+N`, `Alt+n`,
`F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Une mauvaise entrée ne bloque jamais
rien : la TUI l'ignore, garde le défaut et le dit sur la ligne d'état. Contextes,
identifiants d'actions, défauts et règles de conflit : [Raccourcis clavier](keybindings.md).
`[keybindings.sequence]` lie vos [`[[sequences]]`](config-toml.md#sequences) par id.
