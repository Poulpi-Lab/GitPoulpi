[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · **Français** · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Référence de `config.toml`

Chaque clé de `config.toml`, sa valeur par défaut et ce qu'elle fait : les paramètres communs à toutes les façons d'utiliser GitPoulpi. Où se trouve le fichier et comment une valeur est choisie : [Référence de configuration](config-reference.md). Les paramètres de l'interface terminal sont dans [`tui.toml`](tui-toml.md).

Dans les tableaux, **Redémarrage** signifie que la valeur est lue au démarrage ; tout le
reste s'applique aussitôt (ou à la prochaine actualisation, au prochain fetch ou à la
fermeture des Paramètres).

## `[general]`

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `general.default_backend` | `"git2"` | L'ancienne orthographe du moteur Git principal : `git2` ou `system`. Toujours lue quand `git_backend.main` n'est pas défini (et sa variable ou `--backend` l'emportent toujours sur un `git_backend.main` du fichier). Les Paramètres écrivent `git_backend.main` et retirent cette clé. Voir [`[git_backend]`](#git_backend-quelle-implémentation-fait-le-travail-de-git). |
| `general.auto_stash` | `"ask"` | Quand des modifications locales bloquent un checkout (y compris celui d'une nouvelle branche), un pull, un merge, un rebase, un cherry-pick, un revert ou un pop/apply de stash : `ask` (une boîte de dialogue dans la TUI ; la CLI et MCP échouent et nomment `--autostash`), `always` (stash, exécution, pop) ou `never` (refuser). Voir [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | L'auto-stash prend aussi les fichiers non suivis. |
| `general.initial_commits_in_graph` | `5000` | Commits que le Log charge d'abord (au moins 500). Plus élevé coûte de la mémoire et du temps de dessin sur les énormes dépôts. |
| `general.lazy_load_commits_in_graph` | `true` | Charge les commits plus anciens quand vous défilez près de la fin. Désactivé : le Log s'arrête au nombre initial. |
| `general.commits_per_lazy_page` | `1000` | Commits par page en arrière-plan (au moins 50). |
| `general.max_commits_in_graph` | `100000` | Où s'arrête le chargement progressif (environ 300 octets par commit) ; `0` = aucune limite. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch All en arrière-plan toutes les N minutes, 0 à 60 ; `0` = désactivé. **Redémarrage.** |
| `general.auto_fetch_interval_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent l'intervalle : `minutes`, `hours` ou `auto`. Affichage seulement : l'intervalle est toujours de `auto_fetch_interval_minutes` minutes. `auto` (et une configuration sans cette clé) prend la plus grande unité qui divise exactement les minutes (60 s'affiche « 1 heure », 45 « 45 minutes ») ; une unité qui ne convient pas est ignorée. Les Paramètres écrivent les deux clés ; un GitPoulpi plus ancien ignore l'unité et lit toujours les minutes. |
| `general.fetch_on_tab_open` | `true` | Fetch All à l'ouverture d'un onglet (sauté si GitPoulpi a fait un fetch de ce dépôt il y a moins de 60 s). |
| `general.post_quantum_tls` | `true` | Propose l'échange de clés hybride post-quantique X25519MLKEM768 sur les connexions sécurisées propres à GitPoulpi : hébergement et suivi de tickets, fournisseurs d'IA, avatars, polices et téléchargements de mises à jour. Activé par défaut. Désactivez-le si un proxy ou un ancien serveur refuse la connexion. Le trafic de git lui-même (SSH compris) n'est pas concerné. Un changement s'applique dès la connexion suivante. L'étape d'une mise à jour qui s'exécute avec les droits d'administrateur ne lit pas ce fichier et propose toujours le groupe hybride. |
| `general.auto_prune` | `true` | Les fetchs élaguent aussi les branches de suivi distant disparues. Non annulable : une ref élaguée revient au fetch suivant si la branche réapparaît. Mettez `false` pour les garder. |
| `general.auto_prune_tags` | `false` | Un fetch supprime aussi les tags locaux que le distant a supprimés (seulement ceux qui y étaient ; un tag que vous n'avez jamais poussé est conservé). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Actualisation des listes de pull requests / tickets et de la pastille de la barre d'outils, 0 à 120 ; `0` = seulement à la demande et sur événement. |
| `general.hosting_refresh_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent l'actualisation : `minutes`, `hours` ou `auto`, lue comme `general.auto_fetch_interval_unit`. Affichage seulement. |
| `general.hosting_post_as` | `""` | Le nom sous lequel les messages vers un hébergeur sont publiés quand le jeton du dépôt est celui d'un bot (un jeton de GitHub App), p. ex. `my-app[bot]` : affiché dans chaque éditeur Markdown et utilisé pour reconnaître vos propres commentaires. Vide : demandé à l'hébergeur, sinon appris au premier message publié. Un dépôt peut le remplacer (Paramètres, SSH et identifiants du dépôt). |
| `general.keep_submodules_up_to_date` | `false` | Après un checkout ou un pull, `git submodule update --init --recursive` quand un sous-module n'est plus aligné. Voir [Sous-modules](submodules.md). |
| `general.default_branch_name` | `"main"` | Première branche d'un dépôt créé avec Init ; vide laisse git décider. Ne renomme rien. |
| `general.delete_orig_files_after_merge` | `false` | Après un merge abouti, supprime les fichiers de sauvegarde `*.orig`. |
| `general.optimistic_display` | `false` | « Afficher tout de suite les changements de refs » : la suppression, le renommage, la création ou le fast-forward d'une branche et la création, le déplacement ou la suppression d'un tag montrent aussitôt leur résultat attendu (la pastille retirée, déplacée ou ajoutée, en italique comme en attente) jusqu'à l'arrivée des vraies refs ; une action qui échoue est annulée et la ligne d'état le dit. Une action sur une ref en attente est refusée, avec la raison, jusque-là. S'applique immédiatement. |
| `general.remember_tabs` | `true` | Rouvre les onglets de la dernière session. Désactivé, un lancement dans un dépôt n'ouvre que ce dépôt, et un lancement hors d'un dépôt n'ouvre que l'Accueil. **Redémarrage.** |
| `general.radar_enabled` | `true` | Le [Radar](radar.md) : son onglet, ses commandes de palette, `Alt+R` et sa récupération en arrière-plan. Désactivé, tout cela est masqué et rien n'est récupéré pour lui. S'applique immédiatement ; absent d'un build sans la fonctionnalité `radar`. |
| `general.startup_tab_in_repo` | `"current-repo"` | L'onglet sur lequel s'ouvre un démarrage lorsque le dossier de lancement se trouve dans un dépôt: `"current-repo"` (l'onglet de ce dépôt, ouvert si besoin), `"last"` (l'onglet actif à la dernière fermeture), `"home"` ou `"radar"`. Un dépôt donné avec `--repo` ouvre toujours son propre onglet. `"last"` vaut Accueil avec `remember_tabs` désactivé ou si rien n'est mémorisé ; `"radar"` vaut Accueil si le Radar est désactivé ou absent du build. Lu une seule fois au démarrage ; demande un redémarrage. |
| `general.startup_tab_outside_repo` | `"home"` | L'onglet sur lequel s'ouvre un démarrage lorsque le dossier de lancement n'est pas un dépôt (un dossier personnel, par exemple): `"home"`, `"last"` ou `"radar"`. `"last"` vaut Accueil avec `remember_tabs` désactivé ou si rien n'est mémorisé ; `"radar"` vaut Accueil si le Radar est désactivé ou absent du build. Lu une seule fois au démarrage ; demande un redémarrage. |
| `general.startup_tab_launcher` | `"last"` | L'onglet sur lequel s'ouvre un démarrage lorsque GitPoulpi est lancé depuis le raccourci du bureau ou du menu Démarrer qu'il a créé (il passe `--launcher`), quel que soit le dossier: `"home"`, `"last"` ou `"radar"`. Prioritaire sur les deux réglages ci-dessus. `"last"` vaut Accueil avec `remember_tabs` désactivé ou si rien n'est mémorisé ; `"radar"` vaut Accueil si le Radar est désactivé ou absent du build. Lu une seule fois au démarrage ; demande un redémarrage. |
| `general.group_worktree_tabs` | `true` | Garde les onglets des worktrees liés d'un dépôt juste après l'onglet de ce dépôt : à l'ouverture d'un worktree, quand un onglet de worktree est déplacé ailleurs (il revient se coller à son groupe ; l'onglet du dépôt est la tête du groupe et ses worktrees le suivent) et quand le paramètre est activé. Désactivé, les onglets restent où vous les mettez. |
| `general.undo_depth` | `100` | Combien d'opérations l'annulation peut remonter ; `0` = illimité. |
| `general.conflict_detection` | `true` | Détection proactive des conflits : un badge sur le Log quand fusionner la branche courante dans la branche dont elle est partie provoquerait un conflit, calculé en arrière-plan (un merge en mémoire : rien ne change dans vos fichiers, l'index ni les refs). Un dépôt peut la désactiver pour lui-même (`[preferences] conflict_detection`). Les branches de base qu'elle compare ont leurs propres listes : [`[conflict_prevention]`](#conflict_prevention-listes-de-branches-de-base). Voir [Résoudre les conflits de merge](merge-conflicts.md#prévention-des-conflits). |
| `general.dev_mode` | absent (automatique) | Pour qui compile GitPoulpi depuis un dépôt cloné ; jamais affiché dans les Paramètres. Absent : activé quand l'exécutable en cours se trouve dans `<checkout>/target/<profile>/` (`Cargo.toml` et `crates/gitpoulpi-tui` à côté de `target`). `true` / `false` le force. Le mode développeur ne débloque que `ui.launcher_build`. Le build de l'espace de travail du bureau compte aussi : `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Enregistre ce qu'un shell ou un agent IA fait aux branches, aux tags, aux stashes et à HEAD comme des entrées de l'historique d'annulation, marquées extérieures, pour que `Ctrl+Z` puisse les reprendre. Les modifications de fichiers ne sont jamais capturées. Nécessite `undo_enabled`. Voir [Annuler et rétablir](undo-redo.md#changements-faits-en-dehors-de-gitpoulpi). |
| `general.undo_enabled` | `true` | `false` : aucune comptabilité d'annulation (le plus rapide), l'historique d'annulation est effacé, les boutons Annuler/Rétablir disparaissent. Voir [Annuler et rétablir](undo-redo.md). |
| `general.active_profile` | `""` | Identifiant de l'identité `[[profiles]]` avec laquelle les commits sont faits. Vide, ou un profil dont le nom ou l'e-mail est vide : `user.name` / `user.email` de git. |
| `general.external_editor` | `""` | Commande de l'élément *Ouvrir dans l'éditeur* d'un fichier, p. ex. `code -r {file}`. Vide : VS Code s'il est installé, sinon le défaut du système. |
| `general.external_diff_tool` | `""` | Commande pour *Ouvrir dans l'outil de diff externe* : `{local}` (version commitée / HEAD), `{remote}` (version de l'arbre de travail / de l'index). Vide : `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Commande pour *Ouvrir dans l'outil de merge externe* sur une carte de conflit (un fichier binaire, LFS ou trop gros) : `{base}`, `{local}` (A, courant), `{remote}` (B, entrant) et `{merged}` (le fichier où l'outil écrit le résultat ; GitPoulpi le stage quand l'outil se termine avec succès). Vide : `git mergetool --no-prompt`. |
| `general.file_explorer` | selon l'OS | Commande pour *Afficher dans le dossier* : `{path}` (le fichier), `{dir}` (son dossier). Défauts : `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Les trois modèles de commande sont d'abord découpés en arguments (`"..."` regroupe un
mot), puis les marqueurs sont remplis, si bien que les chemins avec des espaces restent un
seul argument. Aucun shell n'intervient.

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` dans `config.toml`

Les quelques clés `[ui]` qui sont les mêmes quelle que soit l'interface utilisée : les outils externes de cette machine, l'identité de cette installation, les services réseau interrogés pour les avatars, et les valeurs par défaut de `log --format mermaid`. Elles sont lues dans `config.toml` seulement ; les autres clés `[ui]` sont dans [`tui.toml`](tui-toml.md#ui-dans-tuitoml).

**Ouvrir un dossier ailleurs**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.open_in` | *(absent)* | La liste [Ouvrir dans](open-in.md), un tableau de tables `[[ui.open_in]]` avec `label` et `command`. Absent signifie « pas encore configuré » : la liste est calculée à partir des anciennes clés `ui.terminal_launch*` (une valeur autre que `auto` devient la première entrée), de l'explorateur de fichiers de l'OS, des multiplexeurs et terminaux détectés d'après l'environnement (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) et des éditeurs trouvés dans le `PATH`. Le premier enregistrement depuis les Paramètres écrit la liste. `open_in = []` est une liste vide. Non réglable avec `config set` (modifiez le fichier). |
| `ui.open_in_default` | `""` | Libellé de l'entrée que lance « Ouvrir dans par défaut » ; vide ou inconnu signifie la première entrée. |
| `ui.terminal_launch` | `"auto"` | Hérité, voir plus bas et [Ouvrir dans](open-in.md). Comment l'ancien *Terminal ici* ouvrait un terminal : `auto` (le préréglage `ui.launch`, sinon `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), un préréglage, ou `custom`. |
| `ui.terminal_launch_command` | `""` | Le modèle `custom` ; `{repo}` est le dossier. |

Les **commandes `ui.open_in`** sont d'abord découpées en arguments (espaces, `'...'`, `"..."`), puis les variables sont substituées dans chaque argument, si bien qu'un dossier avec des espaces reste un seul argument ; aucun shell n'intervient sauf si la commande en lance un (`sh -c '... "$GITPOULPI_CWD"'`). Variables : `${cwd}` (le dossier de l'onglet), `${repo}` (racine du dépôt), `${name}` (nom de base du dossier), `${branch}` (vide en HEAD détaché), `${web_url}` (la page web du distant `origin` quand c'est un projet GitHub ou GitLab, sinon vide ; une entrée qui l'utilise refuse de s'exécuter quand elle est vide), `${env:NAME}` (vide si non définie). L'ancien `{repo}` signifie encore `${cwd}`. Tout autre `${...}` est une erreur qui le nomme. Exemple :

```toml
[ui]
open_in_default = "Herdr: new tab"

[[ui.open_in]]
label = "Herdr: new tab"
command = "herdr tab create --workspace ${env:HERDR_WORKSPACE_ID} --cwd ${cwd} --focus"

[[ui.open_in]]
label = "VS Code"
command = "code ${cwd}"
```

Hérité : `ui.terminal_launch` et `ui.terminal_launch_command` sont encore lus (ils amorcent la liste tant que `ui.open_in` est absente : `custom` devient « Terminal (custom) » avec `{repo}` réécrit en `${cwd}`, un identifiant de préréglage devient ce préréglage) mais sont remplacés par `ui.open_in`.

**Éditeurs d'images**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.image_editors` | *(absent)* | Les éditeurs d'images « Éditer avec », un tableau de tables `[[ui.image_editors]]` avec `label` et `command`. Absent signifie « pas encore configuré » : la liste est celle des éditeurs détectés sur cette machine (programmes dans le `PATH`, installations Flatpak, dossiers d'installation connus sous Windows, `/Applications` sous macOS), puis l'application par défaut de l'OS. Le premier enregistrement depuis les Paramètres écrit la liste. `image_editors = []` est une liste vide. Non réglable avec `config set` (modifiez le fichier). |
| `ui.image_editor_default` | `""` | Libellé de l'éditeur que lance « Éditer avec par défaut » ; vide ou inconnu signifie la première entrée. |

Les **commandes `ui.image_editors`** sont d'abord découpées en arguments (espaces, `'...'`, `"..."`), puis les variables sont substituées dans chaque argument, si bien qu'un chemin avec des espaces reste un seul argument ; aucun shell n'intervient. Variables : `${file}` (le chemin absolu de l'image), `${dir}` (son dossier), `${name}` (son nom de fichier), `${repo}` (la racine du dépôt, vide pour une copie temporaire), `${env:NAME}` (vide si non définie). Tout autre `${...}` est une erreur qui le nomme. Une image qui n'est pas le fichier de l'arbre de travail (la version d'un commit, l'index, un fichier supprimé) est ouverte comme une **copie temporaire en lecture seule**, si bien qu'un éditeur ne peut pas toucher le dépôt. Les éditeurs sans ligne de commande (Affinity Photo du Microsoft Store, certaines installations de Photoshop) ne sont pas dans les préréglages : écrivez une entrée personnalisée. Exemple :

```toml
[ui]
image_editor_default = "GIMP"

[[ui.image_editors]]
label = "GIMP"
command = "gimp ${file}"

[[ui.image_editors]]
label = "Paint.NET"
command = "\"C:\\Program Files\\paint.net\\paintdotnet.exe\" ${file}"
```

**Lanceur et identité**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.logo_color` | `""` | Coloris du logo dans la fenêtre À propos, un slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`) ; vide ou inconnu signifie le défaut du build (`lavender`). Écrit quand vous cliquez sur le logo ou choisissez une couleur dans À propos. |
| `ui.command_alias` | `""` | Le nom de la commande qui démarre GitPoulpi depuis un terminal, par exemple `gp` (Paramètres > Lanceur, `gitpoulpi alias create`). Vide : aucun. Lettres, chiffres, `-`, `_` et `.` uniquement. C'est seulement le nom qu'utilise le bouton **Créer : alias de commande** ; rien n'existe tant que vous ne le créez pas. |
| `ui.command_alias_add` | `""` | Le nom de la seconde commande, par exemple `gpa`, qui exécute `gitpoulpi --add` : elle ouvre le dossier courant dans un nouvel onglet du GitPoulpi déjà lancé (Paramètres > Lanceur, `gitpoulpi alias create gpa --add`). Vide : aucune. Mêmes règles de nom ; créée avec `ui.command_alias` par le bouton **Créer**. |
| `ui.launcher_build` | `"current"` | Mode développeur seulement (voir `general.dev_mode` ; affiché dans Paramètres > Lanceur seulement alors, ignoré sinon). `"current"` : les raccourcis et l'alias de commande lancent la version qui les a créés. `"newest"` : ils lancent la version la plus récemment compilée entre `target/dist` et `target/release` du dépôt cloné, décidée à chaque clic, et lancer l'une ou l'autre ne les réécrit jamais. Pour le programme de bureau, `"newest"` choisit entre `desktop/target/dist` et `desktop/target/release`, jamais un build du terminal. |

**Recherche d'avatars**

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Ordre de recherche : `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Un hôte GitLab n'est interrogé que via un profil connecté. |

**Valeurs par défaut de Mermaid** (`log --format mermaid` ; le Copier en gitGraph Mermaid du Log mémorise ses choix depuis la fenêtre)

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Détail du Copier en gitGraph Mermaid du Log : `structure`, `refs`, `subjects`, `full` (mémorisé depuis la fenêtre ; la valeur par défaut de `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Direction de ce graphe : `lr` (de gauche à droite) ou `tb` (de haut en bas). |
| `ui.mermaid_fence` | `false` | Entoure le script Mermaid copié d'une clôture de code `mermaid`. |
| `ui.mermaid_subject_width` | `40` | Les sujets des commits sont coupés à ce nombre de caractères dans les ids Mermaid (`subjects`, `full`). |

## `[editor]`

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `editor.tab_size` | `4` | Colonnes par taquet de tabulation, 1 à 8 (éditeur et diffs). |
| `editor.eol` | `"auto"` | Fin de ligne que l'éditeur intégré écrit : `auto` (garder celle du fichier), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Couleurs de langage dans l'éditeur. |
| `editor.line_numbers` | `true` | Numéros de ligne dans l'éditeur et les diffs. |
| `editor.follow_selection` | `true` | Tant que l'éditeur est ouvert, sélectionner un autre fichier dans le volet de droite l'ouvre aussi dans l'éditeur, après avoir proposé d'enregistrer les modifications non sauvegardées. Un fichier qui ne peut pas être édité s'ouvre dans sa vue habituelle. Seulement pour les modifications de travail : un fichier choisi dans un commit quitte l'éditeur pour le diff de ce commit. |

## `[git]`, `[credentials]`, `[ssh]`

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `git.pull_mode` | `"merge"` | Ce que fait Pull (bouton, `Ctrl+G p`, `Git : Pull`) : `merge` (fast-forward quand possible), `ff_only`, `rebase`. Toujours passé explicitement à git. L'ancien `fetch_all` se lit comme `merge`. |
| `git.push_behavior` | `"direct"` | `direct` pousse vers le distant par défaut ; `ask` montre d'abord le menu des distants. |
| `git.push_group_preflight` | `true` | Avant de pousser une branche vers plusieurs distants, vérifie d'abord chaque cible (`ls-remote`, plus un fetch de ce distant seulement quand il diffère), pour qu'un problème sur un distant suivant soit trouvé avant le premier push. |
| `git.commit_graph_maintenance` | `true` | Tient à jour le fichier commit-graph de git (`objects/info/commit-graph`, le seul fichier que libgit2 lit aussi) de chaque dépôt ouvert : le démon l'écrit avec `git commit-graph write --reachable --changed-paths` quand il manque ou qu'une pointe de branche n'y figure pas (nouveaux commits, un fetch), quelques secondes après une requête pour le dépôt, en basse priorité, une écriture à la fois, jamais par-dessus le verrou d'un autre programme. Respecte `core.commitGraph = false`. `false` : GitPoulpi ne l'écrit jamais. Activé par défaut parce que git lui-même tient ce fichier par défaut (`gc.writeCommitGraph`) et que c'est un cache, pas un réglage : rien ne change dans votre configuration. S'applique immédiatement. |
| `git.merge_fast_forward` | `"never"` | Ce que fait un merge que vous lancez (menu de la branche, glisser-déposer, palette, `gitpoulpi merge`) quand la branche pourrait avancer en fast-forward : `never` crée toujours un commit de merge (`--no-ff`), `allowed` fait un fast-forward quand c'est possible (le comportement par défaut de git, `merge.ff` s'applique), `only` fait un fast-forward ou refuse. Le choix propre à un dépôt (Paramètres > Options de merge, `merge_fast_forward` dans son `repo-state.toml`) l'emporte ; les options `--ff`, `--no-ff` et `--ff-only` de la CLI l'emportent sur les deux. Appliqué à chaud. |
| `git.default_encoding` | `"utf-8"` | Encodage du texte qui **n'est pas** de l'UTF-8 valide (contenus de fichiers, blame, diffs, messages de commit sans en-tête `encoding`) : tout libellé WHATWG (`windows-1252`, `shift_jis`, ...). Affichage seulement ; le stage ne réencode jamais. Un dépôt peut le remplacer. |
| `git.lfs_enabled` | `true` | Afficher et piloter Git LFS. Un dépôt peut le remplacer. Voir [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Avant un pull ou un push d'un dépôt qui utilise LFS, installe ses filtres LFS / hook pre-push (`git lfs install --local`, ce dépôt seulement) quand ils manquent. Voir [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Non utilisées* : les `core.autocrlf` / `core.eol` d'un dépôt sont des paramètres propres à git, modifiés dans Paramètres > Git et encodage (ou `gitpoulpi repo-config`). Il en va de même pour `core.fsmonitor` et `core.untrackedCache` (les interrupteurs de la page écrivent `true` ou retirent la clé). |
| `credentials.https_mode` | `"credential_helper"` | Authentification HTTPS pour fetch, pull, push, clone : `credential_helper` (celui de git), `prompt` (ignore les assistants ; git demande dans un terminal, il échoue donc dans le démon d'arrière-plan), `none` (distants publics seulement). Les anciennes valeurs `encrypted_file` se lisent comme `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Type créé par *Générer une paire de clés* : `ed25519`, `rsa` (4096 bits) ou `ecdsa` (NIST P-256) ; le fichier est `gitpoulpi_<type>`. SSH lui-même utilise toujours votre ssh-agent et votre configuration ssh. |
| `ssh.private_key_path`, `ssh.public_key_path` | non défini | Enregistrés par *Générer une paire de clés*. Quand `ssh.private_key_path` est défini, fetch, pull, push et clone lancent git avec `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes` ; `ssh.public_key_path` fait la même chose (ssh choisit la clé correspondante de l'agent) quand le chemin privé est vide. Un `GIT_SSH_COMMAND`/`GIT_SSH` dans l'environnement ou un `core.sshCommand` dans la configuration git (l'épingle par dépôt, `gitpoulpi ssh-command set --key`) l'emporte. Lus avant chaque transfert, si bien que les modifications s'appliquent au suivant. |

## `[git_backend]` (quelle implémentation fait le travail de git)

Paramètres > **Moteur Git**. En direct : le démon les lit à chaque requête, donc un
changement s'applique à l'opération suivante sans redémarrage (une option `--backend`
avec laquelle le démon a été démarré l'emporte toujours pour le moteur principal).

```toml
[git_backend]
main = "system-git"           # absent: general.default_backend, else libgit2

[git_backend.operations]
status = "libgit2"            # absent or "inherit": the main backend
```

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `git_backend.main` | non défini (libgit2) | `libgit2` (dans le processus, aucun processus pour la plupart des lectures ; il confie toujours au programme `git` ce qu'il ne sait pas faire exactement comme git), `system-git` (le `git` installé) ou `wsl` (git dans une distribution WSL, Windows uniquement, voir [Git dans WSL](#git-dans-wsl)). Les anciens mots `git2` et `system` sont acceptés. |
| `git_backend.wsl_distro` | `""` | La distribution WSL dans laquelle `wsl` lance git, telle que `wsl --list` la nomme ; vide : la distribution par défaut de WSL. La valeur propre à un dépôt l'emporte. |
| `git_backend.operations.repository` | `"inherit"` | Ouvrir et créer des dépôts (il n'y a pas encore de dépôt, donc le choix propre à un dépôt ne s'applique pas). |
| `git_backend.operations.status` | `"inherit"` | Le statut et l'état du rebase. libgit2 utilise toujours `git` dans un dépôt LFS et pendant un rebase en cours. |
| `git_backend.operations.log` | `"inherit"` | Le Log, les messages et statistiques des commits, le reflog, les noms du mailmap. libgit2 utilise toujours `git` pour un log filtré par chemin. Le nombre total de commits relève de `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Les diffs. libgit2 utilise toujours `git` pour les diffs de l'arbre de travail et de l'index dans un dépôt LFS. |
| `git_backend.operations.blame` | `"inherit"` | Le blame. |
| `git_backend.operations.files` | `"inherit"` | Contenus de fichiers, listes d'arbres, recherche dans l'arbre, listes de pointeurs LFS. |
| `git_backend.operations.refs` | `"inherit"` | Listes de branches, tags, distants, stashs, worktrees et sous-modules ; résolution de révisions, bases de merge, avance/retard. |
| `git_backend.operations.conflicts` | `"inherit"` | Listes et stages des conflits, prédiction des conflits. Une fois qu'il y a des conflits, leur liste et le merge à 3 voies d'un fichier utilisent `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, abandon des modifications. Les hunks et les lignes, et tout ce qui se passe dans un dépôt LFS, utilisent `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Avec des hooks de commit, ou pour terminer un merge, un cherry-pick ou un revert, libgit2 confie le commit à `git`. |
| `git_backend.operations.branches` | `"inherit"` | Créer, renommer, supprimer, définir l'upstream, fast-forward. Le fast-forward de la branche courante, et tout ce qui se passe dans un dépôt LFS, utilisent `git`. |
| `git_backend.operations.tags` | `"inherit"` | Créer, supprimer, annoter, déplacer des tags. |
| `git_backend.operations.reset` | `"inherit"` | Reset : seul `soft` est fait par libgit2 ; `mixed` et `hard` utilisent toujours `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword et amend. |
| `git_backend.operations.config` | `"inherit"` | La configuration git du dépôt, sa commande SSH, les URL des distants (un distant encore sans URL utilise `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Les instantanés de l'historique d'annulation ; l'historique d'annulation lui-même essaie d'abord libgit2, quel que soit le choix. |

Chaque clé `git_backend.operations.*` ci-dessus accepte `inherit`, `libgit2`, `system-git` ou `wsl` (Windows uniquement).

Les familles que seul un programme git fait acceptent `inherit`, `system-git` ou `wsl` (Windows uniquement) ; `libgit2` est accepté mais n'y répond jamais. `inherit` utilise le moteur principal quand c'est un programme git (`system-git` ou `wsl`), sinon `system-git`.

| Clé | Défaut | Ce qu'elle couvre |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, vérifications de distants et refs distantes. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, une branche de suivi extraite, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick et revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktrees. |
| `git_backend.operations.submodules` | `"inherit"` | Sous-modules. |
| `git_backend.operations.rewrite` | `"inherit"` | Réécriture d'historique, découpage de commit, modifications du mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Fichiers de patch, `git am`, abandons de hunks. |
| `git_backend.operations.file_history` | `"inherit"` | L'historique d'un fichier. |
| `git_backend.operations.patch_ids` | `"inherit"` | Équivalence par patch-id (`git cherry`). Le patch-id de libgit2 n'est pas celui que git compare. |
| `git_backend.operations.remotes` | `"inherit"` | Ajouter, renommer, supprimer des distants. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Résolution des conflits. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Extraction partielle. |
| `git_backend.operations.file_edits` | `"inherit"` | Modifications d'ignore, d'attributs et de fins de ligne, suppression de fichiers. |
| `git_backend.operations.recovery` | `"inherit"` | Opérations interrompues, verrou de l'index, commits perdus. |

`gitpoulpi config set` refuse `wsl` hors Windows ; un fichier qui le nomme (synchronisé depuis une machine Windows) se charge quand même, et là git système fait ce travail. L'option `--backend` ne connaît que `git2` et `system`.

Un dépôt les remplace dans son `repo-state.toml` (`[preferences.git_backend]`,
même forme). Du plus fort au plus faible : le choix du dépôt pour l'opération, le `main` du
dépôt, le choix global pour l'opération, le `main` global.

### Git dans WSL

`wsl` lance git dans une distribution Linux du Sous-système Windows pour Linux. Il faut WSL, une distribution et git 2.34 ou plus récent dedans ; sinon chaque opération envoyée là échoue avec un message disant ce qui manque, et les Paramètres ne proposent pas le choix. GitPoulpi lance un seul `wsl.exe` par distribution pour toutes ses commandes git (lancer `wsl.exe` coûte bien plus que la plupart des commandes git), qui exécute un petit assistant copié dans `~/.cache/gitpoulpi/` de la distribution à la première utilisation. Les distributions WSL 1 et WSL 2 fonctionnent toutes les deux : GitPoulpi ne parle qu'à `wsl.exe`. Pour un dépôt sur un lecteur Windows, WSL 1 est en général le plus rapide pour git (il lit le lecteur directement, là où WSL 2 passe par une couche de partage de fichiers) ; pour un dépôt dans le système de fichiers de la distribution, c'est WSL 2.

| Sujet | Ce qui se passe |
|---|---|
| Chemins | Les chemins Windows deviennent des chemins WSL et inversement : `C:\x` devient `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (ou `\\wsl$\...`) devient `/x` dans cette distribution. Un dépôt dans une autre distribution, ou sur un partage réseau, est inaccessible. |
| Fins de ligne | Git pour Windows définit généralement `core.autocrlf` dans sa propre configuration, que Git dans WSL ne lit pas. Pour une copie de travail sur un lecteur Windows, GitPoulpi donne à Git dans WSL les `core.autocrlf` et `core.eol` de Windows comme configuration système, pour que les deux voient les mêmes fichiers ; votre `~/.gitconfig` WSL et la configuration du dépôt l'emportent toujours. |
| Modes de fichier | Sur un lecteur Windows, les fichiers apparaissent comme exécutables pour Linux ; les dépôts créés par Git pour Windows ont `core.filemode = false`, que Git dans WSL respecte. Un dépôt créé par Git dans WSL sur un lecteur Windows obtient la même réponse de git lui-même. |
| Un seul côté par dépôt | Git pour Windows et Git dans WSL enregistrent des détails de fichier différents dans l'index : quand l'un le rafraîchit, l'autre relit tous les fichiers. Gardez un dépôt d'un seul côté : les Paramètres et le log avertissent quand les opérations sur l'index d'un dépôt sont réparties entre les deux. |
| Distants et configuration | Les valeurs écrites dans la configuration du dépôt gardent leur orthographe, pour que les outils Windows puissent encore les utiliser : un distant ajouté comme `C:\x\repo.git` le reste, et Git dans WSL l'atteint par une réécriture d'URL que GitPoulpi lui donne pour chaque commande réseau (la forme `file:///C:/...` de Git LFS aussi). Les autres valeurs de configuration contenant des chemins Windows (un assistant d'identifiants ou une commande de hook, une clé de signature, un `lfs.url`) ne sont pas traduites. |
| Rafraîchissement de l'index | Avant les commandes qui se fient aux détails de fichier de l'index sans les vérifier (`reset`, `read-tree`, `sparse-checkout`), GitPoulpi rafraîchit l'index pour Git dans WSL, pour que les détails enregistrés par Git pour Windows ne lui fassent pas refuser un fichier comme modifié. |
| Worktrees | Un worktree créé par Git dans WSL enregistre des chemins Linux dans son fichier `.git`, que les outils Windows ne peuvent pas suivre (et inversement). |
| Reftable | Un dépôt au format reftable demande git 2.45 ou plus récent dans la distribution. |
| Identifiants | Git dans WSL utilise l'assistant d'identifiants de sa propre configuration. Pour partager le Gestionnaire d'informations d'identification de Git pour Windows, définissez dans WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. La connexion propre à un dépôt définie dans GitPoulpi s'applique toujours, ses chemins de programme traduits. |
| SSH | Le `ssh`, les clés et l'agent de la distribution. Un fichier de clé sur un lecteur Windows est en général refusé par ssh là-bas (ses permissions paraissent trop ouvertes). |
| Hooks, LFS, signature | Les hooks s'exécutent sous Linux (avec les outils Linux) ; Git LFS demande `git-lfs` installé dans la distribution ; la signature utilise le `gpg` ou le ssh de la distribution. |

## `[[integrations]]` (hébergeurs et suivi de tickets)

Écrit par Paramètres > Intégrations ou `gitpoulpi hosting integrations add`. Chaque type a
un client (jetons personnels seulement, pas d'OAuth).

```toml
[[integrations]]
id = "corp"                         # what --id takes; the token is stored under integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # the API root is derived from it
token_ref = "integration:corp"      # a reference, never the token
name = "Corp GitLab"                # optional display name
account = "me@example.com"          # optional, see below
enabled = true                      # false: ignored for host matching
```

Un serveur auto-hébergé peut être en http simple : `url = "http://localhost:3000"` est gardé
tel quel (le schéma et le port servent à chaque requête, et un distant sur cet hôte
correspond au profil). Un jeton envoyé en http simple circule en clair : n'utilisez
http que sur un réseau local ou de confiance.

`kind` accepte aussi `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` et `gerrit`
(Gitea et Forgejo partagent un seul client ; un profil Forgejo vaut par défaut `https://codeberg.org`). Jira,
Trello, Linear, YouTrack et Redmine ne sont que des outils de suivi de tickets ; Gerrit ne fait que la revue (ses changes
sont les pull requests, il n'a pas de tickets). Bitbucket Cloud n'a pas de suivi de tickets.

`account` est l'identité non secrète à côté du jeton, vide et omise pour la plupart des
types : l'e-mail du compte Atlassian pour `jira_cloud` et `bitbucket` (un compte Bitbucket
vide signifie un jeton d'accès d'espace de travail ou de dépôt, envoyé comme Bearer), la
clé d'API pour `trello`, le nom d'utilisateur pour `gerrit` (le jeton est son mot de passe HTTP,
envoyé en HTTP basic). Le jeton lui-même reste le seul secret. Pour `azure_devops`,
l'`url` est `https://dev.azure.com/<organization>` ; une URL
`https://<organization>.visualstudio.com` est lue comme la même organisation. Pour
`azure_devops_server`, c'est la racine de la collection, comme
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (le compte connecté) et `ssh` (le choix de clé du profil) sont écrits pour vous.
Le jeton vient de `GITPOULPI_TOKEN_<ID>` (id en majuscules, non-alphanumériques en `_`),
sinon du jeton stocké, sinon de votre assistant d'identifiants pour cet hôte quand un seul
profil l'utilise (profils GitHub et GitLab seulement : les autres types ne lisent jamais
l'assistant d'identifiants). Détails : [Intégrations d'hébergeurs et de suivi de tickets](hosting-integration.md).
L'ancienne table `[[hosting]]` est *non utilisée*.

Pour `local_markdown` (un dossier de notes Markdown comme source de tickets), `url` est le
dossier, relatif à chaque dépôt ou absolu, et il n'y a pas de jeton. Sa table facultative
`[integrations.local]` définit `statuses` (l'ordre des colonnes du tableau, par défaut `todo`,
`doing`, `done`), `done_status` (par défaut `done`), `reference_prefix` (`LOC` affiche `LOC-12`) et
`me` (ce que « assigné à moi » désigne). Voir [Tickets locaux et Obsidian](local-issues.md).

### `git_https` (utiliser ce compte pour git sur HTTPS)

Clé facultative d'un profil d'hébergeur de code, `false` (et absente) par défaut :

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull et push des distants https:// sur gitlab.example.com s'authentifient avec ce jeton
```

Activée, chaque dépôt dont un distant `https://` se trouve sur l'hôte du profil
utilise le jeton du profil pour git, à la place de l'assistant d'identifiants du
système (plus de fenêtre Git Credential Manager). Priorité, de la plus haute à la
plus basse : le réglage HTTPS `repo-auth` propre au dépôt, puis ce réglage par
défaut, puis les assistants du système. `gitpoulpi repo-auth show` nomme la
source effective (`https_source` : `repository`, `integration_default` ou
`system`, et `https_source_text`, par exemple `integration default: gitlab`). Les
mêmes refus qu'avec un `repo-auth set --https integration:<id>` explicite
s'appliquent : le jeton n'est envoyé qu'à l'hôte du profil, uniquement en
`https`, et un profil désactivé, non approuvé ou sans jeton refuse le transfert
au lieu de se rabattre sur les identifiants de la machine. Un dépôt dont les
distants sont en ssh, sur un autre hôte ou en `http` simple n'est pas concerné.
Un seul profil par hôte peut l'avoir activée : l'activer pour un second est
refusé (un fichier modifié à la main qui en compte deux est lu comme le premier
dans l'ordre du fichier, et `repo-auth show` avertit). Réglez-la avec
`gitpoulpi hosting integrations git-https <id> --enabled on|off` ou dans
Paramètres > Intégrations (la case à cocher d'un profil connecté). Un dépôt qui a
aussi des distants sur un autre hôte devrait garder un réglage `repo-auth`
explicite : avec le réglage par défaut, cet autre hôte ne reçoit aucun
identifiant de ce profil et aucune invite.

### `[integrations.radar]` (listes à l'échelle du compte)

Table facultative d'un profil d'hébergeur de code (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit ; pas Bitbucket Cloud). Absente,
toutes les clés sont désactivées. Écrite par `gitpoulpi hosting integrations radar` ; lue par
`gitpoulpi hosting radar` et le Radar, et modifiée dans Paramètres > Intégrations (le bloc Radar d'un profil connecté).

```toml
[integrations.radar]
review_requests = true    # demandes en attente de ma relecture, tous dépôts confondus
open_requests = false     # toutes les demandes ouvertes de mes espaces de noms
include_drafts = false    # garder les demandes en brouillon dans ces listes
assigned_issues = true    # tickets ouverts qui me sont assignés, tous dépôts confondus
namespaces = ["acme", "orbit/products"]  # une entrée par ligne dans Paramètres ; vide = pas de limite
namespaces_regex = false  # true : chaque entrée est une expression régulière sur le chemin complet du dépôt
review_mode = "ask"       # ask | clone | api
```

| Clé | Par défaut | Signification |
|---|---|---|
| `review_requests` | `false` | Demandes ouvertes qui demandent votre relecture, que le dépôt soit cloné ou non |
| `open_requests` | `false` | Toutes les demandes ouvertes de votre espace de noms et de chaque organisation ou groupe dont vous êtes membre (ou de `namespaces`), jamais « tout ce que voit le jeton » |
| `include_drafts` | `false` | Les demandes en brouillon sont omises de ces listes sauf si cette clé est activée |
| `assigned_issues` | `false` | Tickets ouverts qui vous sont assignés, tous dépôts confondus |
| `namespaces` | `[]` | Les dépôts que gardent toutes les listes (demandes de relecture, tickets assignés, demandes ouvertes) ; vide signifie pas de limite, et `open_requests` cherche alors votre espace de noms plus toutes vos appartenances (GitHub : 12 au plus sont interrogés, GitLab : 10 groupes et 10 projets possédés, Gitea, Forgejo et Gerrit : 10). Une entrée correspond au chemin complet d'un dépôt (`groupe/sous/projet`, Azure DevOps `Projet/dépôt`, Bitbucket Data Center `CLÉ/dépôt`) quand elle lui est égale ou en est un préfixe qui s'arrête à un `/` : `orbit` garde `orbit/products/x`, pas `orbitx/y` ; la casse est ignorée. Paramètres affiche une entrée par ligne ; un ancien fichier peut contenir une seule chaîne séparée par des virgules (`"orbit, formation"`), qui se charge encore et est réenregistrée comme liste |
| `namespaces_regex` | `false` | Lit chaque entrée de `namespaces` comme une expression régulière comparée au chemin complet du dépôt, tel que vous l'écrivez (donc `^orbit/(products\|infra)/` s'ancre au début ; sans `^` ni `$` elle correspond n'importe où dans le chemin ; ajoutez `(?i)` pour ignorer la casse). `open_requests` cherche alors vos appartenances et les expressions filtrent les lignes. Une expression invalide s'affiche sous le champ dans Paramètres et n'est pas enregistrée ; dans un fichier modifié à la main, elle laisse les listes vides avec une note |
| `review_mode` | `"ask"` | Ce que fait la relecture d'une demande dont le dépôt n'est pas cloné : `ask` (demander), `clone` (le cloner, puis relire) ou `api` (relire via l'API de l'hébergeur) |

Les réponses sont mises en cache par profil dans `radar-account.json`, à côté de
`config.toml`, pendant cinq minutes ; le fichier est un cache, sans risque à supprimer.

### Le magasin de confiance (pas dans `config.toml`)

Ce à quoi chaque intégration et chaque profil d'IA à clé d'API a été approuvé (son
adresse, l'identifiant du compte, une clé de certificat épinglée, si le http
simple a été autorisé) vit dans `trust.toml`, dans le dossier de données privé
réservé à l'utilisateur (`<data>/private/trust.toml` : `%APPDATA%\GitPoulpi\private\`
sous Windows, `~/.local/share/gitpoulpi/private/` sous Linux). Il ne fait
volontairement pas partie de `config.toml` : qui peut modifier la configuration
ne doit pas pouvoir élargir la confiance en la modifiant. Changez-le avec
`gitpoulpi hosting integrations trust` et `gitpoulpi ai trust` (voir
[le contrôle de sécurité](hosting-integration.md#le-contrôle-de-sécurité)) ; le
fichier est réécrit par GitPoulpi, pas à la main.

## `[mcp]` (ce que les agents IA peuvent faire)

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `mcp.allow_mutations` | `false` | Désactivé : les outils MCP qui changent quoi que ce soit sont refusés ; les lectures, `ui_*` et les propositions continuent de marcher. `true` laisse les agents modifier le dépôt. |
| `mcp.mutation_allowlist` | `[]` | Non vide : seuls ces noms d'outils peuvent changer des choses (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false` : refuse les outils `ui_*` qui déplacent votre fenêtre (pas `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (la fenêtre montre une pastille que vous confirmez), `auto` (appliqué sauf si vous êtes occupé), `off`. `--ui-control` sur la commande du serveur le remplace par agent. S'applique aussi à `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Autoriser `ui_propose_*` / `gitpoulpi ui propose` : des boîtes préremplies que vous confirmez vous-même. |
| `mcp.allow_history_purge` | `false` | Seulement dans `config.toml` (pas de ligne dans les Paramètres). `true` expose aux agents l'outil `rewrite_purge` (qui exige quand même `allow_mutations`). Désactivé, un agent ne voit pas l'outil du tout : une purge supprime définitivement l'ancien historique d'une réécriture d'historique, son annulation et ses reflogs. La CLI et la TUI ne sont pas concernées par ce réglage. |
| `mcp.enabled` | `true` | `false` : `gitpoulpi mcp serve` (et son alias `gitpoulpi-mcp`) refusent de démarrer, avec un message qui nomme cette clé. Paramètres > Agents et MCP > *Serveur MCP*. Lu au démarrage du serveur par un agent. |
| `mcp.bind` | `"127.0.0.1:8808"` | L'adresse sur laquelle `--http` écoute quand vous n'en donnez pas (`--http ADDR` / `--bind` l'emportent). Loopback seulement sauf `--allow-remote`. Vide ou l'ancien `"stdio"` signifient le défaut. Paramètres > Agents et MCP > *Port du serveur MCP* modifie le port et conserve l'hôte. |
| `mcp.http_auth` | `true` | `--http` ne répond qu'à une requête portant `Authorization: Bearer <token>` (le jeton de `gitpoulpi mcp token`). `false` supprime la vérification ; le serveur avertit alors sur stderr, et `--allow-remote` est refusé. Paramètres > Agents et MCP > *Authentification HTTP*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (un certificat généré une fois dans le dossier de données privé, son empreinte SHA-256 affichée au démarrage) ou `files` (`tls_cert` et `tls_key`). Avec TLS, le serveur termine lui-même le TLS et aucun écouteur en clair n'existe. Paramètres > Agents et MCP > *TLS*. |
| `mcp.tls_cert` | `""` | Chaîne de certificats PEM utilisée avec `tls = "files"`. |
| `mcp.tls_key` | `""` | Clé privée PEM utilisée avec `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Vous déclarez qu'un tunnel ou un proxy inverse placé devant le point d'accès assure le chiffrement. Cela ne peut pas être vérifié depuis le serveur : `--allow-remote` sans TLS exige donc cette clé. Le tronçon entre le proxy et le serveur circule en clair sur ce réseau. Paramètres > Agents et MCP > *Derrière un tunnel ou un proxy inverse*. |
| `mcp.allow_sensitive_staging` | `false` | Seulement dans `config.toml`. Désactivé, les outils MCP de stage n'offrent pas `allow_sensitive`, et un stage qui ajouterait un fichier signalé (voir `[privacy]`) est refusé avec un message qui dit à l'agent de vous demander. Activé, un agent peut passer `allow_sensitive`. La CLI et le TUI n'en dépendent pas : ils vous demandent. |

`allow_mutations`, `mutation_allowlist` et `allow_ui` ne contrôlent que le serveur MCP ;
la CLI est votre propre shell et n'est pas contrôlée par eux. Voir
[MCP et agents](mcp-and-agents.md#permissions).

## `[ai]` (IA intégrée, désactivée par défaut)

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `ai.enabled` | `false` | L'interrupteur. Désactivé, rien d'IA ne s'affiche nulle part et rien n'est envoyé. |
| `ai.default_profile` | `"default"` | Identifiant du profil que les actions utilisent quand elles n'en nomment aucun. |
| `ai.global_instructions` | `""` | Texte ajouté au prompt de chaque action. Peut utiliser `${repo}`, `${uilang}`, ... (voir [IA > Variables de prompt](ai.md#variables-de-prompt)) ; idem pour les instructions par action et du dépôt. |
| `ai.actions.<action>.profile` | `""` | Profil pour une action ; vide = le défaut. Actions : `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Un espace de travail (`workspaces.toml`, `[workspace.ai_instructions]` et `[workspace.ai_overrides.<action>]`) et un dépôt peuvent ajouter à ces instructions ou les remplacer : voir [IA](ai.md#instructions). |
| `ai.actions.<action>.instructions` | `""` | Texte ajouté pour cette action seulement. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` ou `no` : si l'agent local d'un brouillon de revue de code travaille dans le dépôt pour cette exécution, en passant outre le `workdir` du profil IA. Un dépôt peut avoir le sien (`gitpoulpi ai review-context --repo`). Voir [IA > Contexte de la revue](ai.md#contexte-de-la-revue). |
| `ai.review.include_claude_md` | `true` | Donne à un brouillon de revue de code le `CLAUDE.md` du dépôt (à la racine, lu sur la branche visée par la demande ; coupé à 200 Ko). |
| `ai.review.include_agents_md` | `true` | Pareil pour `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Un fichier de plus pour un brouillon de revue de code : un chemin relatif à la racine du dépôt, un chemin absolu ou un lien vers un fichier d'un hébergeur (lu via le profil d'intégration correspondant, sinon anonymement). L'ensemble des fichiers est coupé à 200 Ko. |
| `ai.privacy.redact_secrets` | `true` | Remplace tout secret que l'analyseur reconnaît dans une requête (un jeton, un bloc de clé privée, un mot de passe dans une URL, une valeur `password = ...` qui paraît aléatoire) par `[REDACTED:<rule>]` avant son départ. Paramètres > IA affiche un avertissement rouge tant qu'il est désactivé. |
| `ai.privacy.exclude_sensitive_files` | `true` | Exclut de ce qui est envoyé le diff de chaque fichier correspondant à `privacy.sensitive_patterns`. Un agent local qui travaille dans le dossier du dépôt peut quand même lire les fichiers lui-même : voir [IA > Confidentialité](ai.md#confidentialité). |
| `ai.limits.conflict_bytes` | `40000` | Nombre maximal d'octets d'un conflit de merge (ses blocs base, courant et entrant ensemble) quand « Suggérer une résolution » l'envoie. Au-delà, GitPoulpi n'échoue pas : il prévient et propose *Envoyer quand même* (cette requête seulement), *Ouvrir le paramètre* et *Annuler* ; un conflit n'est jamais coupé. La limite est une protection propre à GitPoulpi, pas celle du modèle : augmentez-la quand votre modèle a la place. Bornée entre 1000 et 50000000 ; réglable dans Paramètres > IA > Limites. Les autres plafonds ci-dessous fonctionnent de la même façon et sont tous dans ce groupe. |
| `ai.limits.diff_bytes` | `200000` | Nombre maximal d'octets du diff que peut porter un message de commit, une explication, un nom de stash, une description de pull request, un plan de commits ou une scission de commit, et du diff entier d'une revue de code. Au-delà, rien n'est coupé en silence : dans la TUI, *Limite de l'IA dépassée* propose *Tout envoyer* (cette requête seulement, rien n'est coupé), *Envoyer tronqué* (la fin est écartée, comme avant), *Ouvrir le paramètre* et *Annuler* ; la CLI et MCP tronquent et le signalent dans `truncated` (`--send-all` envoie tout). Borné entre 1000 et 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Nombre maximal d'octets du diff d'un fichier dans une revue de code. Au-delà, la même question et les deux mêmes réponses ; *Envoyer tronqué* raccourcit ce fichier avec une note visible. Même plage. |
| `ai.limits.review_text_bytes` | `200000` | Nombre maximal d'octets de la description de la pull request relue. Au-delà, *Envoyer tronqué* coupe la description avec une note `[text cut]`. Même plage. |
| `ai.limits.review_threads_bytes` | `200000` | Nombre maximal d'octets de la liste des commentaires de revue déjà présents (donnée pour que le modèle ne les répète pas). Au-delà, *Envoyer tronqué* coupe la liste. Même plage. |
| `ai.limits.review_context_file_bytes` | `200000` | Nombre maximal d'octets d'un fichier de contexte du projet (`CLAUDE.md`, `AGENTS.md`, le fichier supplémentaire) donné à une revue de code. Au-delà, *Envoyer tronqué* raccourcit le fichier avec une note. Même plage. |
| `ai.limits.review_context_bytes` | `200000` | Nombre maximal d'octets de tous les fichiers de contexte ensemble. Au-delà, *Envoyer tronqué* raccourcit le fichier qui franchit la limite et écarte ceux qui suivent. Même plage. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Nombre maximal d'octets de tout ce que reçoit un brouillon de réponse (ou de description de ticket) en plus de votre propre texte : l'élément et sa conversation. Au-delà, les commentaires les plus anciens sont écartés d'abord et la coupure est signalée dans `truncated`. Même plage que les autres limites en octets. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Nombre maximal d'octets d'un fichier du dépôt donné à un brouillon de réponse. Utilisé quand l'IA lit le dépôt. Même plage. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Nombre maximal d'octets de la carte du dépôt donnée à un brouillon de réponse. Utilisé quand l'IA lit le dépôt. Même plage. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Nombre maximal de résultats gardés par terme de recherche d'un brouillon de réponse. Utilisé quand l'IA lit le dépôt. Borné entre 1 et 200. |
| `ai.limits.hosting_reply_terms` | `8` | Nombre maximal de termes de recherche qu'un brouillon de réponse consulte. Utilisé quand l'IA lit le dépôt. Borné entre 1 et 50. |
| `ai.limits.<limit>_enabled` | `true` | Si la limite du même nom s'applique, une clé par limite ci-dessus (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`) : la case juste devant son nombre dans Paramètres > IA > Limites. `false` signifie aucune limite pour cette entrée : elle est envoyée en entier, sans question, et rien n'est signalé comme coupé (CLI et MCP compris). Le nombre reste dans le fichier, donc `true` rétablit la même limite. Absente, la clé vaut `true`. |
| `ai.hosting_reply.base_prompt` | `""` | Le prompt de base des deux actions d'écriture (`hosting_reply`, `issue_body`). Vide : celui intégré ; le texte saisi ici le remplace, et les niveaux d'instructions le suivent toujours. Modifié dans Paramètres > IA > Réponses sur un hébergeur. |
| `ai.hosting_reply.read_repository` | `false` | Si « Laisser l'IA lire le dépôt » démarre coché. Désactivé par défaut : le dépôt n'est lu que si vous le cochez pour cet usage. Un agent local ou un profil API le lit alors comme le décrit [le chapitre IA](ai.md#accès-au-dépôt). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Garder la session d'un agent local entre deux réponses quand son harnais le permet. Prend effet dès que l'IA peut lire le dépôt. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Durée de réutilisation d'un contexte de dépôt construit pour une réponse. Borné entre 1 et 1440. Prend effet dès que l'IA peut lire le dépôt. |
| `ai.sent_preview.<action>` | `true` | Une clé par action (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`) : affiche « Ce qui est envoyé » avant le départ de la requête. « Ne plus afficher pour ... » de la boîte écrit `false` ; Paramètres > IA > *Afficher ce qui est envoyé avant...* les réactive. `rewrite_script` et `rewrite_rules` sont acceptées mais sans effet : les boîtes de réécriture d'historique montrent toujours leur propre volet. `worktree_name` est acceptée mais sans effet non plus : elle n'envoie que ce que vous avez tapé dans la boîte Créer un worktree et les noms des branches locales. |

La table `[preferences.ai_review]` propre à un dépôt (dans son `repo-state.toml`, ou l'entrée d'un dépôt non cloné dans
`remote-reviews.toml`) accepte les mêmes clés, toutes facultatives, plus `no_extra_file = true` : aucun fichier
supplémentaire pour ce dépôt, quoi que dise `ai.review.extra_file`. Une clé non définie, un `extra_file` non défini et
un `no_extra_file` absent héritent de la valeur globale ; définir `extra_file` sur un fichier efface l'interrupteur, et inversement.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # empty = the kind's default
base_url = ""           # empty = the kind's default (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # where the API key is stored; never the key
command = ""            # local_agent only: the exact program ("claude", an alias, a wrapper, a path)
harness = ""            # local_agent only: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; empty = inferred from `command`
args = []               # local_agent only, e.g. ["-p", "--model", "haiku"]
run_mode = "headless"   # local_agent only: headless (default) | terminal (the agent's interactive screen in a virtual terminal)
terminal_args = []      # local_agent only: the arguments of the terminal mode (args keeps the headless set)
workdir = "default"     # local_agent only: default | dedicated | repository (default = dedicated folder in terminal mode, GitPoulpi's folder in headless mode)
timeout_secs = 0        # local_agent only: seconds before the agent is stopped; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # local_agent only, optional: variables set for that process only
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = one of GitPoulpi's own variables
```

`harness` choisit les suggestions que propose Paramètres > IA (arguments sans interface,
options, option et liste de modèles, variables d'environnement) indépendamment de
`command` ; les deux clés sont omises du fichier quand elles sont vides. Les valeurs
d'environnement ne sont jamais journalisées et sont masquées dans les Paramètres quand elles
ressemblent à des secrets.

Paramètres > IA propose des préréglages pour `harness`/`command`/`args`/`env` (les CLI
d'agents courantes, avec leurs options sans interface, leur option de modèle et leurs
variables d'environnement utiles) et pour `kind`/`base_url`/`model` (les fournisseurs HTTP
hébergés et locaux) ; voir [IA > Configurer l'IA](ai.md#configurer-lia).

Un profil nommé *Default* est créé quand il n'y en a aucun. Les anciens fichiers
`[[ai.presets]]` / `[ai.defaults]` sont migrés au chargement et conservés dans
`[[ai.legacy_presets]]`. Tout le reste : [Assistance IA](ai.md).

## `[repos]`, `[session]`

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `repos.clone_root` | `""` | Où la boîte Cloner démarre ; vide = `%USERPROFILE%\source\repos` ou `~/src`. |
| `repos.clone_start_source` | `"last"` | La source sur laquelle s'ouvre la boîte Cloner : `last` (par défaut, ou vide) = celle qu'elle affichait à sa dernière fermeture, `url` = toujours Cloner par URL, ou l'identifiant d'un profil d'intégration (`id` dans son entrée `[[integrations]]`). Un profil supprimé, désactivé ou non connecté revient à Cloner par URL. La dernière source elle-même est un état, conservé dans `clone-source.toml` dans le dossier de configuration, pas ici. |
| `repos.browse_root` | `""` | Où Parcourir s'ouvre ; vide = le dernier dossier choisi, puis le dossier personnel. |
| `repos.show_hidden` | `false` | Le sélecteur de dossiers montre les dossiers cachés (`Alt+H` le bascule et l'enregistre). |
| `repos.show_siblings` | `false` | L'arbre de gauche du sélecteur de dossiers liste aussi les autres dossiers de chaque niveau ouvert, comme une vraie hiérarchie (`Alt+S` le bascule et l'enregistre). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Où GitPoulpi garde ce qu'il retient d'un dépôt (filtres de refs, état des plis, la surcharge personnelle du workflow, le cache de l'hébergeur) : `in_git_dir` = `<dossier git>/gitpoulpi` (partagé par tous les worktrees, n'apparaît jamais dans `git status`), `in_worktree` = `<dépôt>/.gitpoulpi` (le seul endroit où une équipe peut commiter `workflow.toml`), `user_data` = `<dossier de données de l'OS>/repos/<nom>-<id>` (`%APPDATA%\GitPoulpi\data` sous Windows, `$XDG_DATA_HOME/gitpoulpi` sous Linux, `~/Library/Application Support/GitPoulpi` sous macOS). L'ancienne valeur `".gitpoulpi"` signifie toujours `in_worktree`. Le changer ne rapatrie rien : les données trouvées dans un ancien `<dépôt>/.gitpoulpi` sont déplacées vers l'endroit choisi la première fois qu'elles servent. |

## `[log]` (le journal de l'application)

Ce qu'affiche l'onglet « Application » du Journal d'activité et ce que cite « Copier le diagnostic ». Détails : [Quand quelque chose échoue](troubleshooting.md#quand-quelque-chose-échoue).

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `log.level` | `"info"` | La ligne la plus bavarde qui est enregistrée : `error`, `warn`, `info`, `debug` ou `trace`. La zone de niveau du Journal d'activité la change (et l'enregistre ici). |
| `log.retention_days` | `7` | Nombre de jours de fichiers journaux conservés, aujourd'hui compris : de 1 à 3650, soit dix ans (une valeur plus grande ou plus petite est ramenée dans cet intervalle). Toujours un nombre de jours, quelle que soit l'unité dans laquelle les Paramètres l'affichent. Les fichiers plus anciens sont supprimés au démarrage de GitPoulpi. Le fichier d'une journée est aussi plafonné par `log.max_file_mb` : le pire cas est donc d'environ `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent `log.retention_days` : `days`, `weeks`, `months`, `years` ou `auto`. Affichage seulement, cela ne change jamais la durée de conservation des fichiers. Une semaine fait 7 jours, un mois 30 jours (pas un mois calendaire : le même nombre de jours quel que soit le moment) et une année 365 jours. `auto`, et une configuration écrite avant l'existence de cette clé, prend la plus grande unité qui divise exactement les jours (14 jours s'affichent « 2 semaines », 45 jours « 45 jours »). Une unité qui ne divise pas les jours (`retention_days = 10` avec `weeks`) est ignorée et les jours sont affichés. Les Paramètres écrivent les deux clés ; un GitPoulpi plus ancien ignore l'unité et lit toujours les jours. |
| `log.max_file_mb` | `5` | Le fichier d'une journée est renouvelé en une seule sauvegarde `.old` à cette taille ; une journée ne prend donc jamais plus du double. |
| `log.max_file_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent la taille : `mib`, `gib` (1024 Mio) ou `auto`. Affichage seulement : la taille est toujours de `max_file_mb` Mio, de 1 à 1024. |
| `log.timings` | `true` | L'onglet Opérations Git du Journal d'activité montre la durée de chaque opération (`Push - 123 ms` : ouverture d'un dépôt, actualisation, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). Les durées sont mesurées par la fenêtre, de la requête à la réponse du démon, et incluent donc l'aller-retour IPC. Désactivé, il masque les durées et les entrées des opérations réussies. Les échecs sont toujours listés. |
| `log.extended` | `false` | « Journalisation étendue » : l'onglet Opérations Git liste aussi les opérations en arrière-plan (l'actualisation périodique qui interroge le statut, l'auto-fetch) avec leur durée. Elles sont toujours écrites dans le journal de l'application au niveau `debug`. |
| `log.git_timings` | `false` | « Afficher les durées git dans le journal d'activité » : chaque appel git de la fenêtre est listé avec le moteur qui l'a exécuté (`git2` : libgit2, avec git système derrière lui pour ce que libgit2 ne fait pas ; `system` : git système ; `wsl` : git dans WSL), chaque processus git avec le git qui l'a exécuté (`system git` ou `wsl`), ses arguments et sa durée, le temps passé dans le processus, l'opération à laquelle il appartient et l'aller-retour. Chaque appel est une ligne du journal de l'application (l'onglet Application du Journal d'activité) ; l'onglet Opérations Git reçoit une entrée par action (ses appels) et une par actualisation après une action (le temps entre la réponse de l'action et le réaffichage, réparti entre l'attente, les lectures et le dessin, puis chaque lecture). La durée d'un processus court jusqu'au début du suivant, elle inclut donc la lecture de sa sortie. S'applique immédiatement. |
| `log.commit_count` | `"system-git"` | Comment le `chargés / total` de la ligne d'état obtient le total. `"system-git"` lance `git rev-list --count` (un processus, le plus rapide sur une machine normale : git lit le fichier commit-graph). `"libgit2"` compte dans le processus avec un revwalk libgit2 et ne lance rien : à choisir là où démarrer un processus est lent ; sur 50 000 commits, cela prend environ 200 ms en arrière-plan au lieu de 12 ms, mais aucun processus n'est lancé. `"off"` ne compte jamais : la ligne d'état n'affiche que les commits chargés. S'applique immédiatement. Un comptage filtré par chemin utilise toujours git système. |
| `log.use_mailmap` | `true` | Affiche chaque auteur sous le nom que le `.mailmap` du dépôt (et `mailmap.file`) lui donne, dans le Log, le blame et l'historique d'un fichier : le daemon demande `%aN`/`%aE` à git (backend système) ou applique lui-même les mêmes fichiers (backend libgit2), si bien que la réponse est identique. Les commits enregistrés ne changent pas et rien n'est réécrit. La recherche par auteur dans le Log porte sur les noms tels qu'affichés. S'applique immédiatement ; le Log relit dans le délai de son sondage de 2 s. |

Les fichiers s'appellent `gitpoulpi-YYYY-MM-DD.log` et se trouvent dans le dossier d'état de l'OS (`~/.local/state/gitpoulpi/logs` sous Linux ; `<cache>\logs` sous Windows et macOS ; `<config>/cache/logs` avec `GITPOULPI_CONFIG_DIR`). Les jetons, mots de passe et en-têtes `Authorization` sont masqués avant toute écriture.

## `[search]` (la recherche dans l'espace de travail)

Ce que parcourt `gitpoulpi search` (et son outil MCP). Détails : [Espaces de travail et recherche en CLI](cli-reference.md#espaces-de-travail-et-recherche).

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `search.commit_limit` | `200000` | Commits (du plus récent au plus ancien, sur toutes les branches, branches distantes et tags) dont l'index de recherche garde les messages en mémoire par dépôt, environ 100 octets plus le message chacun. Un historique plus long est coupé là et la réponse indique qu'elle est `partial`. `0` désactive la recherche de commits (les branches, tags, stashes et worktrees restent cherchés). Lu en direct : la recherche suivante tient compte d'un changement. |

## `[rewrite]` (réécriture d'historique)

Ce que `gitpoulpi rewrite` et l'atelier de réécriture d'historique protègent. Détails : [Réécriture d'historique](history-rewrite.md).

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Branches (noms, ou motifs où `*` remplace n'importe quel texte) qu'une réécriture laisse de côté quand elles sont déjà poussées, sauf si l'exécution les liste (`--include-protected BRANCHE` ; `--include-all-protected` pour le push ; la case à cocher de chaque branche dans l'atelier). S'ajoutent aux bases que le `workflow.toml` d'un dépôt marque comme `protected`. Le push d'une réécriture les ignore de la même façon. C'est la protection propre à GitPoulpi : c'est toujours la protection de branche de l'hébergeur qui décide si le push forcé est accepté. Lu en direct : le prochain aperçu tient compte d'un changement. |
| `rewrite.external_scripts` | `["shell"]` | Les langages de script externe que la règle Script peut utiliser : `"shell"` (bash ou sh ; pwsh ou powershell pour les scripts PowerShell), `"python"`, `"lua"` (un Lua installé ; le Lua intégré est toujours actif et n'a pas besoin d'entrée), en toute combinaison. **Un script externe n'est pas isolé : il s'exécute avec vos droits.** Un langage absent de la liste est grisé dans l'atelier et refusé (`scripts_disabled`) par la CLI, MCP et le daemon. Même listé, un script externe qui vient du dépôt ou d'une recette partagée ne s'exécute qu'après votre approbation (`gitpoulpi rewrite script trust FICHIER`, ou la question posée dans l'atelier) ; l'approbation est liée au hachage du contenu du script, donc un script modifié redemande. Pour activer Python, modifiez `config.toml` (une liste ne se règle pas avec `config set`) : `[rewrite]` puis `external_scripts = ["shell", "python"]`. Lu en direct. |
| `rewrite.script_timeout_ms` | `5000` | Le temps dont dispose un script externe pour répondre pour un commit. En cas de dépassement, tout l'arbre de processus est tué et la réécriture échoue (`script_failed`, avec le commit concerné) ; rien n'a bougé. `0` vaut le défaut. Lu en direct. |
| `rewrite.script_timeout_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent la limite de temps : `milliseconds`, `seconds` ou `auto`. Affichage seulement : la limite est toujours de `script_timeout_ms` millisecondes. Les Paramètres acceptent de 1 à 600000 (dix minutes) ; `0` vaut toujours le défaut. Lu en direct. |
| `rewrite.script_total_timeout_s` | `3600` | Le temps total que peut prendre une passe d'un script externe. `0` vaut le défaut. Lu en direct. |
| `rewrite.script_total_timeout_unit` | `"auto"` | L'unité dans laquelle les Paramètres affichent la limite de temps : `seconds`, `minutes`, `hours` ou `auto`. Affichage seulement : la limite est toujours de `script_total_timeout_s` secondes. Les Paramètres acceptent de 1 à 86400 (un jour) ; `0` vaut toujours le défaut. Lu en direct. |

## `[updates]` (la recherche d'une version plus récente)

Ce que fait la pastille de version de la barre de titre au sujet des nouvelles versions. Détails : [Mises à jour](updates.md).

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` demande à GitHub une fois par jour, en arrière-plan, s'il existe une version plus récente, et transforme la pastille de version en `vX.Y.Z disponible`. `"auto"` télécharge et prépare aussi la mise à jour tout seul quand ce build vient d'une archive de version (il demande quand même avant de redémarrer) ; pour tout autre build, il se comporte comme `"notify"`. `"off"` ne fait jamais de requête. S'applique immédiatement. |
| `updates.channel` | `"stable"` | `"stable"` ne considère que les versions complètes ; `"prerelease"` propose aussi les versions candidates (`-rc.1`). S'applique immédiatement. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | Le `propriétaire/nom` sur github.com dont les versions sont vérifiées. Tant que ce dépôt est privé, GitHub répond 404 sauf si un jeton est enregistré pour github.com (Paramètres > Intégrations) ; sans jeton, la vérification échoue discrètement et écrit une ligne dans le journal de l'application. |

Un administrateur peut définir `mode`, `channel` (sous le nom `release_channel`) et `repo`, plus quelques autres options de mise à jour, dans un fichier de politique valable pour toute la machine ou dans le registre Windows. Une clé définie par la politique l'emporte sur `config.toml` et s'affiche dans les Paramètres comme **Défini par votre administrateur**. `mode` dans la politique est un plafond : vous pouvez choisir une valeur plus basse, jamais plus haute. Voir [Distribution en entreprise](enterprise-distribution.md#le-fichier-de-politique-et-le-registre).

## `[privacy]` (fichiers sensibles)

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Motifs de chemin au style gitignore. Un motif sans `/` correspond au nom de fichier à toute profondeur, un motif avec `/` au chemin entier (un `/` initial l'ancre à la racine) ; `*` et `?` restent dans un seul dossier, `**` traverse les dossiers ; un `!` autorise de nouveau ce qu'un motif précédent avait retenu et la dernière correspondance l'emporte ; la casse est ignorée. Utilisé par la garde de stage et par `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Stager un fichier qui correspond à un motif, ou dont le contenu renferme un secret reconnu, demande d'abord confirmation (TUI), est refusé sauf avec `--allow-sensitive` (CLI) ou sauf si `mcp.allow_sensitive_staging` laisse l'agent passer `allow_sensitive` (MCP). Les fichiers texte jusqu'à 1 Mio chacun et 32 Mio au total sont lus ; les fichiers binaires ne sont repérés que par leur nom. Voir [Stage et commit](staging-and-committing.md#fichiers-sensibles). |

## `[conflict_prevention]` (listes de branches de base)

Les branches que la détection proactive des conflits peut prendre pour base de la branche courante forment une liste de motifs (voir [Résoudre les conflits de merge](merge-conflicts.md#prévention-des-conflits)). Les listes peuvent être nommées et partagées ; Paramètres > Prévention des conflits les modifie.

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `conflict_prevention.default_list` | `""` | Le nom de la liste qu'utilise un dépôt qui n'a pas la sienne. Vide, ou un nom qu'aucune liste ne porte, signifie `**` intégré (toutes les branches). Relue à chaque vérification : un changement s'applique aux dépôts ouverts sans redémarrage. |
| `conflict_prevention.lists` | aucune | Les listes nommées, une table chacune : `[conflict_prevention.lists.release]` avec `patterns = ["origin/release/**", "!origin/release/old"]`. Un `patterns` vide autorise toutes les branches. Modifier une liste s'applique à chaque dépôt qui la suit. |

La liste qu'un dépôt suit se trouve dans son `repo-state.toml` (ci-dessous). Priorité : les motifs propres au dépôt, puis la liste nommée qu'il suit, puis `default_list`, puis `**`.

## `[installation]` (une entrée par GitPoulpi sur cette machine)

Plusieurs installations peuvent partager un même `config.toml` (un paquet, un dépôt de développement, un build cargo, une archive décompressée). Chacune est identifiée par son dossier (un identifiant hexadécimal de 16 chiffres) et garde son apparence et ses noms dans `[installation.settings.<id>]`, si bien que la couleur ou les alias d'une installation ne changent jamais ceux d'une autre. Personne n'est l'installation principale tant que vous n'en avez pas choisi une ; l'installation principale possède les noms de lanceur simples `GitPoulpi` et les clés partagées `ui.logo_color`, `ui.command_alias` et `ui.command_alias_add`, que lisent les builds plus anciens. Écrit par GitPoulpi lui-même (et `set_installation_in_file`), pas par `config set`.

| Clé | Défaut | Valeurs et effet |
|---|---|---|
| `installation.primary` | absente | L'identifiant de l'installation principale. Absente : aucune. |
| `installation.settings.<id>` | aucune | Une table par installation : `path` (son dossier, rafraîchi quand il est déplacé), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informatif), `name` (le nom du lanceur, `GitPoulpi (<label>)`, figé au premier lancement), `desktop_name` (le nom du lanceur du programme de bureau ; vide : `GitPoulpi Desktop`, numéroté `GitPoulpi Desktop 2` quand une autre installation l'a déjà, calculé et jamais enregistré), `name_with_version` (désactivé par défaut ; activé, ajoute `<major>.<minor>` au nom, `GitPoulpi Desktop 1.5` pour le programme de bureau), `logo_color` (la couleur de la pieuvre de l'interface en terminal), `desktop_logo_color` (celle du programme de bureau, choisie dans son À propos ou ses Paramètres ; vide : elle porte `logo_color` jusqu'au premier changement de la couleur du terminal, puis garde la sienne : le choix d'un programme ne repeint jamais l'autre), `command_alias`, `command_alias_add`, `folder_menu_submenu` (vide : l'entrée du menu de dossier est à la racine), `env` (vide : son propre identifiant ; les installations qui partagent un nom partagent démons, sessions et historique d'annulation), `mcp_bind` (vide : `mcp.bind`). Une valeur vide se replie sur `ui.*` pour l'installation principale, sinon sur le défaut de son type (un dépôt de développement porte `sun`). |

## `[[sequences]]`

Séquences d'actions nommées : une liste de commandes de la palette exécutées l'une après l'autre
(par exemple Backup : stage de tout, message écrit par l'IA, commit,
push). Une table par séquence, ses étapes sous forme de `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # le slug : sa clé dans [keybindings.sequence] et son nom en ligne de commande
name = "Backup"                  # votre texte, jamais traduit
description = "Stage, commit with an AI message, push"   # facultatif
scope = "installation"           # installation (défaut) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # l'id de l'installation ; défini avec scope = "installation"

[[sequences.steps]]
run = "stage_all"                # un id de commande de la palette

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # un modèle : ${branch} ${date} (aaaa-mm-jj) ${time} (hh-mm) ${n} (premier numéro libre)
open_tab = true
```

| Clé | Signification |
|---|---|
| `scope` | `installation` : seule l'installation dont l'id est `owner` la voit. `machine` : toutes les installations qui partagent ce `config.toml`. `repo` : stockée dans le dépôt, dans `.gitpoulpi/sequences.toml` (même forme `[[sequences]]`), visible là seulement, et seulement après que vous avez approuvé ce fichier, car un fichier versionné contient les commandes de quelqu'un d'autre. |
| `steps[].run` | Un id de commande de la palette, le nom en snake_case affiché dans `[keybindings.palette]`. Seule une liste autorisée fixe est acceptée : stage, commit, stash push, nouvelle branche / nouveau tag, fetch, pull, push (et les variantes push vers toutes les cibles, pull de tout, push des tags), les commandes de message IA et de compositeur de commits, la création de worktree, l'ouverture d'un onglet ou d'un terminal, et le force push avec bail. Les commandes destructrices (abandon, reset, suppressions, retrait de worktree, stash drop, réécriture d'historique, quitter, Paramètres) et les autres séquences ne peuvent pas être des étapes. Une étape que cette version ne connaît pas est conservée dans le fichier et signalée. |
| `steps[].pause` | `default` : l'étape s'arrête sur sa boîte de dialogue habituelle quand elle a besoin d'une réponse. `always` : s'arrêter avant elle et demander de continuer. `never` : ne jamais s'arrêter ; l'étape a alors besoin des options que sa boîte de dialogue aurait demandées (un `name` pour une nouvelle branche ou un nouveau worktree). Le force push avec bail ne peut pas être `never`. |
| `steps[].options` | Réponses par étape : `name` (nouvelle branche, nouveau tag, nouveau worktree), `branch` (worktree depuis une branche choisie), `open_tab` (ouvrir le nouveau worktree dans un onglet), `message` (commit), `label` (entrée Ouvrir dans), `profile` (profil d'agent). |
| au plus 32 étapes | Une séquence a entre 1 et 32 étapes. |

Les clés inconnues d'une séquence ou d'une étape sont conservées quand GitPoulpi réécrit le
fichier. Les ids en double parmi les séquences que vous voyez sont signalés. Liez-en une avec
`[keybindings.sequence] <id> = "<enchaînement>"`, par exemple
`backup = "Ctrl+G b"`.
