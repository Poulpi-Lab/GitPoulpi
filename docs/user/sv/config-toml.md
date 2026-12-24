[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · **Svenska** · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Referens för `config.toml`

Varje nyckel i `config.toml`, dess standardvärde och vad den gör: inställningarna som är gemensamma för varje sätt att använda GitPoulpi. Var filen finns och hur ett värde väljs: [Konfigurationsreferens](config-reference.md). Terminalgränssnittets inställningar finns i [`tui.toml`](tui-toml.md).

I tabellerna betyder **Omstart** att värdet läses vid start; allt annat gäller direkt
(eller vid nästa uppdatering, fetch eller när Inställningar stängs).

## `[general]`

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `general.default_backend` | `"git2"` | Den äldre stavningen av huvudbackenden för git: `git2` eller `system`. Läses fortfarande när `git_backend.main` inte är satt (och dess variabel eller `--backend` vinner fortfarande över en `git_backend.main` i filen). Inställningar skriver `git_backend.main` och tar bort den här nyckeln. Se [`[git_backend]`](#git_backend-vilken-implementation-som-gör-git-arbetet). |
| `general.auto_stash` | `"ask"` | När lokala ändringar blockerar en checkout (även en ny grens), pull, merge, rebase, cherry-pick, revert eller stash pop/apply: `ask` (en dialog i TUI:t; CLI och MCP misslyckas och namnger `--autostash`), `always` (stash, kör, pop) eller `never` (vägra). Se [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | Auto-stashen tar också med ospårade filer. |
| `general.initial_commits_in_graph` | `5000` | Commits som Log laddar först (minst 500). Högre kostar minne och ritningstid på stora repositories. |
| `general.lazy_load_commits_in_graph` | `true` | Ladda äldre commits när du rullar nära slutet. Av: Log stannar vid det första antalet. |
| `general.commits_per_lazy_page` | `1000` | Commits per bakgrundssida (minst 50). |
| `general.max_commits_in_graph` | `100000` | Var lazy loading stannar (cirka 300 byte per commit); `0` = ingen gräns. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch All i bakgrunden var N:e minut, 0 till 60; `0` = av. **Omstart.** |
| `general.auto_fetch_interval_unit` | `"auto"` | Enheten som Inställningar visar intervallet i: `minutes`, `hours` eller `auto`. Bara visning: intervallet är alltid `auto_fetch_interval_minutes` minuter. `auto` (och en konfiguration utan nyckeln) väljer den största enhet som delar minuterna jämnt (60 visas som ”1 timme”, 45 som ”45 minuter”); en enhet som inte passar ignoreras. Inställningar skriver båda nycklarna; en äldre GitPoulpi ignorerar enheten och läser fortfarande minuterna. |
| `general.fetch_on_tab_open` | `true` | Fetch All när en flik öppnas (hoppas över om GitPoulpi hämtade det repositoryt för mindre än 60 s sedan). |
| `general.post_quantum_tls` | `true` | Erbjuder det hybrida postkvantutbytet av nycklar X25519MLKEM768 på GitPoulpis egna säkra anslutningar: hosting och ärendehantering, AI-leverantörer, avatarer, typsnitt och uppdateringsnedladdningar. På som standard. Stäng av om en proxy eller en gammal server nekar anslutningen. Gits egen trafik (även SSH) påverkas inte. En ändring gäller från nästa anslutning. Den del av en uppdatering som körs med administratörsrättigheter läser inte filen och erbjuder alltid den hybrida gruppen. |
| `general.auto_prune` | `true` | Fetch rensar också remote-spårande grenar som inte längre finns. Kan inte ångras: en rensad ref kommer tillbaka vid nästa fetch om grenen dyker upp igen. Ange `false` för att behålla dem. |
| `general.auto_prune_tags` | `false` | Ett fetch tar också bort de lokala taggar som remoten har tagit bort (bara taggar som fanns på den; en tagg du aldrig pushat behålls). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Uppdatering av listorna med pull requests / ärenden och verktygsfältets chip, 0 till 120; `0` = bara på begäran och vid händelser. |
| `general.hosting_refresh_unit` | `"auto"` | Enheten som Inställningar visar uppdateringen i: `minutes`, `hours` eller `auto`, läst som `general.auto_fetch_interval_unit`. Bara visning. |
| `general.hosting_post_as` | `""` | Namnet som meddelanden till en värd publiceras under när repositoryts token tillhör en bot (en GitHub App-token), till exempel `my-app[bot]`: visas i varje textruta och används för att känna igen dina egna kommentarer. Tomt: efterfrågas från värden, annars inlärt från det första inlägget. Ett repository kan åsidosätta det (Inställningar, repositoryts SSH och inloggning). |
| `general.keep_submodules_up_to_date` | `false` | Efter en checkout eller pull, `git submodule update --init --recursive` när en submodul inte är i takt. Se [Submoduler](submodules.md). |
| `general.default_branch_name` | `"main"` | Första gren i ett repository som skapas med Init; tomt låter git bestämma. Byter inte namn på något. |
| `general.delete_orig_files_after_merge` | `false` | Efter en merge som lyckas, ta bort `*.orig`-säkerhetskopiorna. |
| `general.optimistic_display` | `false` | ”Visa ref-ändringar direkt”: att ta bort, byta namn på, skapa eller snabbspola (fast-forward) en gren och att skapa, flytta eller ta bort en tagg visar direkt det väntade resultatet (pillen borttagen, flyttad eller tillagd, i kursiv som väntande) tills de verkliga refsen kommer; en åtgärd som misslyckas tas tillbaka och statusraden säger det. Till dess avvisas en åtgärd på en väntande ref, med orsaken. Gäller direkt. |
| `general.remember_tabs` | `true` | Öppna förra sessionens flikar igen. När den är av öppnar en start i ett repository bara det repositoryt, och en start utanför ett repository öppnar bara Hem. **Omstart.** |
| `general.radar_enabled` | `true` | [Radar](radar.md): dess flik, palettkommandon, `Alt+R` och dess hämtning i bakgrunden. Av döljer allt detta och inget hämtas för den. Gäller direkt; visas inte i ett bygge utan funktionen `radar`. |
| `general.startup_tab_in_repo` | `"current-repo"` | Fliken som en start öppnar på när mappen den startar i ligger i ett repository: `"current-repo"` (det repositoryts flik, öppnad vid behov), `"last"` (fliken som var aktiv vid senaste avslutet), `"home"` eller `"radar"`. Ett repository som anges med `--repo` öppnar alltid sin egen flik. `"last"` blir Hem med `remember_tabs` av eller när inget är sparat; `"radar"` blir Hem när Radar är av eller saknas i bygget. Läses en gång vid start; kräver omstart. |
| `general.startup_tab_outside_repo` | `"home"` | Fliken som en start öppnar på när mappen den startar i inte är ett repository (till exempel en användarmapp): `"home"`, `"last"` eller `"radar"`. `"last"` blir Hem med `remember_tabs` av eller när inget är sparat; `"radar"` blir Hem när Radar är av eller saknas i bygget. Läses en gång vid start; kräver omstart. |
| `general.startup_tab_launcher` | `"last"` | Fliken som en start öppnar på när GitPoulpi startas från genvägen på skrivbordet eller i Startmenyn som det skapade (den skickar `--launcher`), oavsett mapp: `"home"`, `"last"` eller `"radar"`. Har företräde framför de två inställningarna ovan. `"last"` blir Hem med `remember_tabs` av eller när inget är sparat; `"radar"` blir Hem när Radar är av eller saknas i bygget. Läses en gång vid start; kräver omstart. |
| `general.group_worktree_tabs` | `true` | Håll flikarna för ett repositorys länkade worktrees direkt efter repositoryts egen flik: när en worktree öppnas, när en worktree-flik dras bort (den hoppar tillbaka intill sin grupp; repositoryts flik är gruppens huvud och dess worktrees följer den) och när inställningen slås på. Av lämnar flikarna där du placerat dem. |
| `general.undo_depth` | `100` | Hur många operationer Ångra kan gå tillbaka; `0` = obegränsat. |
| `general.conflict_detection` | `true` | Proaktiv konfliktdetektering: ett märke i Log när en merge av den aktuella grenen i grenen den startade från skulle ge konflikter, beräknat i bakgrunden (en merge i minnet: inget ändras i dina filer, ditt index eller dina refs). Ett repository kan stänga av den för sig själv (`[preferences] conflict_detection`). Basgrenarna den jämför med har egna listor: [`[conflict_prevention]`](#conflict_prevention-listor-över-basgrenar). Se [Lösa merge-konflikter](merge-conflicts.md#konfliktförebyggande). |
| `general.dev_mode` | saknas (automatiskt) | För dig som bygger GitPoulpi från en utcheckning; visas aldrig i Inställningar. Saknas: på när den körbara filen som körs ligger i `<checkout>/target/<profile>/` (`Cargo.toml` och `crates/gitpoulpi-tui` bredvid `target`). `true` / `false` tvingar fram läget. Utvecklarläget låser bara upp `ui.launcher_build`. Bygget i checkoutens skrivbordsarbetsyta räknas också: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Registrera det ett skal eller en AI-agent gör med grenar, taggar, stashar och HEAD som poster i ångrahistoriken, markerade utanför, så att `Ctrl+Z` kan ta tillbaka det. Ändringar av filer fångas aldrig. Kräver `undo_enabled`. Se [Ångra och gör om](undo-redo.md#ändringar-gjorda-utanför-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: ingen bokföring för ångra alls (snabbast), ångrahistoriken raderas, knapparna Ångra/Gör om försvinner. Se [Ångra och gör om](undo-redo.md). |
| `general.active_profile` | `""` | Id för den `[[profiles]]`-identitet commits görs med. Tomt, eller en profil med tomt namn eller e-post: gits `user.name` / `user.email`. |
| `general.external_editor` | `""` | Kommando för en fils *Öppna i redigerare*, t.ex. `code -r {file}`. Tomt: VS Code om det är installerat, annars systemets standard. |
| `general.external_diff_tool` | `""` | Kommando för *Öppna i externt diff-verktyg*: `{local}` (committad / HEAD-version), `{remote}` (arbetskatalogens / indexets version). Tomt: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Kommando för *Öppna i externt merge-verktyg* på ett konfliktkort (en binär, LFS- eller för stor fil): `{base}`, `{local}` (A, nuvarande), `{remote}` (B, inkommande) och `{merged}` (filen som verktyget skriver resultatet till; GitPoulpi stagear den när verktyget avslutas utan fel). Tomt: `git mergetool --no-prompt`. |
| `general.file_explorer` | per OS | Kommando för *Visa i mapp*: `{path}` (filen), `{dir}` (dess mapp). Standardvärden: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

De tre kommandomallarna delas först upp i argument (`"..."` grupperar ett ord), och
sedan fylls platshållarna i, så sökvägar med mellanslag förblir ett enda argument.
Inget skal är inblandat.

```toml
[[profiles]]                # commit-identiteter (Inställningar > Profiler)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` i `config.toml`

De få `[ui]`-nycklar som är desamma oavsett vilket gränssnitt du använder: externa verktyg på den här datorn, den här installationens identitet, vilka nättjänster som tillfrågas om avatarer och standardvärdena för `log --format mermaid`. De läses bara från `config.toml`; de andra `[ui]`-nycklarna finns i [`tui.toml`](tui-toml.md#ui-i-tuitoml).

**Öppna en mapp på annat håll**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.open_in` | *(saknas)* | Listan [Öppna i](open-in.md), en array av tabeller `[[ui.open_in]]` med `label` och `command`. Saknas den betyder det ”inte konfigurerad ännu”: listan beräknas från de äldre `ui.terminal_launch*`-nycklarna (ett värde som inte är `auto` blir första posten), OS:ets filhanterare, multiplexrarna och terminalerna som upptäcks i miljön (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) och redigerarna som finns i `PATH`. Första sparandet från Inställningar skriver listan. `open_in = []` är en tom lista. Kan inte sättas med `config set` (redigera filen). |
| `ui.open_in_default` | `""` | Etiketten på posten som ”Öppna i standard” kör; tomt eller okänt betyder första posten. |
| `ui.terminal_launch` | `"auto"` | Äldre, se nedan och [Öppna i](open-in.md). Hur den gamla *Terminal här* öppnade en terminal: `auto` (förinställningen `ui.launch`, annars `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), en förinställning eller `custom`. |
| `ui.terminal_launch_command` | `""` | Mallen `custom`; `{repo}` är mappen. |

**`ui.open_in`-kommandon** delas först upp i argument (blanksteg, `'...'`, `"..."`), och sedan ersätts variablerna inuti varje argument, så en mapp med mellanslag förblir ett enda argument; inget skal är inblandat om inte kommandot startar ett (`sh -c '... "$GITPOULPI_CWD"'`). Variabler: `${cwd}` (flikens mapp), `${repo}` (repositoryts rot), `${name}` (mappens basnamn), `${branch}` (tom när frånkopplad), `${web_url}` (webbsidan för `origin`-remoten när den är ett GitHub- eller GitLab-projekt, annars tom; en post som använder den vägrar köras när den är tom), `${env:NAME}` (tom när den inte är satt). Det gamla `{repo}` betyder fortfarande `${cwd}`. Varje annan `${...}` är ett fel som namnger den. Exempel:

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

Äldre: `ui.terminal_launch` och `ui.terminal_launch_command` läses fortfarande (de ger listan dess första innehåll medan `ui.open_in` saknas: `custom` blir ”Terminal (custom)” med `{repo}` omskrivet till `${cwd}`, ett förinställnings-id blir den förinställningen) men ersätts av `ui.open_in`.

**Bildredigerare**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.image_editors` | *(saknas)* | Bildredigerarna för ”Redigera i”, en array av tabeller `[[ui.image_editors]]` med `label` och `command`. Saknas den betyder det ”inte konfigurerad ännu”: listan är redigerarna som upptäcks på den här datorn (program i `PATH`, Flatpak-installationer, kända installationsmappar på Windows, `/Applications` på macOS), sedan OS:ets standardapp. Första sparandet från Inställningar skriver listan. `image_editors = []` är en tom lista. Kan inte sättas med `config set` (redigera filen). |
| `ui.image_editor_default` | `""` | Etiketten på redigeraren som ”Redigera i standard” kör; tomt eller okänt betyder första posten. |

**`ui.image_editors`-kommandon** delas först upp i argument (blanksteg, `'...'`, `"..."`), och sedan ersätts variablerna inuti varje argument, så en sökväg med mellanslag förblir ett enda argument; inget skal är inblandat. Variabler: `${file}` (bildens absoluta sökväg), `${dir}` (dess mapp), `${name}` (dess filnamn), `${repo}` (repositoryts rot, tom för en temporär kopia), `${env:NAME}` (tom när den inte är satt). Varje annan `${...}` är ett fel som namnger den. En bild som inte är arbetskatalogens fil (en commits version, indexet, en borttagen fil) öppnas som en **skrivskyddad temporär kopia**, så en redigerare kan inte röra repositoryt. Redigerare utan kommandorad (Affinity Photo från Microsoft Store, vissa Photoshop-installationer) finns inte bland förinställningarna: skriv en egen post. Exempel:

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

**Startare och identitet**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.logo_color` | `""` | Logotypens färgsättning i Om-fönstret, en slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); tomt eller okänt betyder byggets standard (`lavender`). Skrivs när du klickar på logotypen eller väljer en färg i Om-fönstret. |
| `ui.command_alias` | `""` | Namnet på kommandot som startar GitPoulpi från en terminal, till exempel `gp` (Inställningar > Startare, `gitpoulpi alias create`). Tomt: inget. Bara bokstäver, siffror, `-`, `_` och `.`. Det är bara namnet som knappen **Skapa: kommandoalias** använder; inget finns förrän du skapar det. |
| `ui.command_alias_add` | `""` | Namnet på det andra kommandot, till exempel `gpa`, som kör `gitpoulpi --add`: det öppnar den aktuella mappen som en ny flik i den GitPoulpi som redan körs (Inställningar > Startare, `gitpoulpi alias create gpa --add`). Tomt: inget. Samma namnregler; skapas tillsammans med `ui.command_alias` av knappen **Skapa**. |
| `ui.launcher_build` | `"current"` | Bara i utvecklarläge (se `general.dev_mode`; visas i Inställningar > Startare bara då, ignoreras annars). `"current"`: genvägarna och kommandoaliaset startar det bygge som skapade dem. `"newest"`: de startar det senast byggda av `target/dist` och `target/release` i utcheckningen, avgjort vid varje klick, och att starta något av byggena skriver aldrig om dem. För skrivbordsprogrammet väljer `"newest"` mellan `desktop/target/dist` och `desktop/target/release`, aldrig ett terminalbygge. |

**Avatarsökning**

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Uppslagsordning: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. En GitLab-värd tillfrågas bara via en ansluten profil. |

**Mermaid-standardvärden** (`log --format mermaid`; Logs Kopiera som Mermaid gitGraph kommer ihåg sina val från popupen)

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Detaljnivå för Logs Kopiera som Mermaid gitGraph: `structure`, `refs`, `subjects`, `full` (kommer ihåg från popupen; standard för `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Den grafens riktning: `lr` (vänster till höger) eller `tb` (uppifrån och ned). |
| `ui.mermaid_fence` | `false` | Omge det kopierade Mermaid-skriptet med ett `mermaid`-kodblock. |
| `ui.mermaid_subject_width` | `40` | Ämnesraderna kortas till så här många tecken i Mermaid-id:n (`subjects`, `full`). |

## `[editor]`

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `editor.tab_size` | `4` | Kolumner per tabbstopp, 1 till 8 (redigerare och diffar). |
| `editor.eol` | `"auto"` | Radslut som den inbyggda redigeraren skriver: `auto` (behåll filens), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Språkfärger i redigeraren. |
| `editor.line_numbers` | `true` | Radnummer i redigeraren och diffarna. |
| `editor.follow_selection` | `true` | Medan redigeraren är öppen öppnas en annan fil som markeras i högerpanelen även i redigeraren, efter att du fått frågan om osparade ändringar ska sparas. En fil som inte kan redigeras öppnas i sin vanliga vy. En fil från en commit lämnar redigeraren för sin diff. |

## `[git]`, `[credentials]`, `[ssh]`

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `git.pull_mode` | `"merge"` | Vad Pull (knappen, `Ctrl+G p`, `Git: Pull`) gör: `merge` (fast-forward när det går), `ff_only`, `rebase`. Skickas alltid uttryckligen till git. Det gamla `fetch_all` läses som `merge`. |
| `git.push_behavior` | `"direct"` | `direct` pushar till standardremoten; `ask` visar remote-menyn först. |
| `git.push_group_preflight` | `true` | Innan en gren pushas till flera remotes: kontrollera varje mål först (`ls-remote`, plus en fetch av den remoten bara när den skiljer sig), så att ett problem på en senare remote upptäcks före den första pushen. |
| `git.commit_graph_maintenance` | `true` | Håller gits commit-graph-fil (`objects/info/commit-graph`, den enda fil som även libgit2 läser) för varje öppet repository aktuell: daemonen skriver den med `git commit-graph write --reachable --changed-paths` när den saknas eller när en grens spets inte finns i den (nya commits, en fetch), några sekunder efter en begäran för repositoryt, med låg prioritet, en skrivning i taget, aldrig över en annan skrivares lås. Respekterar `core.commitGraph = false`. `false`: GitPoulpi skriver den aldrig. På som standard eftersom git själv håller filen som standard (`gc.writeCommitGraph`) och den är en cache, inte en inställning: inget i din konfiguration ändras. Gäller direkt. |
| `git.merge_fast_forward` | `"never"` | Vad en merge du startar (grenmenyn, dra och släpp, paletten, `gitpoulpi merge`) gör när grenen kunde fast-forwardas: `never` gör alltid en merge-commit (`--no-ff`), `allowed` gör fast-forward när det går (gits standard, `merge.ff` gäller), `only` gör fast-forward eller avvisar. Ett repositorys eget val (Inställningar > Alternativ för merge, `merge_fast_forward` i dess `repo-state.toml`) går före; CLI:ts `--ff`, `--no-ff` och `--ff-only` går före båda. Direkt. |
| `git.default_encoding` | `"utf-8"` | Kodning för text som **inte** är giltig UTF-8 (filinnehåll, blame, diffar, commit-meddelanden utan `encoding`-huvud): vilken WHATWG-etikett som helst (`windows-1252`, `shift_jis`, ...). Bara visning; staging kodar aldrig om. Ett repository kan åsidosätta den. |
| `git.lfs_enabled` | `true` | Visa och styr Git LFS. Ett repository kan åsidosätta den. Se [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Före en pull eller push av ett repository som använder LFS, installera dess LFS-filter / pre-push-hook (`git lfs install --local`, bara det här repositoryt) när de saknas. Se [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Används inte*: ett repositorys `core.autocrlf` / `core.eol` är gits egna inställningar, som redigeras i Inställningar > Git & kodning (eller `gitpoulpi repo-config`). Detsamma gäller `core.fsmonitor` och `core.untrackedCache` (sidans reglage skriver `true` eller tar bort nyckeln). |
| `credentials.https_mode` | `"credential_helper"` | HTTPS-autentisering för fetch, pull, push, clone: `credential_helper` (gits), `prompt` (ignorera helpers; git frågar i en terminal, så det misslyckas i bakgrundsdaemonen), `none` (bara publika remotes). Gamla `encrypted_file`-värden läses som `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Typen som *Generera nyckelpar* skapar: `ed25519`, `rsa` (4096 bitar), `ecdsa` (NIST P-256); filen är `gitpoulpi_<type>`. SSH självt använder alltid din ssh-agent och ssh-konfiguration. |
| `ssh.private_key_path`, `ssh.public_key_path` | ej satt | Noteras av *Generera nyckelpar*. När `ssh.private_key_path` är satt kör fetch, pull, push och clone git med `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` gör samma sak (ssh väljer den matchande agentnyckeln) när den privata sökvägen är tom. En `GIT_SSH_COMMAND`/`GIT_SSH` i miljön eller en `core.sshCommand` i gitkonfigurationen (den fastnålade per repository, `gitpoulpi ssh-command set --key`) vinner. Läses före varje överföring, så ändringar gäller nästa. |

## `[git_backend]` (vilken implementation som gör git-arbetet)

Inställningar > **Git-backend**. Direkt: daemonen läser dem vid varje begäran, så en
ändring gäller nästa åtgärd utan omstart (en `--backend` som daemonen startades med
vinner fortfarande för huvudbackenden).

```toml
[git_backend]
main = "system-git"           # absent: general.default_backend, else libgit2

[git_backend.operations]
status = "libgit2"            # absent or "inherit": the main backend
```

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `git_backend.main` | inte satt (libgit2) | `libgit2` (i processen, ingen process för de flesta läsningar; det den inte kan göra exakt som git lämnar den fortfarande till programmet `git`), `system-git` (det installerade `git`) eller `wsl` (git i en WSL-distribution, bara Windows, se [Git i WSL](#git-i-wsl)). De äldre orden `git2` och `system` accepteras. |
| `git_backend.wsl_distro` | `""` | WSL-distributionen som `wsl` kör git i, så som `wsl --list` namnger den; tomt: WSL:s standarddistribution. Ett repositorys eget värde vinner. |
| `git_backend.operations.repository` | `"inherit"` | Öppna och skapa repositoryn (det finns inget repository än, så ett repositorys eget val gäller inte). |
| `git_backend.operations.status` | `"inherit"` | Status och rebase-läget. libgit2 använder fortfarande `git` i ett LFS-repository och medan en rebase pågår. |
| `git_backend.operations.log` | `"inherit"` | Log, commit-meddelanden och -statistik, reflog, mailmap-namn. libgit2 använder fortfarande `git` för en log filtrerad på sökväg. Det totala antalet commits styrs av `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Diffar. libgit2 använder fortfarande `git` för diffar av arbetskatalogen och indexet i ett LFS-repository. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Filinnehåll, trädlistningar, sökning i trädet, listor över LFS-pekare. |
| `git_backend.operations.refs` | `"inherit"` | Listor över grenar, taggar, remotes, stashar, worktrees och submoduler; revisionsuppslag, merge-baser, före/efter. |
| `git_backend.operations.conflicts` | `"inherit"` | Konfliktlistor och -steg, konfliktförutsägelse. När det väl finns konflikter använder listningen av dem och trevägsmergen av en fil `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, kasta. Hunks och rader, och allt i ett LFS-repository, använder `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Med commit-hooks, eller när en merge, cherry-pick eller revert avslutas, lämnar libgit2 commiten till `git`. |
| `git_backend.operations.branches` | `"inherit"` | Skapa, byta namn, ta bort, sätta upstream, snabbspola. Att snabbspola den utcheckade grenen, och allt i ett LFS-repository, använder `git`. |
| `git_backend.operations.tags` | `"inherit"` | Skapa, ta bort, annotera och flytta taggar. |
| `git_backend.operations.reset` | `"inherit"` | Reset: bara `soft` görs av libgit2; `mixed` och `hard` använder alltid `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword och amend. |
| `git_backend.operations.config` | `"inherit"` | Repositoryts git-konfiguration, dess SSH-kommando, remote-URL:er (en remote utan URL än använder `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Ångrahistorikens ögonblicksbilder; själva ångrahistoriken provar libgit2 först, oavsett vad som valts. |

Varje nyckel `git_backend.operations.*` ovan tar `inherit`, `libgit2`, `system-git` eller `wsl` (bara Windows).

Familjerna som bara ett git-program utför tar `inherit`, `system-git` eller `wsl` (bara Windows); `libgit2` accepteras men svarar aldrig för dem. `inherit` använder huvudbackenden när den är ett git-program (`system-git` eller `wsl`), annars `system-git`.

| Nyckel | Standard | Vad den täcker |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, kontroller av remotes och remote-refs. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, en utcheckad spårningsgren, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick och revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktrees. |
| `git_backend.operations.submodules` | `"inherit"` | Submoduler. |
| `git_backend.operations.rewrite` | `"inherit"` | Historikomskrivning, uppdelning av commits, ändringar i mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Patchfiler, `git am`, kasta hunks. |
| `git_backend.operations.file_history` | `"inherit"` | Filhistoriken. |
| `git_backend.operations.patch_ids` | `"inherit"` | Patch-id-likvärdighet (`git cherry`). libgit2:s patch-id är inte det som git jämför. |
| `git_backend.operations.remotes` | `"inherit"` | Lägga till, byta namn på och ta bort remotes. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Konfliktlösning. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Ändringar av ignore, attribut och radslut, radera filer. |
| `git_backend.operations.recovery` | `"inherit"` | Avbrutna åtgärder, indexlåset, förlorade commits. |

`gitpoulpi config set` vägrar `wsl` utanför Windows; en fil som nämner det (synkad från en Windows-dator) läses ändå in, och där gör systemets git det arbetet. Flaggan `--backend` känner bara till `git2` och `system`.

Ett repository åsidosätter dem i sin `repo-state.toml` (`[preferences.git_backend]`,
samma form). Starkast först: repositoryts val för åtgärden, repositoryts
`main`, det globala valet för åtgärden, den globala `main`.

### Git i WSL

`wsl` kör git i en Linuxdistribution i Windows-undersystemet för Linux. Det kräver WSL, en distribution och git 2.34 eller senare i den; annars misslyckas varje åtgärd som skickas dit med ett meddelande som säger vad som saknas, och Inställningar erbjuder inte valet. GitPoulpi startar en enda `wsl.exe` per distribution för alla sina git-kommandon (att starta `wsl.exe` kostar mycket mer än de flesta git-kommandon) och kör ett litet hjälpprogram som kopieras till `~/.cache/gitpoulpi/` i distributionen första gången. Både WSL 1- och WSL 2-distributioner fungerar: GitPoulpi pratar bara med `wsl.exe`. För ett repository på en Windows-enhet är WSL 1 oftast snabbast för git (det läser enheten direkt, medan WSL 2 går via ett lager för fildelning); för ett repository i distributionens eget filsystem är det WSL 2.

| Ämne | Vad som händer |
|---|---|
| Sökvägar | Windows-sökvägar blir WSL-sökvägar och tillbaka: `C:\x` är `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (eller `\\wsl$\...`) är `/x` i den distributionen. Ett repository i en annan distribution, eller på en nätverksresurs, går inte att nå. |
| Radslut | Git för Windows sätter oftast `core.autocrlf` i sin egen konfiguration, som Git i WSL inte läser. För ett arbetsträd på en Windows-enhet ger GitPoulpi Git i WSL Windows `core.autocrlf` och `core.eol` som dess systemkonfiguration, så att båda ser samma filer; din WSL-`~/.gitconfig` och repositoryts egen konfiguration vinner fortfarande. |
| Fillägen | På en Windows-enhet ser filer körbara ut för Linux; repositories som Git för Windows skapat har `core.filemode = false`, vilket Git i WSL följer. Ett repository som Git i WSL skapat på en Windows-enhet får samma svar från git självt. |
| En sida per repository | Git för Windows och Git i WSL sparar olika fildetaljer i indexet, så när den ena uppdaterar det läser den andra om varje fil. Håll ett repository på en sida: Inställningar och loggen varnar när ett repositorys indexåtgärder är fördelade mellan de två. |
| Remotes och konfiguration | Värden som skrivs till repositoryts konfiguration behåller sin stavning, så att Windows-verktyg fortfarande kan använda dem: en remote som lagts till som `C:\x\repo.git` förblir så, och Git i WSL når den genom en URL-omskrivning som GitPoulpi ger den för varje nätverkskommando (Git LFS:s `file:///C:/...`-form också). Andra konfigurationsvärden med Windows-sökvägar (en credential helper eller hook-kommando, en signeringsnyckel, en `lfs.url`) översätts inte. |
| Indexuppdatering | Före kommandona som litar på indexets fildetaljer utan att kontrollera dem (`reset`, `read-tree`, `sparse-checkout`) uppdaterar GitPoulpi indexet åt Git i WSL, så att detaljer som Git för Windows sparat inte får det att vägra en fil som ändrad. |
| Worktrees | En worktree som Git i WSL skapat sparar Linux-sökvägar i sin `.git`-fil, som Windows-verktyg inte kan följa (och tvärtom). |
| Reftable | Ett repository i reftable-formatet kräver git 2.45 eller senare i distributionen. |
| Inloggningsuppgifter | Git i WSL använder credential helper från sin egen konfiguration. För att dela Git för Windows Credential Manager, sätt i WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. Ett repositorys egen inloggning som satts i GitPoulpi gäller fortfarande, med översatta programsökvägar. |
| SSH | Distributionens egen `ssh`, nycklar och agent. En nyckelfil på en Windows-enhet vägras oftast av ssh där (behörigheterna ser för öppna ut). |
| Hooks, LFS, signering | Hooks körs i Linux (med Linux-verktyg); Git LFS kräver `git-lfs` installerat i distributionen; signering använder distributionens `gpg` eller ssh. |

## `[[integrations]]` (hosting och ärendehantering)

Skrivs av Inställningar > Integrationer eller `gitpoulpi hosting integrations add`. Varje
slag har en klient (bara personliga token, ingen OAuth).

```toml
[[integrations]]
id = "corp"                         # det --id tar; token lagras under integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # API-roten härleds från den
token_ref = "integration:corp"      # en referens, aldrig token
name = "Corp GitLab"                # valfritt visningsnamn
account = "me@example.com"          # valfritt, se nedan
enabled = true                      # false: ignoreras vid matchning mot värd
```

En egen server kan köras över vanlig http: `url = "http://localhost:3000"` behålls
som du skrev den (schemat och porten följer med i varje anrop, och en remote på den värden
matchar profilen). En token som skickas över vanlig http går okrypterad, så använd
bara http i ett lokalt eller betrott nätverk.

`kind` accepterar också `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` och `gerrit`
(Gitea och Forgejo delar en klient; en Forgejo-profil har `https://codeberg.org` som standard). Jira,
Trello, Linear, YouTrack och Redmine är bara ärendehanterare; Gerrit är bara granskning (dess ändringar är
pull requests, det har inga ärenden). Bitbucket Cloud har ingen ärendehanterare.

`account` är den icke-hemliga identiteten bredvid token, tom och utelämnad för de
flesta slag: Atlassian-kontots e-post för `jira_cloud` och `bitbucket` (ett tomt
Bitbucket-konto betyder en arbetsyte- eller repositoryåtkomsttoken, skickad som
Bearer), API-nyckeln för `trello`, användarnamnet för `gerrit` (token är dess HTTP-
lösenord, skickat som HTTP basic). Själva token förblir den enda hemligheten. För
`azure_devops` är `url` `https://dev.azure.com/<organization>`; en
`https://<organization>.visualstudio.com`-URL läses som samma organisation. För
`azure_devops_server` är det samlingsroten, till exempel
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (det anslutna kontot) och `ssh` (profilens nyckelval) skrivs åt dig. Token
kommer från `GITPOULPI_TOKEN_<ID>` (id versaliserat, icke-alfanumeriska tecken som
`_`), annars den lagrade token, annars din credential helper för den värden när bara
en profil använder den (bara GitHub- och GitLab-profiler: de andra slagen läser aldrig
credential helpern). Detaljer: [Värdtjänster och
ärendehantering](hosting-integration.md). Den gamla tabellen `[[hosting]]` *används
inte*.

För `local_markdown` (en mapp med Markdown-anteckningar som ärendekälla) är `url`
mappen, relativ till varje repository eller absolut, och det finns ingen token. Dess
valfria tabell `[integrations.local]` anger `statuses` (tavlans kolumnordning,
standard `todo`, `doing`, `done`), `done_status` (standard `done`),
`reference_prefix` (`LOC` visar `LOC-12`) och `me` (vem ”tilldelade mig” betyder).
Se [Lokala ärenden och Obsidian](local-issues.md).

### `git_https` (använd det här kontot för git över HTTPS)

Valfri nyckel i en kodvärdsprofil, `false` (och utelämnad) som standard:

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull och push av https://-remotes på gitlab.example.com loggar in med den här token
```

På: varje repository med en `https://`-remote på profilens värd använder profilens
token för git i stället för credential helpern i systemet (inget fönster från Git
Credential Manager). Företräde, högst först: repositoryts egen `repo-auth`
HTTPS-inställning, sedan den här standarden, sedan systemets helpers.
`gitpoulpi repo-auth show` anger den gällande källan (`https_source`: `repository`,
`integration_default` eller `system`, och `https_source_text`, till exempel
`integration default: gitlab`). Samma nekanden som för ett uttryckligt
`repo-auth set --https integration:<id>` gäller: token skickas bara till profilens
egen värd, bara över `https`, och en profil som är avstängd, inte betrodd eller utan
token nekar överföringen i stället för att falla tillbaka på datorns egna
inloggningsuppgifter. Ett repository vars remotes är ssh, på en annan värd eller på
vanlig `http` påverkas inte. Bara en profil per värd kan ha det på: att slå på det
för en andra nekas (en handredigerad fil med två läses som den första i filordning,
och `repo-auth show` varnar). Ställ in det med
`gitpoulpi hosting integrations git-https <id> --enabled on|off` eller i
Inställningar > Integrationer (kryssrutan på en ansluten profil). Ett repository som
också har remotes på en annan värd bör behålla en uttrycklig `repo-auth`-inställning:
under standarden får den andra värden ingen inloggningsuppgift från den här profilen
och ingen fråga.

### `[integrations.radar]` (kontoövergripande listor)

Valfri tabell i en kodvärdsprofil (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; inte Bitbucket Cloud). Saknad
betyder att varje nyckel är av. Skrivs av `gitpoulpi hosting integrations radar`; läses av
`gitpoulpi hosting radar` och Radar, och redigeras i Inställningar > Integrationer (Radar-blocket för en ansluten profil).

```toml
[integrations.radar]
review_requests = true    # begäranden som väntar på min granskning, alla repositories
open_requests = false     # alla öppna begäranden i mina namnrymder
include_drafts = false    # behåll utkast till begäranden i de här listorna
assigned_issues = true    # öppna ärenden tilldelade mig, alla repositories
namespaces = ["acme", "orbit/products"]  # en post per rad i Inställningar; tomt = ingen gräns
namespaces_regex = false  # true: varje post är ett reguljärt uttryck över hela repositorysökvägen
review_mode = "ask"       # ask | clone | api
```

| Nyckel | Standard | Betydelse |
|---|---|---|
| `review_requests` | `false` | Öppna begäranden som ber om din granskning, oavsett om repositoryt är klonat |
| `open_requests` | `false` | Alla öppna begäranden i din egen namnrymd och i varje organisation eller grupp du tillhör (eller i `namespaces`), aldrig "allt token ser" |
| `include_drafts` | `false` | Utkast till begäranden lämnas utanför de här listorna om inte detta är på |
| `assigned_issues` | `false` | Öppna ärenden tilldelade dig, alla repositories |
| `namespaces` | `[]` | Vilka repositories varje lista behåller (granskningsbegäranden, tilldelade ärenden, öppna begäranden); tomt betyder ingen gräns, och `open_requests` söker då i din egen namnrymd plus varje medlemskap (GitHub: högst 12 genomsöks, GitLab: 10 grupper och 10 ägda projekt, Gitea, Forgejo och Gerrit: 10). En post matchar ett repositorys fulla sökväg (`group/sub/project`, Azure DevOps `Project/repo`, Bitbucket Data Center `KEY/repo`) när den är lika med den eller är ett sökvägsprefix som slutar vid ett `/`: `orbit` behåller `orbit/products/x`, inte `orbitx/y`; skiftläge ignoreras. Inställningar visar en post per rad; en äldre fil kan innehålla en kommaseparerad sträng (`"orbit, formation"`), som fortfarande läses in och sparas tillbaka som en lista |
| `namespaces_regex` | `false` | Läs varje post i `namespaces` som ett reguljärt uttryck som matchas mot hela repositorysökvägen, som du skriver den (så `^orbit/(products\|infra)/` förankras i början; utan `^` eller `$` matchar det var som helst i sökvägen; lägg till `(?i)` för att ignorera skiftläge). `open_requests` söker då i dina medlemskap och uttrycken filtrerar raderna. Ett ogiltigt uttryck visas under fältet i Inställningar och sparas inte; i en handredigerad fil lämnar det listorna tomma med en notering |
| `review_mode` | `"ask"` | Vad granskning av en begäran vars repository inte är klonat gör: `ask`, `clone` (klona det, granska sedan) eller `api` (granska via värdens API) |

Svaren cachas per profil i `radar-account.json` bredvid
`config.toml` i fem minuter; filen är en cache och kan tas bort utan risk.

### Förtroendearkivet (finns inte i `config.toml`)

Vad varje integration och AI-profil med API-nyckel betroddes för (dess adress,
konto-id, en fäst certifikatsnyckel, om vanlig http tilläts) ligger i
`trust.toml` i den privata datamappen som bara användaren kan läsa (`<data>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` i Windows, `~/.local/share/gitpoulpi/private/`
i Linux). Den är med flit inte en del av `config.toml`: den som kan redigera
konfigurationen får inte kunna vidga förtroendet genom att redigera den. Ändra den med
`gitpoulpi hosting integrations trust` och `gitpoulpi ai trust` (se
[säkerhetskontrollen](hosting-integration.md#säkerhetskontrollen)); filen skrivs
om av GitPoulpi, inte för hand.

## `[mcp]` (vad AI-agenter får göra)

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `mcp.allow_mutations` | `false` | Av: MCP-verktyg som ändrar något vägras; läsningar, `ui_*` och förslag fortsätter fungera. `true` låter agenter ändra repositoryt. |
| `mcp.mutation_allowlist` | `[]` | Icke-tom: bara dessa verktygsnamn får ändra saker (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: vägra de `ui_*`-verktyg som flyttar ditt fönster (inte `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (fönstret visar ett chip som du bekräftar), `auto` (tillämpas om du inte är upptagen), `off`. `--ui-control` på serverkommandot åsidosätter det per agent. Gäller också `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Tillåt `ui_propose_*` / `gitpoulpi ui propose`: förifyllda dialoger som du bekräftar själv. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (och dess alias `gitpoulpi-mcp`) vägrar starta, med ett meddelande som namnger den här nyckeln. Inställningar > Agenter & MCP > *MCP-server*. Läses när en agent startar servern. |
| `mcp.bind` | `"127.0.0.1:8808"` | Adressen `--http` lyssnar på när du inte anger någon (`--http ADDR` / `--bind` vinner). Bara loopback om inte `--allow-remote`. Tomt eller det gamla `"stdio"` betyder standardadressen. Inställningar > Agenter & MCP > *MCP-serverns port* ändrar porten och behåller värden. |
| `mcp.allow_history_purge` | `false` | Bara i `config.toml` (ingen rad i Inställningar). `true` listar verktyget `rewrite_purge` för agenter (det kräver fortfarande `allow_mutations`). Av ser en agent inte verktyget alls: en rensning raderar den gamla historiken från en historikomskrivning, ångra-posten för den och dess reflogs för gott. CLI:t och TUI:t styrs inte av den. |
| `mcp.http_auth` | `true` | `--http` svarar bara på en begäran med `Authorization: Bearer <token>` (token från `gitpoulpi mcp token`). `false` tar bort kontrollen; servern varnar då på stderr, och `--allow-remote` nekas. Inställningar > Agenter & MCP > *HTTP-autentisering*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (ett certifikat som skapas en gång under den privata datamappen, med sitt SHA-256-fingeravtryck utskrivet vid start) eller `files` (`tls_cert` och `tls_key`). Med TLS på avslutar servern TLS själv och ingen vanlig lyssnare finns. Inställningar > Agenter & MCP > *TLS*. |
| `mcp.tls_cert` | `""` | PEM-certifikatkedja som används med `tls = "files"`. |
| `mcp.tls_key` | `""` | Privat PEM-nyckel som används med `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Du uppger att en tunnel eller omvänd proxy framför endpointen står för krypteringen. Det kan inte kontrolleras inifrån servern, så `--allow-remote` utan TLS kräver att det är satt. Sträckan mellan proxyn och servern är klartext i det nätverket. Inställningar > Agenter & MCP > *Bakom en tunnel eller omvänd proxy*. |
| `mcp.allow_sensitive_staging` | `false` | Bara i `config.toml`. Av: MCP:s stage-verktyg erbjuder inte `allow_sensitive`, och en stage som skulle lägga till en flaggad fil (se `[privacy]`) nekas med ett meddelande som säger åt agenten att fråga dig. På: en agent får skicka `allow_sensitive`. CLI:t och TUI:t styrs inte av den: de frågar dig. |

`allow_mutations`, `mutation_allowlist` och `allow_ui` styr bara MCP-servern; CLI:t är
ditt eget skal och styrs inte av dem. Se [MCP och
agenter](mcp-and-agents.md#behörigheter).

## `[ai]` (inbyggd AI, av som standard)

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `ai.enabled` | `false` | Strömbrytaren. Av, visas ingen AI någonstans och ingenting skickas. |
| `ai.default_profile` | `"default"` | Id för profilen som åtgärder använder när de inte namnger någon. |
| `ai.global_instructions` | `""` | Text som läggs till i varje åtgärds prompt. Får använda `${repo}`, `${uilang}`, ... (se [AI > Promptvariabler](ai.md#promptvariabler)); detsamma gäller instruktionerna per åtgärd och per repository. |
| `ai.actions.<action>.profile` | `""` | Profil för en åtgärd; tomt = standardprofilen. Åtgärder: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. En arbetsyta (`workspaces.toml`, `[workspace.ai_instructions]` och `[workspace.ai_overrides.<action>]`) och ett repository kan lägga till i eller ersätta de här instruktionerna: se [AI](ai.md#instruktioner). |
| `ai.actions.<action>.instructions` | `""` | Text som läggs till bara för den åtgärden. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` eller `no`: om den lokala agenten för ett kodgranskningsutkast arbetar inuti repositoryt för den körningen, vilket åsidosätter AI-profilens `workdir`. Ett repository kan ange sitt eget (`gitpoulpi ai review-context --repo`). Se [AI > Granskningskontext](ai.md#granskningskontext). |
| `ai.review.include_claude_md` | `true` | Ge ett kodgranskningsutkast repositoryts `CLAUDE.md` (roten, läst på den gren begäran riktar sig mot; kapas vid 200 KB). |
| `ai.review.include_agents_md` | `true` | Detsamma för `AGENTS.md`. |
| `ai.review.extra_file` | `""` | En fil till för ett kodgranskningsutkast: en sökväg relativt repositoryts rot, en absolut sökväg eller en länk till en fil hos en kodvärd (läst via den matchande integrationsprofilen, annars anonymt). Alla filerna tillsammans kapas vid 200 KB. |
| `ai.privacy.redact_secrets` | `true` | Ersätt varje hemlighet som skannern känner igen i en begäran (en token, ett block med en privat nyckel, ett lösenord i en URL, ett `password = ...`-värde som ser slumpmässigt ut) med `[REDACTED:<rule>]` innan den lämnar datorn. Inställningar > AI visar en röd varning medan den är av. |
| `ai.privacy.exclude_sensitive_files` | `true` | Utelämna diffen för varje fil som matchar `privacy.sensitive_patterns` från det som skickas. En lokal agent som arbetar i repositoryts mapp kan fortfarande läsa filer själv: se [AI > Integritet](ai.md#integritet). |
| `ai.limits.conflict_bytes` | `40000` | Flest byte som en merge-konflikt (dess base-, current- och incoming-block tillsammans) får vara när "Föreslå en lösning" skickar den. Över gränsen misslyckas inte GitPoulpi: det varnar och erbjuder *Skicka ändå* (bara den här begäran), *Öppna inställningen* och *Avbryt*; en konflikt klipps aldrig av. Gränsen är GitPoulpis eget skydd, inte modellens: höj den när din modell har utrymme. Hålls mellan 1000 och 50000000; kan ställas in i Inställningar > AI > Gränser. De andra gränserna nedan fungerar likadant och finns alla i den gruppen. |
| `ai.limits.diff_bytes` | `200000` | Flest byte av den diff som ett meddelande till en commit, en förklaring, ett stash-namn, en beskrivning av en pull request, en commit-plan eller en commit-uppdelning får bära, och av hela diffen i en kodgranskning. Över gränsen klipps ingenting av i det tysta: i TUI erbjuder *Över AI-gränsen* *Skicka allt* (bara den här begäran, ingenting klipps), *Skicka avkortat* (slutet utelämnas, som förut), *Öppna inställningen* och *Avbryt*; CLI och MCP trunkerar och rapporterar det i `truncated` (`--send-all` skickar allt). Hålls mellan 1000 och 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Flest byte av en fils diff i en kodgranskning. Över gränsen: samma fråga och samma två svar; *Skicka avkortat* förkortar den filen med en synlig notering. Samma intervall. |
| `ai.limits.review_text_bytes` | `200000` | Flest byte av beskrivningen av den granskade pull requesten. Över gränsen klipper *Skicka avkortat* beskrivningen med en notering `[text cut]`. Samma intervall. |
| `ai.limits.review_threads_bytes` | `200000` | Flest byte av listan med granskningskommentarer som redan finns (ges så att modellen inte upprepar dem). Över gränsen klipper *Skicka avkortat* listan. Samma intervall. |
| `ai.limits.review_context_file_bytes` | `200000` | Flest byte av en kontextfil för projektet (`CLAUDE.md`, `AGENTS.md`, den extra filen) som ges till en kodgranskning. Över gränsen förkortar *Skicka avkortat* filen med en notering. Samma intervall. |
| `ai.limits.review_context_bytes` | `200000` | Flest byte av alla kontextfiler tillsammans. Över gränsen förkortar *Skicka avkortat* filen som korsar gränsen och utelämnar de som kommer efter. Samma intervall. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Flest byte av allt som ett utkast till svar (eller ärendebeskrivning) får utöver din egen text: objektet och dess konversation. Över gränsen utelämnas de äldsta kommentarerna först och avkortningen anges i `truncated`. Samma intervall som de andra bytegränserna. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Flest byte av en repositoryfil som ges till ett utkast till svar. Används när AI:n läser repositoryt. Samma intervall. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Flest byte av repositorykartan som ges till ett utkast till svar. Används när AI:n läser repositoryt. Samma intervall. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Flest sökträffar som behålls per sökterm i ett utkast till svar. Används när AI:n läser repositoryt. Hålls mellan 1 och 200. |
| `ai.limits.hosting_reply_terms` | `8` | Flest sökterm som ett utkast till svar slår upp. Används när AI:n läser repositoryt. Hålls mellan 1 och 50. |
| `ai.limits.<limit>_enabled` | `true` | Om gränsen med samma namn gäller, en nyckel per gräns ovan (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): kryssrutan precis framför talet under Inställningar > AI > Gränser. `false` betyder ingen gräns för den indatan: den skickas hel, utan fråga, och ingenting rapporteras som avklippt (CLI och MCP inräknade). Talet ligger kvar i filen, så `true` ger tillbaka samma gräns. Saknas nyckeln gäller `true`. |
| `ai.hosting_reply.base_prompt` | `""` | Grundprompten för de två skrivåtgärderna (`hosting_reply`, `issue_body`). Tomt använder den inbyggda; text här ersätter den, och instruktionsnivåerna följer fortfarande efter. Redigeras i Inställningar > AI > Svar på en värd. |
| `ai.hosting_reply.read_repository` | `false` | Om ”Låt AI:n läsa repositoryt” börjar ikryssat. Av som standard: repositoryt läses bara när du kryssar i det för den användningen. En lokal agent eller en API-profil läser det sedan som beskrivs i [AI-kapitlet](ai.md#åtkomst-till-repositoryt). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Behåll en lokal agents session mellan två svar när dess harness stöder det. Gäller när AI:n får läsa repositoryt. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Hur länge en repositorykontext som byggts för ett svar återanvänds. Hålls mellan 1 och 1440. Gäller när AI:n får läsa repositoryt. |
| `ai.sent_preview.<action>` | `true` | En nyckel per åtgärd (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): visa ”Det som skickas” innan begäran går iväg. Dialogens ”Visa inte igen för ...” skriver `false`; Inställningar > AI > *Visa vad som skickas före...* slår på dem igen. `rewrite_script` och `rewrite_rules` godtas men har ingen verkan: dialogrutorna för historikomskrivning visar alltid sin egen ruta. `worktree_name` godtas men har inte heller någon verkan: den skickar bara det du skrev i dialogrutan Skapa worktree och de lokala grennamnen. |

Ett repositorys egen tabell `[preferences.ai_review]` (i dess `repo-state.toml`, eller posten för ett repository som inte är
klonat i `remote-reviews.toml`) tar samma nycklar, alla valfria, plus `no_extra_file = true`: ingen extra fil för
det repositoryt, oavsett vad `ai.review.extra_file` säger. En osatt nyckel, ett osatt `extra_file` och ett saknat
`no_extra_file` ärver det globala värdet; att sätta `extra_file` till en fil rensar omkopplaren och tvärtom.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # tomt = slagets standard
base_url = ""           # tomt = slagets standard (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # var API-nyckeln lagras; aldrig nyckeln
command = ""            # bara local_agent: det exakta programmet ("claude", ett alias, ett omslag, en sökväg)
harness = ""            # bara local_agent: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; tomt = härleds från `command`
args = []               # bara local_agent, t.ex. ["-p", "--model", "haiku"]
run_mode = "headless"   # bara local_agent: headless (standard) | terminal (agentens interaktiva skärm i en virtuell terminal)
terminal_args = []      # bara local_agent: argumenten för terminalläget (args behåller headless-uppsättningen)
workdir = "default"     # bara local_agent: default | dedicated | repository (default = dedikerad mapp i terminalläge, GitPoulpis mapp i headless-läge)
timeout_secs = 0        # bara local_agent: sekunder innan agenten stoppas; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # bara local_agent, valfritt: variabler som sätts bara för den processen
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = en av GitPoulpis egna variabler
```

`harness` väljer de förslag Inställningar > AI erbjuder (headless-argument,
alternativ, modellflagga och -lista, miljövariabler) oberoende av `command`; båda
nycklarna utelämnas från filen när de är tomma. Miljövärden loggas aldrig och döljs i
Inställningar när de ser ut som hemligheter.

Inställningar > AI erbjuder förinställningar för `harness`/`command`/`args`/`env` (de
vanliga agent-CLI:erna, med sina headless-flaggor, modellflagga och användbara
miljövariabler) och för `kind`/`base_url`/`model` (de hostade och lokala
HTTP-leverantörerna); se [AI > Konfigurera](ai.md#konfigurera-ai).

En profil med namnet *Default* skapas när det inte finns någon. Gamla
`[[ai.presets]]`- / `[ai.defaults]`-filer migreras vid inläsning och behålls i
`[[ai.legacy_presets]]`. Allt annat: [AI-hjälp](ai.md).

## `[repos]`, `[session]`

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `repos.clone_root` | `""` | Var Clone-dialogen börjar; tomt = `%USERPROFILE%\source\repos` eller `~/src`. |
| `repos.clone_start_source` | `"last"` | Källan som Klona-dialogen öppnas på: `last` (standard, eller tomt) = den som visades när dialogen stängdes sist, `url` = alltid Klona med URL, eller ett integrationsprofil-id (`id` i dess `[[integrations]]`-post). En profil som är borta, inaktiverad eller inte ansluten ersätts av Klona med URL. Den senaste källan i sig är tillstånd som sparas i `clone-source.toml` i konfigurationsmappen, inte här. |
| `repos.browse_root` | `""` | Var Bläddra öppnas; tomt = senast valda mapp, sedan hemmappen. |
| `repos.show_hidden` | `false` | Mappväljaren visar dolda mappar (`Alt+H` växlar och sparar det). |
| `repos.show_siblings` | `false` | Mappväljarens vänstra träd listar också de andra mapparna på varje öppen nivå, som en riktig hierarki (`Alt+S` växlar och sparar det). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Var GitPoulpi lagrar det den kommer ihåg om ett repository (reffilter, hopfällningsläge, den personliga arbetsflödesåsidosättningen, hostingcachen): `in_git_dir` = `<git-katalog>/gitpoulpi` (delas av alla worktrees, syns aldrig i `git status`), `in_worktree` = `<repo>/.gitpoulpi` (den enda platsen där ett team kan checka in `workflow.toml`), `user_data` = `<operativsystemets datamapp>/repos/<namn>-<id>` (`%APPDATA%\GitPoulpi\data` i Windows, `$XDG_DATA_HOME/gitpoulpi` i Linux, `~/Library/Application Support/GitPoulpi` i macOS). Det gamla värdet `".gitpoulpi"` betyder fortfarande `in_worktree`. Att ändra det flyttar inget tillbaka: data som hittas i en äldre `<repo>/.gitpoulpi` flyttas till den valda platsen första gången de behövs. |

## `[log]` (programloggen)

Det som fliken Program i aktivitetsloggen visar och som ”Kopiera diagnostik” citerar. Detaljer: [När något misslyckas](troubleshooting.md#när-något-misslyckas).

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `log.level` | `"info"` | Den mest utförliga raden som spelas in: `error`, `warn`, `info`, `debug` eller `trace`. Nivårutan i aktivitetsloggen ändrar den (och sparar den här). |
| `log.retention_days` | `7` | Dagar som loggfiler sparas, dagens inräknad: 1 till 3650, tio år (ett större eller mindre värde justeras). Alltid ett antal dagar, oavsett vilken enhet Inställningar visar det i. Äldre filer tas bort när GitPoulpi startar. En dags fil begränsas också av `log.max_file_mb`, så i värsta fall blir det ungefär `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | Enheten som Inställningar visar `log.retention_days` i: `days`, `weeks`, `months`, `years` eller `auto`. Bara visning, den ändrar aldrig hur länge filer sparas. En vecka är 7 dagar, en månad är 30 dagar (inte en kalendermånad, så samma antal dagar oavsett när den tillämpas) och ett år är 365 dagar. `auto`, och en konfiguration som skrevs innan nyckeln fanns, väljer den största enhet som delar dagarna jämnt (14 dagar visas som ”2 veckor”, 45 dagar som ”45 dagar”). En enhet som inte delar dagarna (`retention_days = 10` med `weeks`) ignoreras och dagarna visas. Inställningar skriver båda nycklarna; en äldre GitPoulpi ignorerar enheten och läser fortfarande dagarna. |
| `log.max_file_mb` | `5` | En dags fil roteras till en `.old`-säkerhetskopia vid den här storleken, så en dag tar aldrig mer än det dubbla. |
| `log.max_file_unit` | `"auto"` | Enheten som Inställningar visar storleken i: `mib`, `gib` (1024 MiB) eller `auto`. Bara visning: storleken är alltid `max_file_mb` MiB, 1 till 1024. |
| `log.timings` | `true` | Fliken Git-åtgärder i aktivitetsloggen visar hur lång tid varje åtgärd tog (`Push - 123 ms`: öppna ett repository, uppdatera, fetch, pull, push, commit, checkout, merge, rebase, stash, klona). Tiderna mäts av fönstret, från begäran till daemonens svar, och inkluderar alltså IPC-vägen fram och tillbaka. Av döljer tiderna och posterna för lyckade åtgärder. Misslyckanden listas alltid. |
| `log.extended` | `false` | ”Utökad loggning”: fliken Git-åtgärder listar också bakgrundsåtgärderna (den periodiska uppdateringen som läser av status, auto-fetch) med deras tider. De skrivs alltid till programloggen på nivån `debug`. |
| `log.use_mailmap` | `true` | Visa varje författare med de namn som repositoryts `.mailmap` (och `mailmap.file`) anger, i Log, blame och filhistorik: daemonen frågar git efter `%aN`/`%aE` (systembackenden) eller tillämpar samma filer själv (libgit2-backenden), så svaret blir detsamma. De lagrade commits ändras inte och ingenting skrivs om. Att söka i Log efter författare matchar namnen som de visas. Gäller direkt; Log läser om inom sin 2 s-avfrågning. |
| `log.git_timings` | `false` | ”Visa git-tider i aktivitetsloggen”: varje git-anrop från fönstret listas med den backend som körde det (`git2`: libgit2, med systemets git bakom för det som libgit2 inte gör; `system`: systemets git; `wsl`: git i WSL), varje git-process med den git som körde den (`system git` eller `wsl`), sina argument och sin tid, tiden i processen, den åtgärd den hör till och vägen fram och tillbaka. Varje anrop är en rad i programloggen (fliken Program i aktivitetsloggen); fliken Git-åtgärder får en post per åtgärd (dess anrop) och en per uppdatering efter en åtgärd (tiden från åtgärdens svar till omritningen, uppdelad på väntan, läsningar och ritning, sedan varje läsning). En process tid räknas fram till starten av nästa, så den inkluderar läsningen av dess utdata. Gäller direkt. |
| `log.commit_count` | `"system-git"` | Hur statusradens `inlästa / totalt` får fram totalen. `"system-git"` kör `git rev-list --count` (en process, snabbast på en vanlig dator: git läser commit-graph-filen). `"libgit2"` räknar i processen med en libgit2-revwalk och startar ingenting: välj det där det går långsamt att starta en process; med 50 000 commits tar det ungefär 200 ms i bakgrunden i stället för 12 ms, men ingen process startas. `"off"` räknar aldrig: statusraden visar bara de inlästa commits. Gäller direkt. Ett räkneanrop filtrerat på en sökväg använder alltid systemets git. |

Filerna heter `gitpoulpi-YYYY-MM-DD.log` och ligger i operativsystemets tillståndsmapp (`~/.local/state/gitpoulpi/logs` på Linux; `<cache>\logs` på Windows och macOS; `<config>/cache/logs` med `GITPOULPI_CONFIG_DIR`). Token, lösenord och `Authorization`-huvuden maskeras innan något skrivs.

## `[search]` (arbetsytesökningen)

Vad `gitpoulpi search` (och dess MCP-verktyg) söker igenom. Detaljer: [Arbetsytor och sökning i CLI:n](cli-reference.md#arbetsytor-och-sökning).

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `search.commit_limit` | `200000` | Commits (nyast först, över varje gren, remote-gren och tagg) vars meddelanden sökindexet håller i minnet per repository, ungefär 100 byte plus meddelandet var. En längre historik kapas där och svaret anger `partial`. `0` stänger av commitsökning (grenar, taggar, stashar och worktrees söks fortfarande). Läses live: nästa sökning följer en ändring. |

## `[rewrite]` (historikomskrivning)

Det som `gitpoulpi rewrite` och omskrivningsvyn skyddar. Detaljer: [Skriva om historiken](history-rewrite.md).

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Grenar (namn, eller mönster där `*` matchar valfri text) som en omskrivning lämnar ifred när de redan är pushade, om inte körningen listar dem (`--include-protected BRANCH`; `--include-all-protected` för pushen; rutan per gren i omskrivningsvyn). Läggs till de baser som ett repositorys `workflow.toml` markerar som `protected`. Pushen av en omskrivning hoppar över dem på samma sätt. Det här är GitPoulpis eget skydd: värdens grenskydd avgör fortfarande om force pushen godtas. Läses direkt: nästa förhandsgranskning följer en ändring. |
| `rewrite.external_scripts` | `["shell"]` | Vilka externa skriptspråk skriptregeln får använda: valfria av `"shell"` (bash eller sh; pwsh eller powershell för PowerShell-skript), `"python"`, `"lua"` (ett installerat Lua; det inbyggda Lua är alltid på och behöver ingen post). **Ett externt skript körs utan sandlåda: det körs med dina rättigheter.** Ett språk som inte finns i listan är nedtonat i omskrivningsvyn och vägras (`scripts_disabled`) av CLI, MCP och daemonen. Även när det listas körs ett externt skript som kommer från repositoryt eller ett delat recept först efter att du litat på det (`gitpoulpi rewrite script trust FILE`, eller frågan i omskrivningsvyn); förtroendet knyts till skriptets innehållshash, så ett ändrat skript frågar igen. Slå på Python genom att redigera `config.toml` (en lista kan inte sättas med `config set`): `[rewrite]` och sedan `external_scripts = ["shell", "python"]`. Läses direkt. |
| `rewrite.script_timeout_ms` | `5000` | Hur lång tid ett externt skript får på sig att svara för en commit. Vid en timeout dödas hela processträdet och omskrivningen misslyckas (`script_failed`, med commiten angiven); ingenting har flyttats. `0` läses som standardvärdet. Läses direkt. |
| `rewrite.script_timeout_unit` | `"auto"` | Enheten som Inställningar visar tidsgränsen i: `milliseconds`, `seconds` eller `auto`. Bara visning: gränsen är alltid `script_timeout_ms` millisekunder. Inställningar accepterar 1 till 600000 (tio minuter); `0` läses fortfarande som standardvärdet. Läses direkt. |
| `rewrite.script_total_timeout_s` | `3600` | Hur lång tid ett pass av ett externt skript får ta totalt. `0` läses som standardvärdet. Läses direkt. |
| `rewrite.script_total_timeout_unit` | `"auto"` | Enheten som Inställningar visar tidsgränsen i: `seconds`, `minutes`, `hours` eller `auto`. Bara visning: gränsen är alltid `script_total_timeout_s` sekunder. Inställningar accepterar 1 till 86400 (ett dygn); `0` läses fortfarande som standardvärdet. Läses direkt. |

## `[updates]` (söka efter en nyare release)

Vad versionschipet i titelraden gör med nyare releaser. Detaljer: [Uppdateringar](updates.md).

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` frågar GitHub en gång per dygn, i bakgrunden, om det finns en nyare release och gör versionschipet till `vX.Y.Z tillgänglig`. `"auto"` laddar också ned och förbereder uppdateringen själv när det här bygget kom från ett releasearkiv (det frågar fortfarande innan det startar om); för alla andra bygge beter det sig som `"notify"`. `"off"` gör aldrig någon förfrågan. Gäller direkt. |
| `updates.channel` | `"stable"` | `"stable"` beaktar bara fullständiga releaser; `"prerelease"` erbjuder också release candidates (`-rc.1`). Gäller direkt. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | `ägare/namn` på github.com vars releaser kontrolleras. Så länge det repositoryt är privat svarar GitHub 404 om inte en token är lagrad för github.com (Inställningar > Integrationer); utan en misslyckas kontrollen tyst och skriver en rad i programloggen. |

En administratör kan ange `mode`, `channel` (som `release_channel`) och `repo`, plus några fler uppdateringsalternativ, i en policyfil för hela datorn eller i Windows-registret. En nyckel som policyn sätter vinner över `config.toml` och visas i Inställningar som **Inställt av din administratör**. `mode` i policyn är ett tak: du kan välja ett lägre värde, aldrig ett högre. Se [Företagsdistribution](enterprise-distribution.md#policyfilen-och-registret).

## `[privacy]` (känsliga filer)

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Sökvägsmönster i gitignore-stil. Ett mönster utan `/` matchar filnamnet på vilket djup som helst, ett med `/` hela sökvägen (ett inledande `/` förankrar det i roten); `*` och `?` stannar inom en mapp, `**` korsar mappar; ett `!` tillåter på nytt det ett tidigare mönster matchade och sista träffen gäller; skiftläge ignoreras. Används av stagingskyddet och av `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Att stagea en fil som matchar ett mönster, eller vars innehåll har en igenkänd hemlighet, frågar först (TUI), nekas om inte `--allow-sensitive` anges (CLI) eller om inte `mcp.allow_sensitive_staging` låter agenten skicka `allow_sensitive` (MCP). Textfiler upp till 1 MiB var och 32 MiB totalt läses; binärfiler matchas bara på namn. Se [Stage och commit](staging-and-committing.md#känsliga-filer). |

## `[conflict_prevention]` (listor över basgrenar)

Vilka grenar proaktiv konfliktdetektering får ta som bas för den aktuella grenen är en lista med mönster (se [Lösa merge-konflikter](merge-conflicts.md#konfliktförebyggande)). Listor kan ha namn och delas; Inställningar > Konfliktförebyggande redigerar dem.

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `conflict_prevention.default_list` | `""` | Namnet på listan som ett repository använder när det saknar en egen. Tomt, eller ett namn som ingen lista har, betyder den inbyggda `**` (varje gren). Läses in igen vid varje kontroll, så en ändring gäller öppna repositories utan omstart. |
| `conflict_prevention.lists` | ingen | De namngivna listorna, en tabell var: `[conflict_prevention.lists.release]` med `patterns = ["origin/release/**", "!origin/release/old"]`. Tom `patterns` tillåter varje gren. Att redigera en lista gäller varje repository som följer den. |

Vilken lista ett repository följer finns i dess `repo-state.toml` (nedan). Företräde: repositoryts egna mönster, sedan den namngivna lista det följer, sedan `default_list`, sedan `**`.

## `[installation]` (en post per GitPoulpi på den här datorn)

Flera installationer kan dela en `config.toml` (ett paket, en dev-utcheckning, ett cargo-bygge, ett uppackat arkiv). Varje installation identifieras av sin mapp (ett hexadecimalt id på 16 siffror) och har sitt eget utseende och sina egna namn i `[installation.settings.<id>]`, så en installations färg eller alias ändrar aldrig en annans. Ingen är den primära installationen förrän du väljer en; den primära äger de vanliga startarnamnen `GitPoulpi` och de delade nycklarna `ui.logo_color`, `ui.command_alias` och `ui.command_alias_add`, som äldre byggen läser. Skrivs av GitPoulpi själv (och `set_installation_in_file`), inte av `config set`.

| Nyckel | Standard | Värden och effekt |
|---|---|---|
| `installation.primary` | saknas | Id:t för den primära installationen. Saknas: ingen. |
| `installation.settings.<id>` | ingen | En tabell per installation: `path` (dess mapp, uppdateras när den flyttas), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (upplysande), `name` (startarnamnet, `GitPoulpi (<label>)`, fryst vid första körningen), `desktop_name` (skrivbordsprogrammets startarnamn; tomt: `GitPoulpi Desktop`, numrerat `GitPoulpi Desktop 2` när en annan installation redan har det, beräknas och sparas aldrig), `name_with_version` (av som standard; på lägger till `<major>.<minor>` i namnet, `GitPoulpi Desktop 1.5` för skrivbordsprogrammet), `logo_color` (färgen på terminalgränssnittets bläckfisk), `desktop_logo_color` (färgen på skrivbordsprogrammets bläckfisk, vald i dess Om-fönster eller inställningar; tomt: den bär `logo_color` tills terminalfärgen ändras första gången och behåller sedan sin egen: ett val i det ena programmet färgar aldrig om det andra), `command_alias`, `command_alias_add`, `folder_menu_submenu` (tomt: filhanterarposten ligger i roten), `env` (tomt: det egna id:t; installationer med samma namn delar bakgrundsprocesser, sessioner och ångrahistorik), `mcp_bind` (tomt: `mcp.bind`). Ett tomt värde faller tillbaka på `ui.*` för den primära, annars på standarden för sorten (en dev-utcheckning bär `sun`). |

## `[[sequences]]`

Namngivna åtgärdssekvenser: en lista med palettkommandon som körs efter varandra
(till exempel Backup: stage allt, skriv meddelandet med AI, commit, push). En
tabell per sekvens, dess steg som `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # sluggen: dess nyckel i [keybindings.sequence] och dess namn i CLI
name = "Backup"                  # din text, översätts aldrig
description = "Stage, commit with an AI message, push"   # valfri
scope = "installation"           # installation (standard) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # installationens id; sätts med scope = "installation"

[[sequences.steps]]
run = "stage_all"                # ett palettkommandos id

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # en mall: ${branch} ${date} (åååå-mm-dd) ${time} (tt-mm) ${n} (första lediga numret)
open_tab = true
```

| Nyckel | Betydelse |
|---|---|
| `scope` | `installation`: bara installationen vars id är `owner` ser den. `machine`: varje installation som delar den här `config.toml`. `repo`: lagras i repositoryt i `.gitpoulpi/sequences.toml` (samma `[[sequences]]`-form), syns bara där, och först efter att du litat på den filen, eftersom en incheckad fil är någon annans kommandon. |
| `steps[].run` | Ett palettkommandos id, det snake-case-skrivna namnet som visas i `[keybindings.palette]`. Bara en fast tillåtelselista godtas: stage, commit, stash push, ny gren / tag, fetch, pull, push (och varianterna push till alla, pull alla, push av tags), AI-meddelande- och commit-composer-kommandona, skapa worktree, öppna en flik eller terminal, och force push med lease. Destruktiva kommandon (förkasta, reset, borttagningar, ta bort worktree, stash drop, historikomskrivning, avsluta, Inställningar) och andra sekvenser kan inte vara steg. Ett steg som den här versionen inte känner till behålls i filen och rapporteras. |
| `steps[].pause` | `default`: steget stannar på sin vanliga dialog när det behöver inmatning. `always`: stanna före det och fråga om det ska fortsätta. `never`: stanna aldrig; steget behöver då de alternativ dess dialog skulle ha frågat efter (ett `name` för en ny gren eller worktree). Force push med lease kan inte vara `never`. |
| `steps[].options` | Svar per steg: `name` (ny gren, tag, worktree), `branch` (worktree från en vald gren), `open_tab` (öppna den nya worktreen i en flik), `message` (commit), `label` (Öppna i-post), `profile` (agentprofil). |
| högst 32 steg | En sekvens har mellan 1 och 32 steg. |

Okända nycklar på en sekvens eller ett steg behålls när GitPoulpi skriver om
filen. Dubblett-id:n bland de sekvenser du kan se rapporteras. Bind en med
`[keybindings.sequence] <id> = "<chord>"`, till exempel
`backup = "Ctrl+G b"`.
