[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · **Svenska** · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Konfigurationsreferens

Vilken konfigurationsfil som innehåller vad, var filerna finns och hur ett värde väljs. Varje nyckel, dess standardvärde och vad den gör finns på sidan för dess fil: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) och [`desktop.toml`](desktop-toml.md). Du behöver
sällan redigera en fil för hand: [inställningsskärmen](settings.md) (`Ctrl+,`) skriver
dem medan du ändrar saker, och det gör `gitpoulpi config set` också.

## Två filer: `config.toml` och `tui.toml`

Inställningarna finns i två filer i samma mapp.

| Fil | Innehåll |
|---|---|
| `config.toml` | Allt som är gemensamt för varje sätt att använda GitPoulpi: repositoryn, konton och integrationer, git-beteende, AI, MCP, uppdateringar, installationer, externa verktyg och de få `[ui]`-nycklar som listas under [`[ui]` i `config.toml`](config-toml.md#ui-i-configtoml). |
| `tui.toml` | Terminalgränssnittets gränssnittsinställningar: större delen av `[ui]` (tema, layout, kolumner, diff- och bildvisning, språk, mus- och terminalalternativ, ...), hela tabellen `[keybindings]` och `merge.side_by_side_min_width`. De listas under [`[ui]` i `tui.toml`](tui-toml.md#ui-i-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) och [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) har en tredje fil, [`desktop.toml`](desktop-toml.md), i samma mapp:
en egen kopia av de `[ui]`-nycklar som hör till varje gränssnitt och av `[keybindings]`, plus några egna
nycklar (fönsterstorlek, zoom, menyrad). Det läser och skriver aldrig `tui.toml`. Se
[Inställningar: en gemensam fil, en fil per gränssnitt](desktop.md#inställningar-en-gemensam-fil-en-fil-per-gränssnitt).

- **Hur `tui.toml` uppstår.** GitPoulpi skapar den själv, som en kopia av de
  gränssnittsinställningar som finns i `config.toml`: när terminalgränssnittet
  startar och `config.toml` finns, eller vid den första ändringen av en
  gränssnittsinställning. `config.toml` ändras aldrig av det.
- **När den finns är den den enda källan** för nycklarna den äger. En nyckel den
  inte nämner får sitt standardvärde, inte det värde som en gammal `config.toml`
  fortfarande kan ha för den. För att återställa en sådan nyckel, ta bort den ur
  `tui.toml`.
- **En äldre GitPoulpi** installerad bredvid den här fortsätter att läsa sin egen
  fullständiga `config.toml`. En inställning som ändras i den äldre versionen
  efteråt plockas inte upp av den nyare, och tvärtom.
- **Vilken fil en nyckel finns i.** `gitpoulpi config get <key>` skriver ut filen i
  JSON-fältet `file` (med `--json`), `gitpoulpi config set <key> <value>` skriver
  till den, och `gitpoulpi config path` skriver ut `path` (`config.toml`) och
  `tui_file` (`tui.toml`). `gitpoulpi config get`, `set` och variablerna
  `GITPOULPI_UI_*` behåller samma nyckelnamn (`ui.theme`) oavsett vilken fil som
  innehåller nyckeln; en variabel vinner fortfarande över båda filerna.
- **Installationer.** Utseendet för en annan installation än den primära ligger
  kvar i dess post `[installation.settings.<id>]` i `config.toml` (se
  [`[installation]`](config-toml.md#installation-en-post-per-gitpoulpi-på-den-här-datorn)).

## Var den finns och hur ett värde väljs

| | |
|---|---|
| Fil | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), och `tui.toml` och `desktop.toml` bredvid den. `gitpoulpi config path` skriver ut dem. |
| En annan mapp | `GITPOULPI_CONFIG_DIR=<dir>` flyttar hela konfigurationsmappen (filerna, `sessions/`, daemonens portfiler): en portabel installation, ett test eller en agent som hålls borta från dina egna inställningar. |
| Företräde | inbyggt standardvärde, sedan `config.toml` (`tui.toml` för nycklarna den äger), sedan variabeln `GITPOULPI_*`, sedan en kommandoradsflagga. Det högsta vinner. Ett felaktigt värde (ett felstavat val i filen, en dålig variabel) är ett fel, aldrig tyst ignorerat. |
| Variabler | Versalisera nyckeln och gör punkter till understreck: `general.auto_prune` blir `GITPOULPI_GENERAL_AUTO_PRUNE`. Bara för nycklar som GitPoulpi faktiskt läser (inte de som är markerade *används inte* på sidorna för [`config.toml`](config-toml.md) och [`tui.toml`](tui-toml.md), och inte listor som `ui.log_columns_hidden`). |
| Flaggor | `--backend git2\|system` sätter huvudbackenden för git (`git_backend.main`) för en daemon som det kommandot startar, oavsett vad filerna säger. |
| Token och nycklar | Aldrig i den här filen. Hosting-token och AI-API-nycklar går till din system-credential helper (Git Credential Manager, libsecret / `pass`, Keychain); filen innehåller bara en referens (`token_ref`). Utan helper misslyckas sparandet av en token med ett meddelande, och token gäller bara under sessionen. |

```
gitpoulpi config path                          # filen, och om den finns ännu
gitpoulpi config get general.auto_stash        # värdet, lagret det kom från (default/file/env/flag) och om något läser det
gitpoulpi --json config get ui                 # en hel sektion
gitpoulpi config set general.auto_stash always # kontrolleras mot schemat och skrivs sedan
```

`config set` håller filen gles (bara nycklar som någon har satt) och behåller nycklar
den inte ombetts röra, men tappar kommentarer. Den vägrar listor och hela tabeller,
utom `keybindings.*` (flera tangentkombinationer åtskilda av mellanslag; tomt tar bort
bindningen). Redigera `[[profiles]]`, `[[integrations]]` och `[[ai.profiles]]` i
Inställningar eller för hand.

## Inställningar per repository: `.gitpoulpi/repo-state.toml`

Förvaras inuti repositoryt; mappen ignorerar sig själv (en `.gitignore` med `*`), så
den visas aldrig som en ändring. Skrivs av TUI:t och CLI:t; du redigerar den sällan.

| Nyckel | Vad det är | Sätts med |
|---|---|---|
| `[preferences] encoding` | Åsidosätter `git.default_encoding` här | Inställningar > Git & kodning |
| `[preferences] lfs_enabled` | Åsidosätter `git.lfs_enabled` här | Inställningar > Git & kodning |
| `[preferences.git_backend]` | `main` och `[preferences.git_backend.operations]`: det här repositoryts egna val av git-backend, i samma form som [`[git_backend]`](config-toml.md#git_backend-vilken-implementation-som-gör-git-arbetet); de vinner över de globala | Inställningar > Git & kodning (**Git-backend**, huvudbackenden) |
| `[preferences] profile` | `[[profiles]]`-id:t som signerar commits här; saknas det gäller `general.active_profile` | verktygsfältets profilkombolista, **Repository: Byt profil...** |
| `[preferences] autocrlf`, `eol` | *Används inte ännu* | Inställningar > Git & kodning |
| `[preferences] push_after_commit` | Pusha grenen till dess upstream efter varje commit (av när den saknas) | Inställningar > Repo-specifika inställningar > Commit |
| `[preferences] skip_hooks_by_default` | Commit-formulärets Hoppa över hooks är ikryssat från början (av när den saknas) | Inställningar > Repo-specifika inställningar > Commit |
| `[preferences] squash_merge` | En merge av en lokal gren gör squash: stagear, ingen merge-commit (av när den saknas) | Inställningar > Repo-specifika inställningar > Alternativ för merge |
| `[preferences] template_apply`, `template_strip_comments` | Fyll i ett tomt commit-formulär med mallen; ta bort `#`-kommentarsrader när commiten görs (båda av när de saknas) | Inställningar > Repo-specifika inställningar > Meddelandemall |
| `[preferences] conflict_detection` | Proaktiv konfliktdetektering för det här repositoryt; saknas den gäller `general.conflict_detection` | Inställningar > Repo-specifika inställningar > Konfliktförebyggande |
| `[preferences] conflict_base_branches` | Repositoryts egna mönster för Basgrenar, ett per rad (används fortfarande som **Egen lista**) | Inställningar > Repo-specifika inställningar > Konfliktförebyggande |
| `[preferences] conflict_base_source` | Var Basgrenar kommer från: `default` (den globala standardlistan), `list` (`conflict_base_list`) eller `own` (`conflict_base_branches`). Saknas den: egna mönster när det finns några, annars standarden | Inställningar > Repo-specifika inställningar > Konfliktförebyggande |
| `[preferences] conflict_base_list` | Den `[conflict_prevention.lists.<namn>]` som det här repositoryt följer när källan är `list`; en borttagen lista faller tillbaka på standarden | Inställningar > Repo-specifika inställningar > Konfliktförebyggande |
| `commit-template.txt` (en fil bredvid `repo-state.toml`) | Commit-mallen; gits `commit.template` pekar på den | Inställningar > Repo-specifika inställningar > Meddelandemall |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: det här repositoryts AI-instruktioner | Inställningar > Repo-specifika inställningar > AI |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` för en åtgärd här | Inställningar > Repo-specifika inställningar > AI |
| `default_remote` | Remoten som enklicks-Push/Pull/Fetch använder | remote-menyn, `gitpoulpi remote default <name>` |
| `hosting_integration` | `[[integrations]]`-profilen som är fastnålad här | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Leverantörsprojektet som PR- / ärendelistorna läser, som `{ integration, project, filter }`. `filter` är valfritt: en leverantörsspecifik extra klausul (ett Jira JQL-fragment, ett Azure WIQL-villkor, Trello-listnamn) som läggs med AND på listfrågan; GitHub och GitLab ignorerar den. | sidofältets sektioner, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Åsidosätter `git.merge_fast_forward` här: `never`, `allowed` eller `only` | Inställningar > Repo-specifika inställningar > Alternativ för merge |
| `[preferences] default_push_targets` | De remotes en ny gren också pushar till, kopierade in i grenen när den först får en upstream | Inställningar > Repo-specifika inställningar > Git & kodning; se [Flera remotes](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Det här repositoryts egna värden för nycklarna i `[ai.review]` och `[ai.hosting_reply]`; saknade nycklar ärver de globala | Inställningar > Repo-specifika inställningar > AI |
| `hosting_post_as`, `hosting_identity` | Namnet dina meddelanden till värden publiceras under i det här repositoryt (åsidosätter `general.hosting_post_as`), och den inloggning GitPoulpi lär sig från det första meddelandet som publiceras med en bottoken när ingen är satt | Inställningar > Repo-specifika inställningar > SSH & inloggning; se [Konversationer](conversations.md#publicera-som) |
| `assignment_blocked` | Inget kan tilldelas från GitPoulpi i det här repositoryts ärenden och pull requests | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Etiketterna som är kolumnerna på ärendetavlan hos en värd utan arbetsflöde, i tavlans ordning | tavlans knapp **Kolumner** |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Vad du senast läste i varje konversation (resten är olästa), om systemhändelser visas, och kommentarerna den här installationen publicerat (de en bot får redigera eller radera) | skrivs av konversationsvyn |
| `reviews` | Granskningens lokala tillstånd per begäran: väntande kommentarer, visade filer | skrivs av granskningsvyn |
| `ref_visibility` | Dolda / soloade refs | Refs-sidofältet, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remotes som dolts i grafen som helhet (varje gren, även de som hämtas senare) | remotens ⊙ och meny, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Hopfällda sidofältssektioner samt gren- och taggmappar. `[folds]` innehåller också `status_folders` (hopfällda mappar i Unstaged- / Staged-filträden) och `commit_folders` (hopfällda mappar i en commits träd över ändrade filer, detsamma för varje commit), var och en begränsad till 500 sökvägar, äldsta tas bort först | sidofältet, filträden |
| `pending_auto_stash` | En stash GitPoulpi gjorde och inte har satt tillbaka | skrivs av daemonen; se [Auto-stash](log-and-history.md#auto-stash) |

## Andra miljövariabler

| Variabel | Effekt |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Konfigurationsmappen (se ovan). |
| `GITPOULPI_TOKEN_<ID>` | En hosting-token för profilen `<ID>`, före den lagrade (CI, engångsbruk). |
| `GITPOULPI_GIT` | Den `git`-körbara fil som ska köras (standard: `git` i `PATH`; på Windows den riktiga `mingw64\bin\git.exe` bakom Git for Windows `cmd\git.exe`-shim, vilket sparar en process per anrop). |
| `GITPOULPI_LANG=fr` | Gränssnittsspråket, före `ui.language` (vilket `ui.language`-värde som helst; `qps` är en pseudo-locale för översättare). Ett okänt eller tomt värde ignoreras. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Inga bilder alls, oavsett vad konfigurationen säger. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Tips om bildupplösning (cellstorlek i pixlar; översampling, standard 2, `1` sparar CPU). |
| `GITPOULPI_NO_BROWSER=1` | Starta aldrig en webbläsare (URL:en visas ändå). |
| `GITPOULPI_TIMING=1` | Skriv förfrågningstider till `gitpoulpi-timing.log` i temp-mappen (prestandarapporter). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Vänta inte på Enter efter att TUI:t avslutats med ett fel. |
