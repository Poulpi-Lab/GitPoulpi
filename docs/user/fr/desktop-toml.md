[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · **Français** · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# Référence de `desktop.toml`

Chaque clé de `desktop.toml`, sa valeur par défaut et ce qu'elle fait : les paramètres d'interface de [GitPoulpi Desktop](desktop.md). Où se trouve le fichier et comment une valeur est choisie : [Référence de configuration](config-reference.md). Les paramètres communs sont dans [`config.toml`](config-toml.md) ; l'interface terminal garde sa propre copie des paramètres d'interface dans [`tui.toml`](tui-toml.md).

Seule la fenêtre de bureau écrit ce fichier. Sans lui, la fenêtre démarre avec les valeurs par défaut intégrées : le fichier n'est jamais copié depuis `tui.toml`. Depuis la CLI, les clés s'écrivent `desktop.ui.<clé>` (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` affiche le fichier sous `desktop_file`, et la variable `GITPOULPI_DESKTOP_UI_<CLÉ>` remplace une clé le temps d'un lancement. Une modification faite de l'extérieur (un éditeur de texte, la CLI) s'applique en moins d'une seconde.

Dans les tableaux, **Redémarrage** signifie que la valeur est lue au démarrage ; tout le
reste s'applique aussitôt (ou à la prochaine actualisation, au prochain fetch ou à la
fermeture des Paramètres).

## `[ui]` dans `desktop.toml`

Ces clés ont les mêmes noms, valeurs et sens que dans `tui.toml`, et les mêmes valeurs par défaut sauf `ui.avatars`. Chaque interface garde sa propre valeur.

**Log et graphe**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.theme` | `"system"` | Le thème de couleurs : un slug intégré (`gitpoulpi theme list` les liste tous), le slug d'un fichier de `<config>/themes/`, ou `system` (GitPoulpi Dark ou Light selon l'apparence du système, suivie en direct). Le thème **Terminal (16 couleurs)** (`terminal`) de l'interface terminal n'est pas proposé : un fichier qui le nomme reçoit `system`. Voir [Thèmes](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Palette de voies : `theme` (suivre le thème) ou n'importe quel nom de palette de voies. |
| `ui.graph_lane_background` | `"off"` | `off` ou `row_tint` (une bande légère de la couleur de la voie derrière le graphe, plus une barre à son bord). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (seulement avec `row_tint`). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` et `right` dessinent une colonne. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end` : où se placent les boutons le long de la barre d'outils. |
| `ui.toolbar_pr_pinned` | `true` | Le bouton de pull request est épinglé à l'extrémité de la barre d'outils ; `false` le laisse suivre les autres boutons. |
| `ui.statusbar_position` | `"bottom"` | `top` (au-dessus des onglets de dépôt) ou `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` ou `left` (une colonne au bord gauche). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never` : un dialogue que vous avez déplacé ou redimensionné garde sa place jusqu'à la fermeture de GitPoulpi (par défaut), sur disque pour le prochain lancement, ou pas du tout. |
| `ui.graph_show_stashes` | `true` | Une ligne par stash dans le Log. |
| `ui.ref_connector` | `true` | Un trait fin d'une pastille de ref à son commit. |
| `ui.ref_tree` | `true` | Regroupe les branches et les tags sur `/` en dossiers dans le panneau Refs. |
| `ui.tree_folders_first` | `true` | Dans la vue arbre des volets de fichiers, un dossier liste ses sous-dossiers avant ses fichiers ; `false` garde l'ordre des chemins. |
| `ui.graph_ghost_ref` | `true` | La colonne Ref du Log affiche une pastille estompée avec la branche à laquelle appartient un commit survolé, quand ce commit n'a pas de ref propre. |
| `ui.reveal_on_ref_click` | `true` | Un simple clic sur une ref du volet Refs fait défiler le Log jusqu'à son commit et fait clignoter la ligne ; la sélection ne bouge pas. |
| `ui.log_wip_counts_in_message` | `true` | Compteurs de modifications WIP dans le message WIP tant que la colonne Modifs est masquée. |
| `ui.log_columns_layout` | `"fit"` | `fit` : chaque colonne visible tient dans le volet et seule `message` s'adapte. `scroll` : les colonnes gardent leur largeur et le tableau défile latéralement quand il est plus large que le volet. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | vide | Les colonnes du Log (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) affichées et leur ordre, écrits quand vous masquez ou glissez une colonne. `message` ne peut pas être masquée. Leurs largeurs sont dans [`ui.column_widths_px`](#colonnes-du-log-et-colonne-des-commits). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | vide | Les parties de la [colonne des commits](interface-tour.md#la-colonne-des-commits) à côté d'un diff, distinctes de celles du Log : les parties affichées par nom (vide : les voies, le message, l'auteur et la date) et leur ordre. `message` ne peut pas être masquée. Leurs largeurs sont dans [`ui.commit_column_widths_px`](#colonnes-du-log-et-colonne-des-commits). |
| `ui.sidebar_sections_hidden` | vide | Les sections du volet gauche que vous avez masquées (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). La valeur par défaut d'un dépôt qui n'a pas fait son propre choix. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (chaque dépôt garde son choix) ou `global` (tous les dépôts affichent `ui.sidebar_sections_hidden`). |
| `ui.language` | `"auto"` | La langue de l'interface : `auto` (la locale du système, sinon l'anglais), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **En direct.** `GITPOULPI_LANG` et `--lang` l'emportent. |
| `ui.translate_git_terms` | `false` | `true` : le vocabulaire git de la langue choisie au lieu des mots anglais. **En direct.** |
| `ui.git_terms_english` | `false` | Seulement ja, ko et zh-CN : les mots git anglais au lieu de leur transcription. Sans effet tant que `ui.translate_git_terms` vaut `true`. **En direct.** |

**Avatars** (les activer envoie un hash SHA-256 des e-mails d'auteurs à Gravatar, et
interroge votre compte GitHub/GitLab connecté)

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (dans le cercle du commit du graphe ; aussi sur les commits de merge avec `ui.log_node_style = "avatar"`), `author` (dans la colonne Auteur), `both` (les deux : le cercle du commit et la colonne Auteur), `off`. Le défaut du bureau est `graph` ; celui de l'interface terminal est `off`. L'ancien `ui.show_avatars` (`true`) se lit comme `author` tant que `ui.avatars` est absent. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (généré localement) ou `initials`. |
| `ui.author_tooltip_avatar` | `false` | L'infobulle de l'auteur d'une ligne du Log montre son avatar à côté du nom et de l'adresse. Désactivé, le nom et l'adresse seuls. Paramètres > Apparence > **Afficher l'avatar dans l'infobulle de l'auteur**. |

**Affichage du diff et de l'éditeur**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ou `split`. |
| `ui.diff_hunks_only` | `true` | `false` montre tout le fichier avec les modifications en place. |
| `ui.diff_whitespace_glyphs` | `false` | Esp. : dessine un espace en `·`, une tabulation en `→` et la fin de ligne en `¬`, dans une couleur atténuée. Une copie donne toujours le vrai texte. |
| `ui.diff_ignore_whitespace` | `false` | Ignorer les espaces (le menu `...` de la barre du diff, `Shift+S`) : les modifications qui ne diffèrent que par des espaces s'affichent comme des lignes inchangées. L'ancien `ui.diff_show_whitespace` à `false` se lit ici comme `true` tant que cette clé est absente ; l'ancienne clé n'est jamais réécrite et n'active jamais les symboles. |
| `ui.diff_word_wrap` | `false` | Replie les longues lignes du diff. |
| `ui.diff_intraline` | `true` | Peint les mots modifiés d'une ligne modifiée avec un fond plus marqué. |
| `ui.minimap` | `false` | Une minimap à côté de la barre de défilement du diff et de l'éditeur. |
| `ui.input_color` | `"theme"` | Fond des champs de texte : `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | La couleur `custom`, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | Le compositeur de commits IA s'ouvre avec les fichiers de chaque proposition `expanded` ou `collapsed`. |
| `ui.blame_side` | `"right"` | Quel côté de la vue Blame porte la colonne d'annotation : `right` ou `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (pull request sur GitHub, merge request sur GitLab), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Masque la pastille de la barre d'outils qui montre la dernière demande de la branche extraite une fois celle-ci fermée ou mergée ; la pastille atténuée « + PR » s'affiche à la place. |

Les bascules du diff que vous changez dans un diff sont enregistrées ici aussitôt.

**Dates** : `ui.date_format` (`"YYYY-MM-DD"`, la colonne de date du Blame / de l'Historique du fichier),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, la colonne Date du Log) et
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, les détails du commit). Les jetons sont
ceux de [`tui.toml`](tui-toml.md#ui-dans-tuitoml). `ui.date_locale` (`"system"`, le
défaut, ou `"english"`) garde les noms de mois et de jours en anglais quelle que soit la
langue.

**Agents et fenêtres**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | La fenêtre accepte `ui show` / `ui propose` des agents. Voir [MCP et agents](mcp-and-agents.md#montrer-des-choses-à-lutilisateur). |
| `ui.reuse_window` | `true` | **Réutiliser la fenêtre déjà ouverte** (Paramètres > Lanceur). Démarrer à nouveau le bureau alors qu'une de ses fenêtres est ouverte ouvre le dossier comme onglet de cette fenêtre et met la fenêtre au premier plan. Désactivé : chaque lancement ouvre une nouvelle fenêtre. `gitpoulpi-desktop --add` utilise toujours la fenêtre ouverte. |

**Images**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.image_view` | `true` | Affiche un fichier binaire qui est une image comme une image dans la vue Diff et la vue Fichier. |
| `ui.image_view_max_mib` | `32` | Les images plus grandes (en Mio, de 1 à 1024) ne sont pas décodées ; une fiche d'information s'affiche à la place. |
| `ui.image_view_max_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent la limite : `mib`, `gib` ou `auto`. Affichage seulement. |
| `ui.image_view_pixelated_from` | `"2x"` | Zoom à partir duquel l'agrandissement montre des pixels carrés au lieu de lisser : `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Les volets avant et après partagent un zoom et une position de défilement. |

**Conservées mais pas lues par la fenêtre de bureau** : `ui.graph_colorization`
(acceptée au chargement, rien ne la lit) et `ui.tab_dir_follow` (suivre le dossier de
l'onglet demande un shell autour de GitPoulpi, ce qu'une fenêtre de bureau n'a pas).

## Clés propres au bureau

Ces clés `[ui]` n'existent que dans `desktop.toml`. Les tailles et positions sont en
pixels logiques (elles suivent le zoom). Une valeur hors limites dans le fichier est
ramenée dans ses limites à la lecture ; `gitpoulpi config set desktop.ui.<clé>` la
refuse.

### Barre de menus et zoom

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always` : toujours visible. `auto` : masquée jusqu'à `Alt` ou `F10` (un appui bref sur `Alt` l'affiche avec le clavier dessus). `never` : jamais affichée, `Alt` et `F10` ne font rien, la palette de commandes atteint toujours chaque commande. Paramètres > Apparence > **Barre de menus**. |
| `ui.zoom_percent` | `100` | Le zoom de toute la fenêtre (échelle de l'interface et taille de police), de 50 à 300. `Ctrl+Plus`, `Ctrl+Minus` et `Ctrl+0` le changent. Paramètres > Apparence > **Zoom (%)**. |

### Polices

Cinq parties de la fenêtre ont leur propre police, chacune avec trois clés :
`ui.font_<zone>_family`, `ui.font_<zone>_size` et `ui.font_<zone>_weight`, où
`<zone>` est l'un des mots ci-dessous. Elles sont dans Paramètres > Apparence,
sous **Polices**, et s'appliquent aussitôt. Une clé absente vaut la valeur par
défaut. Une valeur illisible (une graisse qui n'est pas l'un des cinq mots, une
taille qui n'est pas un nombre ou sort de sa plage, une famille vide ou sur
plusieurs lignes) vaut aussi la valeur par défaut, sans toucher au reste du
fichier ; `gitpoulpi config set` la refuse. Une famille qui n'est pas installée
sur cet ordinateur s'affiche avec la police intégrée.

| Zone | Ce qu'elle couvre | Taille par défaut | Tailles |
|---|---|---|---|
| `ui` | La barre d'outils, les menus, les onglets, les dialogues, les Paramètres et la ligne d'état : le texte de base de la fenêtre, dont dérivent les libellés plus petits | `16` | 12 à 22 |
| `log` | Les lignes du Log (Message, Auteur, Date, SHA) et ses en-têtes de colonnes | `13` | 10 à 18 |
| `sidebar` | Le volet Refs et les listes du volet de droite (leur texte de base) | `16` | 12 à 22 |
| `details` | Les détails et le message du commit sélectionné (le texte du message) | `13` | 10 à 20 |
| `code` | Les diffs, les vues de fichier, l'éditeur et l'éditeur de fusion (chasse fixe ; les lignes grandissent avec le texte) | `12` | 9 à 24 |

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Une famille de police installée sur cet ordinateur ; vide, c'est la police intégrée (Adwaita Sans, JetBrains Mono pour `code`). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | voir ci-dessus | La taille en pixels logiques à 100 % de zoom (le zoom la multiplie). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` ou `bold`. Le texte gras pour une raison (un titre, la branche extraite) reste gras. |

### Aspect du Log

Dans Paramètres > Journal et graphe ; ils s'appliquent aussitôt. Une valeur illisible
vaut la valeur par défaut.

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | L'espace entre deux lignes du Log : `compact` (lignes de 22 px), `comfortable` (4 px de plus) ou `spacious` (8 px de plus). Le texte, les voies et les cercles du graphe et les liens des refs restent centrés. Paramètres > Journal et graphe > **Espacement des lignes**. |
| `ui.log_node_size` | `"normal"` | La taille des cercles du graphe et des avatars dedans : `small`, `normal` ou `large`. Un cercle ne dépasse jamais sa ligne : un grand cercle prend toute sa taille avec un espacement plus aéré. Paramètres > Journal et graphe > **Taille des cercles du graphe**. |
| `ui.log_node_style` | `"dot"` | La façon dont le graphe dessine un commit de merge : `ringed` (un petit point entouré d'un anneau), `dot` (un point rempli de la couleur de sa branche, un peu plus grand que les petits cercles) ou `avatar` (l'image de l'auteur, comme sur les autres commits, seulement tant que `ui.avatars` vaut `graph` ou `both` ; sinon `dot`). Les autres commits ne suivent pas ce réglage : seul `ui.avatars` décide s'ils affichent une image. Les anciennes valeurs se lisent encore : `dots` et `large_dots` comme `dot`, `avatars` comme `avatar`. Paramètres > Journal et graphe > **Aspect des commits de merge**. |
| `ui.log_commit_style` | `"ring"` | La façon dont le graphe dessine un commit sans avatar, c'est-à-dire tous les commits sauf les merges tant que `ui.avatars` ne vaut ni `graph` ni `both` : `ring` (un petit anneau creux), `dot` (un petit point rempli de la couleur de sa branche, aussi large que l'anneau) ou `ringed` (un petit point entouré d'un anneau). Avec `ui.avatars = "graph"` ou `"both"`, les commits affichent l'image de leur auteur à la place ; les merges suivent `ui.log_node_style`. Paramètres > Journal et graphe > **Aspect des commits**. |

### Fenêtre et volets

Écrites quand vous déplacez, redimensionnez ou agrandissez la fenêtre, ou glissez un séparateur.

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | La taille de la fenêtre, de 900 x 560 jusqu'à 16000 x 16000. **Redémarrage.** |
| `ui.window_x`, `ui.window_y` | absentes | Le coin supérieur gauche de la fenêtre, de -32000 à 32000. Absentes : le gestionnaire de fenêtres la place. **Redémarrage.** |
| `ui.window_maximized` | `false` | La fenêtre s'ouvre agrandie. **Redémarrage.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Si le panneau Refs et le volet droit sont affichés. |
| `ui.left_pane_width` | `260` | La largeur du panneau Refs, de 180 à 520. |
| `ui.right_pane_width` | `380` | La largeur du volet droit, de 280 à 760. |

### Colonnes du Log et colonne des commits

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | La colonne Ref du Log, de 64 à 420. |
| `ui.column_widths_px.graph_w` | `180` | La colonne Graphe, de 48 à 700. |
| `ui.column_widths_px.author_w` | `130` | La colonne Auteur, de 72 à 400. |
| `ui.column_widths_px.date_w` | `132` | La colonne Date, de 124 à 240. |
| `ui.column_widths_px.sha_w` | `72` | La colonne SHA, de 72 à 160. |
| `ui.column_widths_px.message_w` | absent | La colonne Message dans la disposition `scroll` du Log, de 80 à 4000, une fois glissée ou ajustée là ; absente, elle prend ce que les autres laissent. La disposition `fit` l'ignore. |
| `ui.commit_column` | `"auto"` | La colonne des commits à côté d'une vue de diff, de fichier ou de blame : `auto` (affichée quand la fenêtre est assez large), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | La liste qu'elle montre : `file` (les commits du fichier ouvert) ou `all` (tous les commits, avec le graphe). |
| `ui.commit_column_widths_px` | vide | Les largeurs glissées des parties de la colonne des commits, par nom (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), de 24 à 800 ; une partie omise est automatique et un nom inconnu est ignoré. |

La colonne Message prend ce que les autres laissent, sauf dans la disposition
`scroll` une fois dimensionnée. `ui.column_widths_px` contient les largeurs d'un
dépôt qui n'a pas les siennes (voir ci-dessous).

## `[repos."<path>"]`

Ce que la fenêtre retient par dépôt, sous le chemin du dépôt : `column_widths_px` (les
cinq mêmes clés que [`ui.column_widths_px`](#colonnes-du-log-et-colonne-des-commits), avec
les mêmes limites), les largeurs de colonnes du Log propres à ce dépôt. Sans elles, le
dépôt utilise `ui.column_widths_px`. Inaccessible depuis `gitpoulpi config get|set`.

## `[keybindings]`

Les raccourcis propres à la fenêtre de bureau ; Paramètres > Clavier et souris (son onglet
**Raccourcis clavier**) les modifie. La syntaxe et les règles sont celles de `tui.toml` :
`[keybindings.<contexte>] <action> = "<enchaînement>"`, une liste pour des alternatives,
`[]` pour délier, et supprimer une ligne restaure les défauts.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Contextes, identifiants d'actions, défauts et conflits : [Raccourcis clavier](keybindings.md#réaffecter).
