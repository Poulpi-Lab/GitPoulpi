[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · **Français** · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Référence de configuration

Quel fichier de configuration contient quoi, où se trouvent les fichiers et comment une valeur est choisie. Chaque clé, sa valeur par défaut et ce qu'elle fait se trouvent sur la page de son fichier : [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) et [`desktop.toml`](desktop-toml.md). Vous avez
rarement besoin de modifier un fichier à la main : l'[écran des Paramètres](settings.md)
(`Ctrl+,`) les écrit au fur et à mesure de vos changements, et `gitpoulpi config set` aussi.

## Deux fichiers : `config.toml` et `tui.toml`

Les paramètres vivent dans deux fichiers du même dossier.

| Fichier | Contenu |
|---|---|
| `config.toml` | Tout ce qui est commun à toutes les façons d'utiliser GitPoulpi : dépôts, comptes et intégrations, comportement de git, IA, MCP, mises à jour, installations, outils externes, et les quelques clés `[ui]` listées sous [`[ui]` dans `config.toml`](config-toml.md#ui-dans-configtoml). |
| `tui.toml` | Les paramètres d'interface de l'interface terminal : la plus grande partie de `[ui]` (thème, disposition, colonnes, affichage des diffs et des images, langue, options de souris et de terminal, ...), toute la table `[keybindings]` et `merge.side_by_side_min_width`. Ils sont listés sous [`[ui]` dans `tui.toml`](tui-toml.md#ui-dans-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) et [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) a un troisième fichier, [`desktop.toml`](desktop-toml.md), dans le même dossier :
sa propre copie des clés `[ui]` propres à chaque interface et de `[keybindings]`, plus quelques clés
à lui (taille de la fenêtre, zoom, barre de menus). Il ne lit ni n'écrit jamais `tui.toml`. Voir
[Paramètres : un fichier partagé, un fichier par interface](desktop.md#paramètres--un-fichier-partagé-un-fichier-par-interface).

- **Comment `tui.toml` apparaît.** GitPoulpi le crée lui-même, comme une copie des
  paramètres d'interface trouvés dans `config.toml` : au démarrage de l'interface
  terminal quand `config.toml` existe, ou au premier changement d'un paramètre
  d'interface. `config.toml` n'est jamais modifié par cela.
- **Une fois qu'il existe, il est la seule source** des clés qu'il possède. Une clé
  qu'il ne mentionne pas prend sa valeur par défaut, pas la valeur qu'un ancien
  `config.toml` peut encore contenir pour elle. Pour réinitialiser une telle clé,
  retirez-la de `tui.toml`.
- **Un GitPoulpi plus ancien** installé à côté de celui-ci continue de lire son propre
  `config.toml` complet. Un paramètre modifié ensuite dans l'ancienne version n'est
  pas repris par la plus récente, et inversement.
- **Dans quel fichier est une clé.** `gitpoulpi config get <clé>` affiche le fichier
  dans le champ JSON `file` (avec `--json`), `gitpoulpi config set <clé> <valeur>`
  écrit dedans, et `gitpoulpi config path` affiche `path` (`config.toml`) et
  `tui_file` (`tui.toml`). `gitpoulpi config get`, `set` et les variables
  `GITPOULPI_UI_*` gardent les mêmes noms de clés (`ui.theme`) quel que soit le
  fichier qui contient la clé ; une variable l'emporte toujours sur les deux fichiers.
- **Installations.** L'apparence d'une installation autre que l'installation
  principale reste dans son entrée `[installation.settings.<id>]` de `config.toml`
  (voir [`[installation]`](config-toml.md#installation-une-entrée-par-gitpoulpi-sur-cette-machine)).

## Où il se trouve, et comment une valeur est choisie

| | |
|---|---|
| Fichier | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), et `tui.toml` et `desktop.toml` à côté. `gitpoulpi config path` les affiche. |
| Un autre dossier | `GITPOULPI_CONFIG_DIR=<dir>` déplace tout le dossier de configuration (les fichiers, `sessions/`, les fichiers de port du démon) : une installation portable, un test, ou un agent tenu à l'écart de vos propres paramètres. |
| Priorité | valeur par défaut intégrée, puis `config.toml` (`tui.toml` pour les clés qu'il possède), puis la variable `GITPOULPI_*`, puis une option de ligne de commande. La plus haute l'emporte. Une valeur erronée (un choix mal orthographié dans le fichier, une variable incorrecte) est une erreur, jamais ignorée en silence. |
| Variables | Mettez la clé en majuscules et remplacez les points par des tirets bas : `general.auto_prune` devient `GITPOULPI_GENERAL_AUTO_PRUNE`. Seulement pour les clés que GitPoulpi lit réellement (pas celles marquées *non utilisées* sur les pages [`config.toml`](config-toml.md) et [`tui.toml`](tui-toml.md), ni les listes comme `ui.log_columns_hidden`). |
| Options | `--backend git2\|system` fixe le moteur Git principal (`git_backend.main`) d'un démon que cette commande démarre, quoi que disent les fichiers. |
| Jetons et clés | Jamais dans ce fichier. Les jetons d'hébergeurs et les clés d'API de l'IA vont dans l'assistant d'identifiants de votre système (Git Credential Manager, libsecret / `pass`, Keychain) ; le fichier ne contient qu'une référence (`token_ref`). Sans assistant, l'enregistrement d'un jeton échoue avec un message et le jeton ne dure que pour la session. |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` garde le fichier clairsemé (seulement les clés que quelqu'un a réglées) et
conserve les clés dont il n'a pas été question, mais supprime les commentaires. Il refuse
les listes et les tables entières, sauf `keybindings.*` (plusieurs enchaînements séparés
par des espaces ; vide dissocie). Modifiez `[[profiles]]`, `[[integrations]]` et
`[[ai.profiles]]` dans les Paramètres ou à la main.

## Paramètres par dépôt : `.gitpoulpi/repo-state.toml`

Conservé à l'intérieur du dépôt ; le dossier s'ignore lui-même (un `.gitignore` de `*`),
si bien qu'il n'apparaît jamais comme une modification. Écrit par la TUI et la CLI ; vous le
modifiez rarement.

| Clé | Ce que c'est | Se règle avec |
|---|---|---|
| `[preferences] encoding` | Remplace `git.default_encoding` ici | Paramètres > Git et encodage |
| `[preferences] lfs_enabled` | Remplace `git.lfs_enabled` ici | Paramètres > Git et encodage |
| `[preferences.git_backend]` | `main` et `[preferences.git_backend.operations]` : les choix de moteur Git propres à ce dépôt, de la forme de [`[git_backend]`](config-toml.md#git_backend-quelle-implémentation-fait-le-travail-de-git) ; ils l'emportent sur les choix globaux | Paramètres > Git et encodage (**Moteur Git**, le principal) |
| `[preferences] profile` | L'identifiant `[[profiles]]` qui signe les commits ici ; absent signifie `general.active_profile` | la liste déroulante de profils de la barre d'outils, **Dépôt : changer de profil...** |
| `[preferences] autocrlf`, `eol` | *Pas encore utilisés* | Paramètres > Git et encodage |
| `[preferences] push_after_commit` | Pousser la branche vers son amont après chaque commit (désactivé si absent) | Paramètres > Paramètres du dépôt > Commit |
| `[preferences] skip_hooks_by_default` | La case Ignorer les hooks du formulaire de commit est cochée au départ (désactivé si absent) | Paramètres > Paramètres du dépôt > Commit |
| `[preferences] squash_merge` | Le merge d'une branche locale se fait en squash : indexe, sans commit de merge (désactivé si absent) | Paramètres > Paramètres du dépôt > Options de merge |
| `[preferences] template_apply`, `template_strip_comments` | Préremplir un formulaire de commit vide avec le modèle ; retirer les lignes de commentaire `#` au moment du commit (tous deux désactivés si absents) | Paramètres > Paramètres du dépôt > Modèle de message |
| `[preferences] conflict_detection` | Détection proactive des conflits pour ce dépôt ; absent, suit `general.conflict_detection` | Paramètres > Paramètres du dépôt > Prévention des conflits |
| `[preferences] conflict_base_branches` | Les motifs propres au dépôt pour les branches de base, un par ligne (toujours utilisés comme **Liste propre**) | Paramètres > Paramètres du dépôt > Prévention des conflits |
| `[preferences] conflict_base_source` | D'où viennent les branches de base : `default` (la liste globale par défaut), `list` (`conflict_base_list`) ou `own` (`conflict_base_branches`). Absent : les motifs propres s'il y en a, sinon le défaut | Paramètres > Paramètres du dépôt > Prévention des conflits |
| `[preferences] conflict_base_list` | La `[conflict_prevention.lists.<nom>]` que ce dépôt suit quand la source est `list` ; une liste supprimée revient au défaut | Paramètres > Paramètres du dépôt > Prévention des conflits |
| `commit-template.txt` (un fichier à côté de `repo-state.toml`) | Le modèle de commit ; le `commit.template` de git y pointe | Paramètres > Paramètres du dépôt > Modèle de message |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"` : les instructions IA de ce dépôt | Paramètres > Paramètres du dépôt > IA |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` pour une action ici | Paramètres > Paramètres du dépôt > IA |
| `default_remote` | Le distant que Push/Pull/Fetch en un clic utilisent | menu des distants, `gitpoulpi remote default <name>` |
| `hosting_integration` | Le profil `[[integrations]]` épinglé ici | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Le projet du fournisseur que lisent les listes de PR / tickets, sous la forme `{ integration, project, filter }`. `filter` est facultatif : une clause supplémentaire native du fournisseur (un fragment JQL Jira, une condition WIQL Azure, des noms de listes Trello) combinée en ET à la requête de la liste ; GitHub et GitLab l'ignorent. | sections du panneau latéral, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Remplace ici `git.merge_fast_forward` : `never`, `allowed` ou `only` | Paramètres > Propre au dépôt : Options de merge |
| `[preferences] default_push_targets` | Les distants vers lesquels une nouvelle branche pousse aussi, copiés dans la branche quand elle reçoit sa première branche amont | Paramètres > Propre au dépôt : Git et encodage ; voir [Plusieurs distants](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Les valeurs propres à ce dépôt pour les clés de `[ai.review]` et `[ai.hosting_reply]` ; une clé absente hérite de la valeur globale | Paramètres > Propre au dépôt : IA |
| `hosting_post_as`, `hosting_identity` | Le nom sous lequel les messages vers l'hébergeur sont publiés ici (remplace `general.hosting_post_as`), et le login appris au premier message publié avec un jeton de bot quand aucun n'est réglé | Paramètres > Propre au dépôt : SSH et identifiants ; voir [Conversations](conversations.md#publier-en-tant-que) |
| `assignment_blocked` | Rien ne peut être assigné depuis GitPoulpi dans les tickets et les pull requests de ce dépôt | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Les étiquettes qui forment les colonnes du tableau de tickets chez un hébergeur sans workflow, dans l'ordre du tableau | le bouton **Colonnes** du tableau |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Ce que vous avez lu en dernier de chaque conversation (le reste est non lu), l'affichage ou non des événements système, et les commentaires publiés par cette installation (ceux qu'un bot peut modifier ou supprimer) | écrit par la vue de conversation |
| `reviews` | L'état local de la revue intégrée par demande : commentaires en attente, fichiers vus | écrit par la vue de revue |
| `ref_visibility` | Refs masquées / en solo | panneau Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Distants masqués du graphe en entier (toutes les branches, y compris celles récupérées plus tard) | le ⊙ et le menu du distant, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Sections du panneau latéral et dossiers de branches et de tags repliés. `[folds]` contient aussi `status_folders` (dossiers repliés des arbres de fichiers Unstaged / Staged) et `commit_folders` (dossiers repliés de l'arbre des fichiers modifiés d'un commit, le même pour chaque commit), chacun plafonné à 500 chemins, les plus anciens supprimés d'abord | le panneau latéral, les arbres de fichiers |
| `pending_auto_stash` | Un stash que GitPoulpi a fait et n'a pas remis | écrit par le démon ; voir [Auto-stash](log-and-history.md#auto-stash) |

## Autres variables d'environnement

| Variable | Effet |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Le dossier de configuration (voir plus haut). |
| `GITPOULPI_TOKEN_<ID>` | Un jeton d'hébergeur pour le profil `<ID>`, prioritaire sur celui qui est stocké (CI, usage ponctuel). |
| `GITPOULPI_GIT` | L'exécutable `git` à lancer (défaut : `git` dans le `PATH` ; sous Windows le vrai `mingw64\bin\git.exe` derrière le shim `cmd\git.exe` de Git for Windows, ce qui économise un processus par appel). |
| `GITPOULPI_LANG=fr` | La langue de l'interface, prioritaire sur `ui.language` (n'importe quelle valeur de `ui.language` ; `qps` est une pseudo-locale pour les traducteurs). Une valeur inconnue ou vide est ignorée. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Aucune image du tout, quoi que dise la configuration. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Indications de résolution des images (taille de cellule en pixels ; suréchantillonnage, 2 par défaut, `1` économise du CPU). |
| `GITPOULPI_NO_BROWSER=1` | Ne jamais lancer de navigateur web (l'URL est quand même affichée). |
| `GITPOULPI_TIMING=1` | Écrit les durées des requêtes dans `gitpoulpi-timing.log` dans le dossier temporaire (rapports de performance). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | N'attend pas Enter après la sortie de la TUI sur une erreur. |
