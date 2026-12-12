[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · **Nederlands** · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Configuratienaslag

Welk configuratiebestand wat bevat, waar de bestanden staan en hoe een waarde wordt gekozen. Elke sleutel, zijn standaardwaarde en wat hij doet staan op de pagina van zijn bestand: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) en [`desktop.toml`](desktop-toml.md). Je hoeft
een bestand zelden met de hand te bewerken: het scherm [Instellingen](settings.md) (`Ctrl+,`)
schrijft ze terwijl je dingen wijzigt, en `gitpoulpi config set` doet dat ook.

## Twee bestanden: `config.toml` en `tui.toml`

De instellingen staan in twee bestanden van dezelfde map.

| Bestand | Bevat |
|---|---|
| `config.toml` | Alles wat voor elke manier van GitPoulpi gebruiken gelijk is: repositories, accounts en integraties, git-gedrag, AI, MCP, updates, installaties, externe hulpmiddelen en de paar `[ui]`-sleutels die staan onder [`[ui]` in `config.toml`](config-toml.md#ui-in-configtoml). |
| `tui.toml` | De interface-instellingen van de terminal-UI: het grootste deel van `[ui]` (thema, indeling, kolommen, weergave van diffs en afbeeldingen, taal, muis- en terminalopties, ...), de hele tabel `[keybindings]` en `merge.side_by_side_min_width`. Ze staan onder [`[ui]` in `tui.toml`](tui-toml.md#ui-in-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) en [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) heeft een derde bestand, [`desktop.toml`](desktop-toml.md), in dezelfde map:
een eigen kopie van de `[ui]`-sleutels die per interface zijn en van `[keybindings]`, plus een paar
eigen sleutels (venstergrootte, zoom, menubalk). Het leest en schrijft `tui.toml` nooit. Zie
[Instellingen: één gedeeld bestand, één bestand per interface](desktop.md#instellingen-één-gedeeld-bestand-één-bestand-per-interface).

- **Hoe `tui.toml` ontstaat.** GitPoulpi maakt het zelf aan, als kopie van de
  interface-instellingen in `config.toml`: wanneer de terminal-UI start en
  `config.toml` bestaat, of bij de eerste wijziging van een interface-instelling.
  `config.toml` wordt daardoor nooit gewijzigd.
- **Zodra het bestaat, is het de enige bron** voor de sleutels die het bezit. Een
  sleutel die het niet noemt, krijgt zijn standaardwaarde, niet de waarde die een oud
  `config.toml` er nog voor kan bevatten. Om zo'n sleutel te herstellen, verwijder je
  hem uit `tui.toml`.
- **Een oudere GitPoulpi** die naast deze is geïnstalleerd, blijft zijn eigen volledige
  `config.toml` lezen. Een instelling die daarna in de oudere versie wordt gewijzigd,
  wordt niet door de nieuwere overgenomen, en omgekeerd.
- **In welk bestand een sleutel staat.** `gitpoulpi config get <key>` toont het bestand
  in het JSON-veld `file` (met `--json`), `gitpoulpi config set <key> <value>` schrijft
  ernaar, en `gitpoulpi config path` toont `path` (`config.toml`) en `tui_file`
  (`tui.toml`). `gitpoulpi config get`, `set` en de `GITPOULPI_UI_*`-variabelen
  behouden dezelfde sleutelnamen (`ui.theme`), welk bestand de sleutel ook bevat; een
  variabele wint nog steeds van beide bestanden.
- **Installaties.** Het uiterlijk van een andere installatie dan de primaire blijft in
  zijn item `[installation.settings.<id>]` van `config.toml` (zie
  [`[installation]`](config-toml.md#installation-één-item-per-gitpoulpi-op-deze-machine)).

## Waar het staat en hoe een waarde wordt gekozen

| | |
|---|---|
| Bestand | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), en `tui.toml` en `desktop.toml` ernaast. `gitpoulpi config path` toont ze. |
| Andere map | `GITPOULPI_CONFIG_DIR=<dir>` verplaatst de hele configuratiemap (de bestanden, `sessions/`, de poortbestanden van de daemon): een draagbare installatie, een test, of een agent die van je eigen instellingen wordt gescheiden. |
| Voorrang | ingebouwde standaard, dan `config.toml` (`tui.toml` voor de sleutels die het bezit), dan de `GITPOULPI_*`-variabele, dan een opdrachtregelvlag. De hoogste wint. Een verkeerde waarde (een verkeerd gespelde keuze in het bestand, een ongeldige variabele) is een fout en wordt nooit stilzwijgend genegeerd. |
| Variabelen | Zet de sleutel in hoofdletters en maak van de punten underscores: `general.auto_prune` is `GITPOULPI_GENERAL_AUTO_PRUNE`. Alleen voor sleutels die GitPoulpi echt leest (niet die op de pagina's van [`config.toml`](config-toml.md) en [`tui.toml`](tui-toml.md) als *niet gebruikt* zijn gemarkeerd, en ook geen lijsten zoals `ui.log_columns_hidden`). |
| Vlaggen | `--backend git2\|system` stelt de hoofd-git-backend (`git_backend.main`) in van een daemon die die opdracht start, wat er ook in de bestanden staat. |
| Tokens en sleutels | Nooit in dit bestand. Hosting-tokens en AI-API-sleutels gaan naar de credential helper van je systeem (Git Credential Manager, libsecret / `pass`, Keychain); het bestand bevat alleen een verwijzing (`token_ref`). Zonder helper mislukt het opslaan van een token met een melding en geldt het token alleen voor de sessie. |

```
gitpoulpi config path                          # het bestand, en of het al bestaat
gitpoulpi config get general.auto_stash        # de waarde, de laag waaruit ze komt (default/file/env/flag) en of iets haar leest
gitpoulpi --json config get ui                 # een hele sectie
gitpoulpi config set general.auto_stash always # gecontroleerd tegen het schema, dan geschreven
```

`config set` houdt het bestand schaars (alleen sleutels die iemand heeft ingesteld) en
behoudt sleutels waar niet naar gevraagd is, maar laat opmerkingen vallen. Het weigert
lijsten en hele tabellen, behalve `keybindings.*` (meerdere toetscombinaties gescheiden
door spaties; leeg maakt de binding los). Bewerk `[[profiles]]`, `[[integrations]]` en
`[[ai.profiles]]` in Instellingen of met de hand.

## Instellingen per repository: `.gitpoulpi/repo-state.toml`

Bewaard in de repository; de map negeert zichzelf (een `.gitignore` met `*`), dus hij
verschijnt nooit als wijziging. Geschreven door de TUI en de CLI; je bewerkt hem zelden.

| Sleutel | Wat het is | Instellen met |
|---|---|---|
| `[preferences] encoding` | Overschrijft hier `git.default_encoding` | Instellingen > Git & codering |
| `[preferences] lfs_enabled` | Overschrijft hier `git.lfs_enabled` | Instellingen > Git & codering |
| `[preferences.git_backend]` | `main` en `[preferences.git_backend.operations]`: de eigen git-backendkeuzes van deze repository, in de vorm van [`[git_backend]`](config-toml.md#git_backend-welke-implementatie-het-git-werk-doet); ze gaan voor de globale | Instellingen > Git & codering (**Git-backend**, de hoofdbackend) |
| `[preferences] profile` | De `[[profiles]]`-id die hier commits ondertekent; afwezig betekent `general.active_profile` | de profielkeuzelijst in de werkbalk, **Repository: Profiel wijzigen...** |
| `[preferences] autocrlf`, `eol` | *Nog niet gebruikt* | Instellingen > Git & codering |
| `[preferences] push_after_commit` | De branch na elke commit naar zijn upstream pushen (uit als afwezig) | Instellingen > Repositoryspecifieke instellingen > Commit |
| `[preferences] skip_hooks_by_default` | Hooks overslaan staat in het commitformulier standaard aangevinkt (uit als afwezig) | Instellingen > Repositoryspecifieke instellingen > Commit |
| `[preferences] squash_merge` | Een merge van een lokale branch squasht: stagen, geen merge-commit (uit als afwezig) | Instellingen > Repositoryspecifieke instellingen > Merge-opties |
| `[preferences] template_apply`, `template_strip_comments` | Een leeg commitformulier vooraf invullen met het sjabloon; `#`-commentaarregels verwijderen bij het committen (beide uit als afwezig) | Instellingen > Repositoryspecifieke instellingen > Berichtsjabloon |
| `[preferences] conflict_detection` | Proactieve conflictdetectie voor deze repository; afwezig volgt `general.conflict_detection` | Instellingen > Repositoryspecifieke instellingen > Conflictpreventie |
| `[preferences] conflict_base_branches` | De eigen patronen van de basisbranches van de repository, één per regel (nog gebruikt als **Eigen lijst**) | Instellingen > Repositoryspecifieke instellingen > Conflictpreventie |
| `[preferences] conflict_base_source` | Waar de basisbranches vandaan komen: `default` (de globale standaardlijst), `list` (`conflict_base_list`) of `own` (`conflict_base_branches`). Afwezig: de eigen patronen als die er zijn, anders de standaard | Instellingen > Repositoryspecifieke instellingen > Conflictpreventie |
| `[preferences] conflict_base_list` | De `[conflict_prevention.lists.<naam>]` die deze repository volgt als de bron `list` is; een verwijderde lijst valt terug op de standaard | Instellingen > Repositoryspecifieke instellingen > Conflictpreventie |
| `commit-template.txt` (een bestand naast `repo-state.toml`) | Het commitsjabloon; `commit.template` van git wijst ernaar | Instellingen > Repositoryspecifieke instellingen > Berichtsjabloon |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: de AI-instructies van deze repository | Instellingen > Repositoryspecifieke instellingen > AI |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` voor één actie hier | Instellingen > Repositoryspecifieke instellingen > AI |
| `default_remote` | De remote die Push/Pull/Fetch met één klik gebruiken | remote-menu, `gitpoulpi remote default <name>` |
| `hosting_integration` | Het hier vastgepinde `[[integrations]]`-profiel | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Het providerproject dat de PR- / issuelijsten lezen, als `{ integration, project, filter }`. `filter` is optioneel: een providereigen extra clausule (een Jira-JQL-fragment, een Azure-WIQL-voorwaarde, Trello-lijstnamen) die met AND aan de lijstquery wordt gehangen; GitHub en GitLab negeren hem. | zijbalksecties, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Overschrijft hier `git.merge_fast_forward`: `never`, `allowed` of `only` | Instellingen > Repositoryspecifieke instellingen > Merge-opties |
| `[preferences] default_push_targets` | De remotes waar een nieuwe branch ook naartoe pusht, in de branch gekopieerd zodra die voor het eerst een upstream krijgt | Instellingen > Repositoryspecifieke instellingen > Git & codering; zie [Meerdere remotes](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | De eigen waarden van deze repository voor de sleutels van `[ai.review]` en `[ai.hosting_reply]`; ontbrekende sleutels erven de globale | Instellingen > Repositoryspecifieke instellingen > AI |
| `hosting_post_as`, `hosting_identity` | De naam waaronder je berichten aan de host in deze repository worden geplaatst (overschrijft `general.hosting_post_as`), en de login die GitPoulpi leert uit het eerste bericht dat met een bottoken is geplaatst als er geen is ingesteld | Instellingen > Repositoryspecifieke instellingen > SSH & inloggegevens; zie [Gesprekken](conversations.md#plaatsen-als) |
| `assignment_blocked` | Niets kan vanuit GitPoulpi worden toegewezen in de issues en pull requests van deze repository | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | De labels die de kolommen van het issuebord zijn bij een host zonder workflow, in bordvolgorde | de knop **Kolommen** van het bord |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Wat je het laatst van elk gesprek las (de rest is ongelezen), of systeemgebeurtenissen worden getoond, en de reacties die deze installatie plaatste (die een bot mag bewerken of verwijderen) | geschreven door de gespreksweergave |
| `reviews` | De lokale staat van de review in de app per verzoek: openstaande opmerkingen, bekeken bestanden | geschreven door de reviewweergave |
| `ref_visibility` | Verborgen / gesoleerde refs | Refs-zijbalk, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remotes die als geheel uit de grafiek verborgen zijn (elke branch, ook de later opgehaalde) | de ⊙ en het menu van de remote, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Ingeklapte zijbalksecties en branch- en tagmappen. `[folds]` bevat ook `status_folders` (ingeklapte mappen van de bestandsbomen Unstaged / Staged) en `commit_folders` (ingeklapte mappen van de boom met gewijzigde bestanden van een commit, voor elke commit hetzelfde), elk begrensd op 500 paden, de oudste valt eerst weg | de zijbalk, de bestandsbomen |
| `pending_auto_stash` | Een stash die GitPoulpi heeft gemaakt en nog niet heeft teruggezet | geschreven door de daemon; zie [Auto-stash](log-and-history.md#auto-stash) |

## Andere omgevingsvariabelen

| Variabele | Effect |
|---|---|
| `GITPOULPI_CONFIG_DIR` | De configuratiemap (zie hierboven). |
| `GITPOULPI_TOKEN_<ID>` | Een hosting-token voor profiel `<ID>`, boven het opgeslagen token (CI, eenmalig gebruik). |
| `GITPOULPI_GIT` | Het uit te voeren `git`-programma (standaard: `git` op `PATH`; op Windows de echte `mingw64\bin\git.exe` achter de shim `cmd\git.exe` van Git for Windows, wat een proces per aanroep scheelt). |
| `GITPOULPI_LANG=fr` | De interfacetaal, boven `ui.language` (elke `ui.language`-waarde; `qps` is een pseudo-locale voor vertalers). Een onbekende of lege waarde wordt genegeerd. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Helemaal geen afbeeldingen, wat de configuratie ook zegt. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Hints voor de afbeeldingsresolutie (celgrootte in pixels; oversampling, standaard 2, `1` bespaart CPU). |
| `GITPOULPI_NO_BROWSER=1` | Start nooit een webbrowser (de URL wordt nog wel getoond). |
| `GITPOULPI_TIMING=1` | Schrijf aanvraagtijden naar `gitpoulpi-timing.log` in de tijdelijke map (prestatierapporten). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Wacht niet op Enter nadat de TUI bij een fout is afgesloten. |
