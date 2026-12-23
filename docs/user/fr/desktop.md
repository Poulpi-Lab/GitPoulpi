[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · **Français** · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop, c'est GitPoulpi dans sa propre fenêtre native. Ce n'est pas un
produit à part : il a les mêmes fonctionnalités, les mêmes noms, la même palette
de commandes et les mêmes raccourcis que l'interface terminal, et il dialogue
avec le même processus d'arrière-plan par session. Une modification faite depuis
la fenêtre de bureau, l'interface terminal, la CLI ou un agent IA (MCP)
apparaît donc aussitôt dans les autres.

Tout le reste de cette documentation s'applique aussi à la fenêtre de bureau.
Cette page ne liste que ce qui lui est propre : comment l'obtenir, où vivent ses
paramètres, les conventions de bureau qu'elle ajoute et les quelques
fonctionnalités du terminal qu'elle laisse de côté. Là où un geste ou un écran
diffère vraiment, les autres pages portent une courte note **Bureau** qui
renvoie ici.

## Ce qu'elle ajoute à l'interface terminal

![La fenêtre de bureau sur un dépôt : le volet Refs, le graphe des commits et les modifications en cours avec le formulaire de commit](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/fr/desktop-main.png)

La fenêtre garde la disposition de l'interface terminal (onglets, barre
d'outils, volet Refs, Log, volet de droite, ligne d'état) et toutes ses
commandes, et y ajoute les conventions d'une application de bureau :

- **Une barre de menus** : Fichier, Édition, Affichage, Dépôt, Branche, Git,
  Hébergeur, Outils et Aide. Chaque élément est une commande de la palette, avec
  son raccourci à droite ; les commandes d'un groupe sont dans un sous-menu qui
  s'ouvre à côté. Un élément qui ne peut pas s'exécuter pour l'instant est
  grisé, et laisser le pointeur dessus en donne la raison. Par défaut, la barre
  reste masquée jusqu'à ce que vous appuyiez sur `Alt` ou `F10` ; `Alt` + la
  lettre soulignée ouvre directement un menu. **Paramètres > Apparence > Barre
  de menus** la garde toujours visible, ou ne l'affiche jamais. La colonne des
  raccourcis ne montre que des combinaisons de touches : une commande accessible
  à un seul endroit (une touche de l'onglet de gestion, un double-clic) n'y
  montre rien, et laisser le pointeur dessus dit où.
- **Le zoom** : `Ctrl+Plus`, `Ctrl+Minus` et `Ctrl+0` (aussi sur le pavé
  numérique) mettent à l'échelle le texte de toute la fenêtre ; le menu
  Affichage et la palette ont les mêmes lignes. **Paramètres > Apparence >
  Zoom (%)** le règle de 50 à 300.
- **La souris partout**, avec les formes de pointeur du système : une main sur
  les contrôles, un curseur en I partout où un glisser sélectionne du texte, des
  formes de redimensionnement sur les séparateurs et les bords de colonnes. Rien
  ne dépend de la prise en charge d'un terminal.
- **Le glisser-déposer** : des refs sur des refs, des fichiers entre les listes
  Unstaged et Staged, des lignes du plan de rebase et des listes des Paramètres,
  des cartes du tableau entre les colonnes. Ce que vous portez suit le pointeur
  sous forme d'une copie estompée de lui-même : la même pastille de ref, ligne,
  le même onglet ou en-tête de colonne.
- **Des boîtes de dialogue déplaçables et redimensionnables** : faites glisser
  une boîte par sa barre de titre, redimensionnez les plus grandes par l'un de
  leurs quatre bords et de leurs quatre coins, et double-cliquez sur la barre de
  titre pour remettre une boîte à sa taille et à sa place d'origine.
  L'équivalent clavier est le même que dans l'interface terminal (`Ctrl+N` puis
  `m`). Voir
  [Déplacer et redimensionner les boîtes](mouse-and-gestures.md#déplacer-et-redimensionner-les-boîtes).
- **La sélection de texte** à la souris dans le diff, le message de commit des
  détails du commit et l'éditeur, copiée dans le presse-papiers du système avec
  `Ctrl+C` (ou `y` dans le diff).
- **Les boutons de la fenêtre dans la barre de titre** : réduire, agrandir et
  fermer, et un bouton **Palette** juste à gauche de Recherche globale qui ouvre
  la palette de commandes (`Ctrl+P`) ; la ligne des onglets garde sa liste
  d'onglets `…` mais n'a pas de bouton `⌘`.
- **Ses propres polices** : les polices de l'interface et à chasse fixe sont
  intégrées au programme, donc aucune Nerd Font ni police d'emoji n'est
  nécessaire pour les icônes. Cinq parties de la fenêtre (interface, Log,
  panneau latéral, détails, code) peuvent chacune avoir leur propre famille,
  taille et graisse.
- **Des images dessinées par la fenêtre** : le graphe des commits, les avatars
  des auteurs et la vue d'image n'ont besoin d'aucun protocole graphique de
  terminal.

![La barre de menus affichée par F10, menu Git ouvert : chaque élément avec son raccourci, ceux qui ne peuvent pas s'exécuter maintenant grisés](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/fr/desktop-menu-bar.png)

La même conception centrée sur le clavier demeure : `?` liste toutes les
touches, `Ctrl+P` trouve toutes les commandes, `Ctrl+,` ouvre les Paramètres.

![La palette de commandes filtrée sur « stage »](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/fr/desktop-palette.png)

## Comment l'obtenir

Chaque version livre GitPoulpi Desktop à côté du produit terminal, avec le
même numéro de version : une archive de version par système (Windows x86_64,
Linux x86_64, macOS sur Apple silicon et Intel), un installeur Windows et un
MSI, `install.sh --product desktop` pour Linux et macOS, et le paquet
`gitpoulpi-desktop` pour Chocolatey, Scoop, apt et Homebrew (un cask),
`GitPoulpi.GitPoulpiDesktop` pour winget et `gitpoulpi-desktop-bin` sur l'AUR.
Le tableau et les étapes sont dans
[Installation](installation.md#gitpoulpi-desktop). Chacun d'eux installe la
fenêtre avec sa propre copie du programme `gitpoulpi`, à côté d'une
installation terminal (jamais par-dessus), et se met à jour par son propre
canal comme le produit terminal (voir [Mises à jour](updates.md)).

Il vous faut ce dont l'interface terminal a besoin (un `git` système 2.34 ou
plus récent, voir [Ce qu'il vous faut](installation.md#ce-quil-vous-faut)),
sauf le terminal et la Nerd Font.

### Depuis crates.io

Avec une chaîne d'outils Rust stable récente :

```
cargo install --locked gitpoulpi-desktop
```

Cette commande compile le programme `gitpoulpi-desktop` dans le dossier `bin` de
Cargo. Il n'a besoin de rien à côté de lui : la fenêtre lance elle-même son
processus d'arrière-plan. Les lanceurs de l'interface terminal de ses Paramètres
cherchent `gitpoulpi` dans le même dossier ; `cargo install --locked
gitpoulpi-cli` l'y installe. Sous Linux, la compilation a besoin des fichiers de
développement de xcb et xkbcommon (Debian et Ubuntu : `libxcb1-dev
libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
libfontconfig-dev`). Pour mettre à jour, relancez la même commande ; le panneau
des mises à jour l'affiche quand une nouvelle version sort.

### Le compiler depuis les sources

Il vous faut en plus une chaîne d'outils Rust stable récente. Ensuite, depuis
un clone du dépôt :

```
cd desktop
cargo build --release
```

Le programme est `desktop/target/release/gitpoulpi-desktop` (`.exe` sous
Windows). Depuis la racine du clone, `./build-desktop.sh` (Windows :
`build-desktop`) fait la même chose et affiche sa taille ; `build-desktop-opti`
et `build-desktop-custom` produisent les builds optimisé et personnalisé (voir
[Builds personnalisés](custom-builds.md#la-fenêtre-de-bureau)).
La première compilation construit la boîte à outils d'interface
graphique et prend plusieurs minutes. Le code du bureau a son propre workspace
Cargo dans `desktop/`, il ne fait donc pas partie de la compilation du dossier
racine. Une version compilée depuis les sources ne se met pas à jour d'elle-même (voir
[Mises à jour](updates.md)).

## Premier démarrage

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (ou `--repo PATH`, l'écriture de l'interface terminal) est un dépôt ou
  un dossier à l'intérieur d'un dépôt ; sans lui, le dossier courant. L'onglet
  qui s'ouvre suit les mêmes règles que l'interface terminal (les paramètres
  **Onglet de démarrage** de [Paramètres > Général](settings.md#général)).
- Une seule fenêtre : démarrer à nouveau le bureau alors qu'une de ses fenêtres
  est ouverte (depuis un terminal, un alias de commande ou un raccourci) ouvre
  le dossier comme onglet de cette fenêtre, affiche l'onglet si le dossier est
  déjà ouvert, met la fenêtre au premier plan et s'arrête. Un démarrage depuis
  un raccourci, ou depuis un dossier hors de tout dépôt, met seulement la
  fenêtre au premier plan. **Réutiliser la fenêtre déjà ouverte**
  (Paramètres > Lanceur, [`ui.reuse_window`](desktop-toml.md#ui-dans-desktoptoml),
  activé par défaut) désactive ce comportement : chaque démarrage ouvre alors
  sa propre fenêtre.
- `-a`, `--add [PATH]` ouvre PATH (par défaut : le dossier courant) comme onglet
  de la fenêtre ouverte même quand **Réutiliser la fenêtre déjà ouverte** est
  désactivé ; sans fenêtre ouverte, il en démarre une sur ce dossier.
  `--no-raise` laisse la fenêtre où elle est, `--new-window` ouvre une fenêtre
  à part pour cette fois.
- `-s`, `--session NAME` rejoint une autre session nommée, comme `--session` le
  fait pour la CLI (voir la [Référence CLI](cli-reference.md)) ; avec l'une des
  options ci-dessus, seule une fenêtre de cette session est utilisée.
- `--theme`, `--lane-theme` et `--lang` remplacent le thème, la palette de
  couleurs du graphe et la langue pour cette exécution seulement. `-h` affiche
  les options, `-V` la version ; une option inconnue est refusée avec la liste.
- `--shortcut install|remove [launcher|desktop|startmenu]` crée ou supprime
  le raccourci de la fenêtre, exactement comme **Paramètres > Lanceur**, et
  s'arrête sans ouvrir de fenêtre. Les installeurs s'en servent ; `launcher`
  (par défaut) est le menu des applications, le menu Démarrer ou Applications.
- Sous macOS, ouvrir le bundle `GitPoulpi Desktop.app` depuis le Finder ou le
  Dock compte comme un démarrage depuis un raccourci (`--launcher`).

La fenêtre passe au premier plan sous Windows. Sous Linux, elle demande à
l'environnement de bureau de la mettre au premier plan ; selon le bureau, elle
y passe ou est seulement signalée comme demandant l'attention. Seules les
fenêtres du bureau sont utilisées : une interface terminal ouverte ne reçoit
jamais l'onglet.

La fenêtre de bureau n'a besoin d'aucun autre programme GitPoulpi : elle lance
elle-même le processus d'arrière-plan de la session quand aucun ne tourne. Le
bureau et l'interface terminal sont deux programmes distincts, chacun avec ses
propres processus d'arrière-plan : aucun ne trouve, ne met au premier plan ni
n'arrête l'autre, même quand les deux viennent d'une même installation ou d'une
même copie des sources. Une CLI `gitpoulpi` ou un agent IA démarré depuis la
fenêtre de bureau (un terminal ou un agent qu'elle ouvre) rejoint la session du
bureau, donc ce que fait l'agent apparaît dans la fenêtre ; démarrés ailleurs,
ils travaillent avec les sessions de l'interface terminal.

## L'entrée du lanceur

**Paramètres > Lanceur** fonctionne comme dans l'interface terminal (voir
[Paramètres](settings.md#lanceur)), à une différence près : les raccourcis créés
depuis la fenêtre de bureau lancent la fenêtre de bureau.
**Lanceur : Créer le raccourci** et **Lanceur : Créer le raccourci du bureau**
écrivent l'entrée propre au programme de bureau, nommée `GitPoulpi Desktop`
(`GitPoulpi Desktop (dev)` pour une version compilée depuis un dépôt cloné, suivi
d'un numéro quand une autre installation porte déjà ce nom ; la ligne **Nom du
lanceur** de **Paramètres > Lanceur** la renomme), dans le lanceur
d'applications ou le menu Démarrer et sur le Bureau. L'entrée exécute
directement `gitpoulpi-desktop --launcher`, sans terminal, donc
**Onglet de démarrage depuis le lanceur** s'applique à elle. Ses fichiers ont
leurs propres noms, donc les raccourcis de l'interface terminal ne sont jamais
touchés. Sous Linux, l'entrée porte la classe de la fenêtre
(`gitpoulpi-desktop`), si bien qu'un dock range la fenêtre sous elle. Comme
celle de l'interface terminal, l'entrée suit d'elle-même un programme déplacé ou
une nouvelle couleur de pieuvre, à chaque démarrage. Le programme de bureau a sa
propre couleur de pieuvre : la ligne **Couleur de la pieuvre** de ses Paramètres
et sa fenêtre À propos la règlent (`desktop_logo_color`), et ni la couleur de
l'interface terminal ni celle du bureau ne change jamais l'autre.

Les alias de commande, l'entrée du PATH et le menu **Ouvrir dans GitPoulpi** du
gestionnaire de fichiers appartiennent à l'installation et lancent l'interface
terminal, comme lorsqu'on les crée depuis les Paramètres de l'interface
terminal.

## Paramètres : un fichier partagé, un fichier par interface

La fenêtre de bureau ouvre le même écran Paramètres que l'interface terminal
(mêmes pages, noms, recherche et lignes de palette) et écrit dans trois fichiers
du même dossier de configuration :

| Fichier | Contient | Écrit par |
|---|---|---|
| `config.toml` | Tout ce qui est commun : dépôts, comptes et intégrations, comportement de git, IA, MCP, mises à jour, installations, outils externes. | Les deux interfaces, la CLI. |
| `tui.toml` | Les paramètres d'interface de l'interface terminal et ses `[keybindings]`. | L'interface terminal seulement. |
| [`desktop.toml`](desktop-toml.md) | Les paramètres d'interface de la fenêtre de bureau et ses `[keybindings]`. | La fenêtre de bureau seulement. |

Un paramètre d'interface (langue, thème, couleurs du graphe, disposition,
colonnes, affichage des diffs et des images, dates, raccourcis clavier...) a
donc **une valeur par interface** : changer le thème dans la fenêtre de bureau ne
change pas celui de l'interface terminal, et inversement. La classification de
chaque clé est `KEY_HOME` dans `crates/gitpoulpi-config/src/split.rs`.

- **Un premier démarrage utilise les valeurs par défaut intégrées.**
  `desktop.toml` n'est pas copié depuis `tui.toml` : sans le fichier, la fenêtre
  démarre avec la langue **Auto** et le thème **Système**
  (`DesktopUiConfig::default()` dans
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, qui reprend chaque valeur
  par défaut partagée de `UiConfig::default()` dans
  `crates/gitpoulpi-config/src/schema/ui.rs`). Une valeur par défaut diffère de
  celle de l'interface terminal : **Avatars des auteurs**
  ([`ui.avatars`](desktop-toml.md#ui-dans-desktoptoml)) vaut **graphe** (celle
  de l'interface terminal est désactivée). Une valeur explicite dans le fichier
  l'emporte.
- **Terminal (16 couleurs) reste dans l'interface terminal.** Ce thème
  (`terminal`) n'utilise que les 16 couleurs propres du terminal et n'est pas
  lisible dans une fenêtre : la fenêtre de bureau ne le liste pas, et
  `gitpoulpi config set desktop.ui.theme terminal` le refuse. Un `desktop.toml`
  ou un `--theme` qui le nomme encore reçoit le thème par défaut **Système** ;
  le fichier est laissé tel quel.
- **Les modifications faites ailleurs s'appliquent en moins d'une seconde** :
  un éditeur de texte, la CLI ou une autre fenêtre.
- **Depuis la CLI**, les clés du bureau s'écrivent `desktop.ui.<clé>` :
  `gitpoulpi config set desktop.ui.theme nord` écrit `desktop.toml`, et
  `gitpoulpi config path` affiche son chemin sous `desktop_file`. La variable
  `GITPOULPI_DESKTOP_UI_<KEY>` remplace une clé le temps d'une exécution, comme
  `GITPOULPI_UI_<KEY>` pour l'interface terminal.
- **Raccourcis clavier** : **Paramètres > Clavier et souris** modifie la table
  [`[keybindings]`](desktop-toml.md#keybindings) de `desktop.toml`, avec la même
  syntaxe et les mêmes règles que celle de l'interface terminal (voir
  [Raccourcis clavier](keybindings.md#réaffecter)).
- `GITPOULPI_CONFIG_DIR` dirige la fenêtre vers un autre dossier de
  configuration, comme pour tout programme GitPoulpi.

### Paramètres propres à la fenêtre de bureau

- **Barre de menus** (Paramètres > Apparence) : Toujours visible, À l'appui sur
  Alt (par défaut : masquée jusqu'à `Alt` ou `F10`) ou Jamais (la palette de
  commandes atteint toujours chaque commande). Clé :
  [`ui.menu_bar`](desktop-toml.md#barre-de-menus-et-zoom).
- **Zoom (%)** (Paramètres > Apparence) : le zoom de toute la fenêtre, de 50 à
  300. Clé : [`ui.zoom_percent`](desktop-toml.md#barre-de-menus-et-zoom).
- **Polices** (Paramètres > Apparence) : une famille, une taille et une graisse
  pour chacune des parties interface, Log, panneau latéral, détails et code.
  Clés : [`ui.font_<area>_*`](desktop-toml.md#polices).
- **Texte chinois, japonais et coréen** : dans ces trois langues, la fenêtre
  dessine les caractères et leur ponctuation avec une seule police de la bonne
  région, la première installée parmi les polices habituelles du système
  (Microsoft YaHei, PingFang SC ou Noto Sans CJK SC pour le chinois, par
  exemple). Une police choisie sous **Polices** passe toujours en premier. Pour
  chacune de ces langues, GitPoulpi propose aussi une police dont le rendu est
  sûr : Noto Sans SC (8 Mo), Noto Sans JP (5 Mo) ou Noto Sans KR (5 Mo), depuis
  `raw.githubusercontent.com` (projet Noto CJK, licence SIL Open Font License).
  Elle est facultative. Un bandeau au-dessus du Log la propose une seule fois,
  en la recommandant quand aucune police adaptée n'est installée ; rien n'est
  téléchargé sans votre clic, et **Non merci** est retenu. **Détails...** ouvre
  l'explication complète dans les Paramètres. Une fois téléchargée, elle passe
  avant les polices du système. Seul GitPoulpi l'utilise : elle n'est pas
  installée sur le système. Sous Windows et macOS, elle dessine aussi les
  lettres latines de l'interface, et le code garde les polices du système.
  **Paramètres > Apparence > Polices** et les lignes `Polices :` de la palette
  de commandes permettent toujours de télécharger la police plus tard, ou de la
  supprimer. Le fichier est vérifié avant usage et conservé avec sa licence
  dans `~/.local/share/gitpoulpi/fonts` (Linux),
  `%APPDATA%\GitPoulpi\data\fonts` (Windows) ou `~/Library/Application
  Support/GitPoulpi/fonts` (macOS). Sur un ordinateur sans réseau, placez-y
  vous-même le même fichier, pris dans la [version Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  sous son propre nom (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` ou
  `NotoSansKR-Regular.otf`), puis redémarrez la fenêtre.
- **Espacement des lignes** et **Taille des cercles du graphe** (Paramètres >
  Journal et graphe) : l'espace entre deux lignes du Log et la taille des
  cercles du graphe. Clés :
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#aspect-du-log).
- **Aspect des commits de merge** (Paramètres > Journal et graphe) : la façon
  de dessiner un commit de merge : Point cerclé (un petit point entouré d'un
  anneau), Point plein (par défaut, un point rempli de la couleur de sa branche,
  un peu plus grand que les petits cercles) ou Avatar (l'image de l'auteur,
  comme sur les autres commits, seulement si **Avatars des auteurs** est réglé
  sur graph ou graphe et auteur ; sinon le point plein). Les autres commits ne suivent pas ce
  réglage : seul **Avatars des auteurs** décide s'ils affichent l'image de leur
  auteur. Clé :
  [`ui.log_node_style`](desktop-toml.md#aspect-du-log).
- **Aspect des commits** (Paramètres > Journal et graphe) : la façon de dessiner
  un commit sans avatar, c'est-à-dire tous les commits sauf les merges tant que
  **Avatars des auteurs** n'est réglé ni sur graph ni sur graphe et auteur :
  Anneau (par défaut, un petit anneau creux), Point plein (un petit point rempli
  de la couleur de sa branche, aussi large que l'anneau) ou Point cerclé (un
  petit point entouré d'un anneau). Si **Avatars des auteurs** est réglé sur
  graph ou graphe et auteur, les commits affichent l'image de leur auteur à la
  place ; les commits de merge suivent **Aspect des commits de merge**. Clé :
  [`ui.log_commit_style`](desktop-toml.md#aspect-du-log).

![Paramètres > Apparence dans la fenêtre de bureau, avec les lignes Barre de menus et Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/fr/desktop-settings.png)

La fenêtre retient aussi, dans `[ui]` de `desktop.toml`, ce que vous réglez en
faisant glisser : la
[taille et la position de la fenêtre, si elle est agrandie, et si le volet Refs et le volet de droite sont affichés et avec quelle largeur](desktop-toml.md#fenêtre-et-volets),
les
[largeurs des colonnes du Log et la colonne des commits à côté d'un diff](desktop-toml.md#colonnes-du-log-et-colonne-des-commits).
Les largeurs des colonnes du Log peuvent aussi être gardées
[par dépôt](desktop-toml.md#repospath). Une valeur hors limites dans le fichier
est ramenée dans sa plage. Chaque clé, sa valeur par défaut et sa plage :
[Référence de `desktop.toml`](desktop-toml.md).

### Paramètres que la fenêtre de bureau n'affiche pas

Ces paramètres n'existent qu'à cause de ce qu'est un terminal, donc les
Paramètres du bureau les laissent de côté (`offered_to()` dans
`crates/gitpoulpi-app/src/settings/rows.rs`, d'après `TERMINAL_ONLY_SETTINGS`
dans `crates/gitpoulpi-app/src/surface.rs` et les clés propres à `tui.toml` de
`KEY_HOME`). [Paramètres](settings.md) marque chacun d'eux
*(interface terminal seulement)*.

| Page | Paramètres |
|---|---|
| Lanceur | Terminal des raccourcis, Rouvrir dans ce terminal au double-clic |
| Agents et MCP | Ouvrir une fenêtre pour les agents, Commande de lancement (custom) |
| Apparence | Curseur de texte, Profondeur de couleur |
| Journal et graphe | Rendu du graphe, Protocole d'image, Redimensionnement des colonnes |
| Diff et éditeur | Largeur des annotations du blame, Éditeur de merge : côte à côte dès (colonnes) |
| Ouvrir dans | Suivre le dossier de l'onglet actif |
| Images | Sans protocole d'image |
| Clavier et souris | Protocole clavier kitty, Souris activée, Lignes par cran de molette |

**Redimensionnement des colonnes** ne choisit que la façon d'attraper une
frontière de colonne. La fenêtre de bureau redimensionne elle aussi en glissant
les colonnes du Log, du Radar et de la colonne des commits, toujours avec la
prise **line**.

Comme chaque ligne de l'onglet **Général** de **Clavier et souris** est un
paramètre de terminal, la fenêtre de bureau ne liste pas cet onglet : la page
s'ouvre directement sur ses **Raccourcis clavier**. Il en va de même pour tout
onglet des Paramètres sans aucune ligne.

## Ce qui reste dans l'interface terminal

Quelques commandes n'ont de sens que dans un terminal et sont absentes de la
fenêtre de bureau, de ses menus et de sa palette :

- **Faire défiler un volet latéralement** (`Alt+Left` / `Alt+Right` dans le
  volet Refs, les détails du commit, les fichiers modifiés et les modifications
  de travail, et **Affichage : Faire défiler le panneau vers la gauche/droite**) :
  les volets du bureau raccourcissent les noms longs avec des points de
  suspension et se redimensionnent plutôt en faisant glisser leur séparateur.
- **Onglet : Quitter et faire cd ici** et **Suivre le dossier de l'onglet
  actif** : ils laissent votre shell dans le dossier du dépôt quand GitPoulpi se
  ferme, et une fenêtre de bureau n'a pas de shell autour d'elle. Voir
  [Suivre le dossier de l'onglet actif](following-the-tab-folder.md).
- Les paramètres de terminal listés plus haut (profondeur de couleur, protocole
  clavier, capture de la souris, protocoles d'image et rendu texte des
  images, forme du curseur de texte, terminal lancé par le lanceur).

Tout le reste, du stage de lignes isolées à l'atelier de réécriture de
l'historique, en passant par l'éditeur de merge, les relectures, le Radar et
l'aide IA, est présent dans les deux.

Un refus qui propose des actions à la place (voir [Des actions proposées au lieu
d'un refus](log-and-history.md#des-actions-proposées-au-lieu-dun-refus)) ouvre
son menu au bouton **Push**, comme dans l'interface terminal. *Créer une branche
ici...* et *Choisir un autre nom...* demandent le nom dans une petite boîte de
dialogue.

![Le diff d'un fichier non indexé, avec les boutons Stage du hunk et Abandonner le hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/fr/desktop-diff.png)

## Gestes qui diffèrent

Les règles de la souris de [Souris et gestes](mouse-and-gestures.md)
s'appliquent, avec ces différences :

- **Les listes déroulantes des Paramètres choisissent en un seul clic** : un
  clic sur une entrée la choisit et ferme la liste, y compris dans les listes
  déroulantes qui ont un champ de recherche.
- **Le pointeur change toujours de forme** : aucune prise en charge par le
  terminal n'est nécessaire (les formes de pointeur de l'interface terminal
  dépendent du terminal, voir
  [Forme du pointeur de la souris](mouse-and-gestures.md#forme-du-pointeur-de-la-souris)).
- **La copie va directement dans le presse-papiers du système** ; la séquence
  de presse-papiers du terminal (OSC 52) et ses limites via SSH ne s'appliquent
  pas.
- **Les noms longs sont raccourcis, pas défilés** : là où l'interface terminal
  fait défiler un volet latéralement, faites glisser le séparateur du volet pour
  en voir davantage.
- **La saisie passe par l'entrée de texte du système**, donc les touches mortes
  et la composition des méthodes de saisie fonctionnent dans l'éditeur.
- **`Alt` et `F10`** affichent la barre de menus tant qu'elle est masquée. Un
  appui bref sur `Alt` donne le clavier à la barre : les flèches s'y déplacent,
  `Down` ou `Enter` ouvre un menu, et `Esc` ou un clic ailleurs la masque de
  nouveau. Avec la barre de menus réglée sur Jamais, ils ne font rien.

## Développeurs

La façon dont la fenêtre de bureau est compilée, lancée et testée est décrite
dans [`desktop/README.md`](../../../desktop/README.md) ; la décision de
conception est l'[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
