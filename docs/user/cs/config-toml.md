[English](../config-toml.md) · **Čeština** · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# Referenční příručka `config.toml`

Každý klíč souboru `config.toml`, jeho výchozí hodnota a co dělá: nastavení společná všem způsobům používání GitPoulpi. Kde soubor je a jak se volí hodnota: [Referenční příručka konfigurace](config-reference.md). Nastavení rozhraní terminálového UI jsou v [`tui.toml`](tui-toml.md).

V tabulkách **Restart** znamená, že se hodnota čte při spuštění; vše ostatní se
projeví okamžitě (nebo při dalším obnovení, fetch či zavření Nastavení).

## `[general]`

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `general.default_backend` | `"git2"` | Starší zápis hlavního backendu gitu: `git2` nebo `system`. Čte se dál, když `git_backend.main` není nastaveno (a jeho proměnná nebo `--backend` mají stále přednost před `git_backend.main` v souboru). Nastavení zapisuje `git_backend.main` a tento klíč odstraní. Viz [`[git_backend]`](#git_backend-která-implementace-dělá-práci-gitu). |
| `general.auto_stash` | `"ask"` | Když místní změny blokují checkout (i nové větve), pull, merge, rebase, cherry-pick, revert nebo pop/apply stashe: `ask` (dialog v TUI; CLI a MCP selžou a uvedou `--autostash`), `always` (stash, provedení, pop) nebo `never` (odmítnutí). Viz [Auto-stash](log-and-history.md#auto-stash). |
| `general.include_untracked_in_autostash` | `false` | Auto-stash bere i nesledované soubory. |
| `general.initial_commits_in_graph` | `5000` | Commity, které Log načte jako první (alespoň 500). Vyšší hodnota stojí paměť a čas vykreslování u obřích repozitářů. |
| `general.lazy_load_commits_in_graph` | `true` | Načítá starší commity při posunu ke konci. Vypnuto: Log končí u počátečního počtu. |
| `general.commits_per_lazy_page` | `1000` | Commitů na jednu stránku načtenou na pozadí (alespoň 50). |
| `general.max_commits_in_graph` | `100000` | Kde líné načítání končí (přibližně 300 bajtů na commit); `0` = bez omezení. |
| `general.auto_fetch_interval_minutes` | `5` | Fetch všech remote na pozadí každých N minut, 0 až 60; `0` = vypnuto. **Restart.** |
| `general.auto_fetch_interval_unit` | `"auto"` | Jednotka, v níž Nastavení ukazuje interval: `minutes`, `hours` nebo `auto`. Jen zobrazení: interval je vždy `auto_fetch_interval_minutes` minut. `auto` (a konfigurace bez tohoto klíče) vybere největší jednotku, která minuty dělí beze zbytku (60 se čte „1 hodina“, 45 „45 minut“); jednotka, která nesedí, se ignoruje. Nastavení zapisuje oba klíče; starší GitPoulpi jednotku ignoruje a minuty čte dál. |
| `general.fetch_on_tab_open` | `true` | Fetch všech remote při otevření karty (přeskočí se, pokud GitPoulpi tento repozitář načetl před méně než 60 s). |
| `general.post_quantum_tls` | `true` | Nabízí hybridní postkvantovou výměnu klíčů X25519MLKEM768 v zabezpečených spojeních samotného GitPoulpi: hostingy a issue trackery, poskytovatelé AI, avatary, písma a stahování aktualizací. Ve výchozím stavu zapnuto. Vypněte, pokud proxy nebo starý server spojení odmítá. Provoz samotného gitu (včetně SSH) se netýká. Změna platí od dalšího spojení. Krok aktualizace běžící s právy správce tento soubor nečte a hybridní skupinu nabízí vždy. |
| `general.auto_prune` | `true` | Fetch také odstraní remote-tracking větve, které zmizely. Nelze vrátit zpět: odstraněný ref se vrátí při příštím fetch, pokud se větev znovu objeví. Hodnota `false` je ponechá. |
| `general.auto_prune_tags` | `false` | Fetch také smaže lokální tagy, které remote smazal (jen tagy, které na něm byly; tag, který jste nikdy neodeslali, zůstane). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Obnovení seznamů pull requestů / issues a čipu na panelu nástrojů, 0 až 120; `0` = jen na požádání a při událostech. |
| `general.hosting_refresh_unit` | `"auto"` | Jednotka, v níž Nastavení ukazuje obnovení: `minutes`, `hours` nebo `auto`, čte se jako `general.auto_fetch_interval_unit`. Jen zobrazení. |
| `general.hosting_post_as` | `""` | Jméno, pod kterým se zprávy odesílají hostiteli, když je token repozitáře botův (token GitHub App), např. `my-app[bot]`: zobrazuje se v každém textovém poli a slouží k rozpoznání vašich vlastních komentářů. Prázdné: zeptá se hostitele, jinak se naučí z prvního odeslání. Repozitář ho může přepsat (Nastavení, SSH a přihlášení repozitáře). |
| `general.keep_submodules_up_to_date` | `false` | Po checkoutu nebo pull spustí `git submodule update --init --recursive`, když je submodul mimo synchronizaci. Viz [Submoduly](submodules.md). |
| `general.default_branch_name` | `"main"` | První větev repozitáře vytvořeného pomocí Init; prázdné nechá rozhodnout git. Nic nepřejmenovává. |
| `general.delete_orig_files_after_merge` | `false` | Po merge, který se dokončí, smaže záložní soubory `*.orig`. |
| `general.optimistic_display` | `false` | „Zobrazovat změny refů okamžitě“: smazání, přejmenování, vytvoření nebo fast-forward větve a vytvoření, přesunutí nebo smazání tagu hned ukážou očekávaný výsledek (štítek zmizí, přesune se nebo přibude, kurzívou jako čekající), dokud nedorazí skutečné refs; neúspěšná akce se vezme zpět a stavový řádek to oznámí. Do té doby se akce na čekajícím refu odmítne s uvedením důvodu. Platí živě. |
| `general.remember_tabs` | `true` | Znovu otevře karty z poslední relace. Když je vypnuto, spuštění uvnitř repozitáře otevře jen tento repozitář a spuštění mimo repozitář otevře jen kartu Domů. **Restart.** |
| `general.radar_enabled` | `true` | [Radar](radar.md): jeho karta, příkazy palety, `Alt+R` a načítání na pozadí. Vypnuto skryje všechno a nic se pro něj nenačítá. Platí okamžitě; v sestavení bez funkce `radar` se nezobrazuje. |
| `general.startup_tab_in_repo` | `"current-repo"` | Karta, na které se aplikace otevře, když složka, v níž se spouští, leží uvnitř repozitáře: `"current-repo"` (karta tohoto repozitáře, v případě potřeby otevřená), `"last"` (karta aktivní při posledním ukončení), `"home"` nebo `"radar"`. Repozitář zadaný přes `--repo` vždy otevře vlastní kartu. `"last"` je Domů při vypnutém `remember_tabs` nebo když si nic nepamatuje; `"radar"` je Domů, když je Radar vypnutý nebo není v sestavení. Čte se jednou při startu; vyžaduje restart. |
| `general.startup_tab_outside_repo` | `"home"` | Karta, na které se aplikace otevře, když složka, v níž se spouští, není repozitář (například uživatelská složka): `"home"`, `"last"` nebo `"radar"`. `"last"` je Domů při vypnutém `remember_tabs` nebo když si nic nepamatuje; `"radar"` je Domů, když je Radar vypnutý nebo není v sestavení. Čte se jednou při startu; vyžaduje restart. |
| `general.startup_tab_launcher` | `"last"` | Karta, na které se aplikace otevře, když ji spustí zástupce na ploše nebo v nabídce Start, který GitPoulpi vytvořil (předává `--launcher`), ať je složka jakákoli: `"home"`, `"last"` nebo `"radar"`. Má přednost před dvěma nastaveními výše. `"last"` je Domů při vypnutém `remember_tabs` nebo když si nic nepamatuje; `"radar"` je Domů, když je Radar vypnutý nebo není v sestavení. Čte se jednou při startu; vyžaduje restart. |
| `general.group_worktree_tabs` | `true` | Karty propojených worktree repozitáře drží hned za kartou tohoto repozitáře: při otevření worktree, při odtažení karty worktree (vrátí se ke své skupině; karta repozitáře je hlavou skupiny a její worktree ji následují) a při zapnutí tohoto nastavení. Vypnuto nechá karty, kam je dáte. |
| `general.undo_depth` | `100` | Kolik operací může Zpět vrátit; `0` = neomezeně. |
| `general.conflict_detection` | `true` | Proaktivní detekce konfliktů: odznak v Logu, když by merge aktuální větve do větve, ze které vznikla, skončil konfliktem; počítá se na pozadí (merge v paměti: vaše soubory, index ani refy se nemění). Repozitář ji může pro sebe vypnout (`[preferences] conflict_detection`). Základní větve, se kterými se porovnává, mají vlastní seznamy: [`[conflict_prevention]`](#conflict_prevention-seznamy-základních-větví). Viz [Řešení konfliktů při slučování](merge-conflicts.md#prevence-konfliktů). |
| `general.dev_mode` | chybí (automaticky) | Pro ty, kdo GitPoulpi sestavují z klonu repozitáře; v Nastavení se nikdy nezobrazuje. Chybí: zapnuto, když spuštěný program leží v `<checkout>/target/<profile>/` (`Cargo.toml` a `crates/gitpoulpi-tui` vedle `target`). `true` / `false` ho vynutí. Režim vývojáře odemyká jen `ui.launcher_build`. Počítá se i sestavení v desktopovém pracovním prostoru checkoutu: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Zaznamenává, co shell nebo AI agent udělá s větvemi, tagy, stashi a HEADem, jako položky historie vrácení označené jako externí, takže je `Ctrl+Z` může vzít zpět. Úpravy souborů se nikdy nezachycují. Vyžaduje `undo_enabled`. Viz [Zpět a znovu](undo-redo.md#změny-provedené-mimo-gitpoulpi). |
| `general.undo_enabled` | `true` | `false`: žádná evidence pro vracení (nejrychlejší), historie vracení se smaže, tlačítka Zpět/Znovu zmizí. Viz [Zpět a znovu](undo-redo.md). |
| `general.active_profile` | `""` | Id identity z `[[profiles]]`, se kterou se vytvářejí commity. Prázdné, nebo profil s prázdným jménem či e-mailem: `user.name` / `user.email` gitu. |
| `general.external_editor` | `""` | Příkaz pro položku souboru *Otevřít v externím editoru*, např. `code -r {file}`. Prázdné: VS Code, je-li nainstalován, jinak výchozí program systému. |
| `general.external_diff_tool` | `""` | Příkaz pro *Otevřít v externím nástroji diff*: `{local}` (commitnutá / HEAD verze), `{remote}` (verze z pracovního stromu / indexu). Prázdné: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Příkaz pro *Otevřít v externím nástroji merge* na kartě konfliktu (binární, LFS nebo příliš velký soubor): `{base}`, `{local}` (A, aktuální), `{remote}` (B, příchozí) a `{merged}` (soubor, do kterého nástroj zapíše výsledek; GitPoulpi ho přidá do indexu, když se nástroj ukončí úspěšně). Prázdné: `git mergetool --no-prompt`. |
| `general.file_explorer` | podle OS | Příkaz pro *Zobrazit ve složce*: `{path}` (soubor), `{dir}` (jeho složka). Výchozí: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Tři šablony příkazů se nejprve rozdělí na argumenty (`"..."` seskupí slovo) a
teprve poté se doplní zástupné symboly, takže cesty s mezerami zůstanou jedním
argumentem. Žádný shell se nepoužívá.

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `[ui]` v `config.toml`

Několik klíčů `[ui]`, které platí stejně, ať používáte jakékoli rozhraní: externí nástroje tohoto počítače, identita této instalace, které síťové služby se ptají na avatary a výchozí hodnoty `log --format mermaid`. Čtou se jen z `config.toml`; ostatní klíče `[ui]` jsou v [`tui.toml`](tui-toml.md#ui-v-tuitoml).

**Otevření složky jinde**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.open_in` | *(chybí)* | Seznam [Otevřít v](open-in.md), pole tabulek `[[ui.open_in]]` s `label` a `command`. Chybějící znamená „ještě nenakonfigurováno“: seznam se spočítá ze starých klíčů `ui.terminal_launch*` (hodnota jiná než `auto` se stane první položkou), správce souborů OS, multiplexerů a terminálů zjištěných z prostředí (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) a editorů nalezených na `PATH`. První uložení z Nastavení seznam zapíše. `open_in = []` je prázdný seznam. Nelze nastavit pomocí `config set` (upravte soubor). |
| `ui.open_in_default` | `""` | Popisek položky, kterou spouští „Otevřít ve výchozím“; prázdný nebo neznámý znamená první položku. |
| `ui.terminal_launch` | `"auto"` | Zastaralé, viz níže a [Otevřít v](open-in.md). Jak starý *Terminál zde* otevíral terminál: `auto` (předvolba `ui.launch`, jinak `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), předvolba, nebo `custom`. |
| `ui.terminal_launch_command` | `""` | Šablona `custom`; `{repo}` je složka. |

**Příkazy `ui.open_in`** se nejprve rozdělí na argumenty (mezery, `'...'`, `"..."`), pak se uvnitř každého argumentu dosadí proměnné, takže složka s mezerami zůstane jedním argumentem; žádný shell se nepoužívá, pokud ho příkaz sám nespustí (`sh -c '... "$GITPOULPI_CWD"'`). Proměnné: `${cwd}` (složka karty), `${repo}` (kořen repozitáře), `${name}` (základní název složky), `${branch}` (prázdné při odpojeném HEAD), `${web_url}` (webová stránka remote `origin`, je-li to projekt na GitHubu nebo GitLabu, jinak prázdné; položka, která ji používá, se při prázdné hodnotě odmítne spustit), `${env:NAME}` (prázdné, není-li nastaveno). Staré `{repo}` stále znamená `${cwd}`. Jakékoli jiné `${...}` je chyba s jeho názvem. Příklad:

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

Zastaralé: `ui.terminal_launch` a `ui.terminal_launch_command` se stále čtou (zakládají seznam, dokud `ui.open_in` chybí: `custom` se stane „Terminal (custom)“ s `{repo}` přepsaným na `${cwd}`, id předvolby se stane touto předvolbou), ale jsou nahrazeny `ui.open_in`.

**Editory obrázků**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.image_editors` | *(chybí)* | Editory obrázků pro „Upravit v“, pole tabulek `[[ui.image_editors]]` s `label` a `command`. Chybějící znamená „ještě nenakonfigurováno“: seznam tvoří editory zjištěné v tomto počítači (programy na `PATH`, instalace Flatpak, známé instalační složky ve Windows, `/Applications` v macOS) a poté výchozí aplikace OS. První uložení z Nastavení seznam zapíše. `image_editors = []` je prázdný seznam. Nelze nastavit pomocí `config set` (upravte soubor). |
| `ui.image_editor_default` | `""` | Popisek editoru, který spouští „Upravit ve výchozím“; prázdný nebo neznámý znamená první položku. |

**Příkazy `ui.image_editors`** se nejprve rozdělí na argumenty (mezery, `'...'`, `"..."`), pak se uvnitř každého argumentu dosadí proměnné, takže cesta s mezerami zůstane jedním argumentem; žádný shell se nepoužívá. Proměnné: `${file}` (absolutní cesta obrázku), `${dir}` (jeho složka), `${name}` (jeho název souboru), `${repo}` (kořen repozitáře, u dočasné kopie prázdné), `${env:NAME}` (prázdné, není-li nastaveno). Jakékoli jiné `${...}` je chyba s jeho názvem. Obrázek, který není souborem pracovního stromu (verze z commitu, index, smazaný soubor), se otevře jako **dočasná kopie jen pro čtení**, takže editor se nemůže dotknout repozitáře. Editory bez příkazové řádky (Affinity Photo z Microsoft Store, některé instalace Photoshopu) v předvolbách nejsou: napište vlastní položku. Příklad:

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

**Spouštěč a identita**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.logo_color` | `""` | Barevné provedení loga v okně O aplikaci, slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); prázdné nebo neznámé znamená výchozí hodnotu sestavení (`lavender`). Zapisuje se kliknutím na logo nebo výběrem barvy v O aplikaci. |
| `ui.command_alias` | `""` | Název příkazu, kterým se GitPoulpi spouští z terminálu, například `gp` (Nastavení > Spouštěč, `gitpoulpi alias create`). Prázdné: žádný. Jen písmena, číslice, `-`, `_` a `.`. Je to jen název, který používá tlačítko **Vytvořit: alias příkazu**; dokud ho nevytvoříte, nic neexistuje. |
| `ui.command_alias_add` | `""` | Název druhého příkazu, například `gpa`, který spouští `gitpoulpi --add`: otevře aktuální složku jako novou kartu již spuštěného GitPoulpi (Nastavení > Spouštěč, `gitpoulpi alias create gpa --add`). Prázdné: žádný. Stejná pravidla pro název; tlačítko **Vytvořit** ho vytvoří spolu s `ui.command_alias`. |
| `ui.launcher_build` | `"current"` | Jen v režimu vývojáře (viz `general.dev_mode`; jen tehdy se zobrazí v Nastavení > Spouštěč, jinak se ignoruje). `"current"`: zástupci a alias příkazu spouštějí sestavení, které je vytvořilo. `"newest"`: spouštějí naposledy sestavené z `target/dist` a `target/release` v klonu, rozhoduje se při každém kliknutí, a spuštění kteréhokoli sestavení je nikdy nepřepíše. Pro desktopový program volí `"newest"` mezi `desktop/target/dist` a `desktop/target/release`, nikdy ne terminálové sestavení. |

**Vyhledávání avatarů**

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Pořadí vyhledávání: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Hostitel GitLab se dotazuje jen přes připojený profil. |

**Výchozí hodnoty Mermaidu** (`log --format mermaid`; Log: Zkopírovat jako Mermaid gitGraph si pamatuje své volby z vyskakovacího okna)

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Úroveň detailu Log: Zkopírovat jako Mermaid gitGraph: `structure`, `refs`, `subjects`, `full` (pamatuje se z vyskakovacího okna; výchozí hodnota `log --format mermaid`). |
| `ui.mermaid_orientation` | `lr` | Směr tohoto grafu: `lr` (zleva doprava) nebo `tb` (shora dolů). |
| `ui.mermaid_fence` | `false` | Obalit zkopírovaný skript Mermaid blokem kódu `mermaid`. |
| `ui.mermaid_subject_width` | `40` | Předměty commitů se v id Mermaid zkrátí na tolik znaků (`subjects`, `full`). |

## `[editor]`

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `editor.tab_size` | `4` | Sloupců na zarážku tabulátoru, 1 až 8 (editor a diffy). |
| `editor.eol` | `"auto"` | Konec řádku, který zapisuje vestavěný editor: `auto` (ponechá podle souboru), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Barvy jazyka v editoru. |
| `editor.line_numbers` | `true` | Čísla řádků v editoru a diffech. |
| `editor.follow_selection` | `true` | Dokud je editor otevřený, výběr jiného souboru v pravém panelu jej otevře i v editoru, a to po dotazu, zda uložit neuložené změny. Soubor, který nelze upravovat, se otevře v obvyklém zobrazení; soubor commitu opustí editor a otevře se v diffu. |

## `[git]`, `[credentials]`, `[ssh]`

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `git.pull_mode` | `"merge"` | Co dělá Pull (tlačítko, `Ctrl+G p`, `Git: Pull`): `merge` (fast-forward, je-li to možné), `ff_only`, `rebase`. Gitu se vždy předává výslovně. Starý `fetch_all` se čte jako `merge`. |
| `git.push_behavior` | `"direct"` | `direct` pushuje do výchozího remote; `ask` nejprve zobrazí nabídku remote. |
| `git.push_group_preflight` | `true` | Před pushem větve na několik remote nejdřív zkontroluje každý cíl (`ls-remote`, plus fetch toho remote jen tehdy, když se liší), takže problém na pozdějším remote se najde před prvním pushem. |
| `git.commit_graph_maintenance` | `true` | Udržuje aktuální soubor commit-graph gitu (`objects/info/commit-graph`, jediný soubor, který čte i libgit2) každého otevřeného repozitáře: daemon ho zapíše pomocí `git commit-graph write --reachable --changed-paths`, když chybí nebo v něm není špička některé větve (nové commity, fetch), pár sekund po požadavku na repozitář, s nízkou prioritou, jeden zápis najednou, nikdy přes zámek jiného zapisujícího. Respektuje `core.commitGraph = false`. `false`: GitPoulpi ho nikdy nezapisuje. Ve výchozím stavu zapnuto, protože git sám ve výchozím stavu tento soubor udržuje (`gc.writeCommitGraph`) a jde o mezipaměť, ne nastavení: ve vaší konfiguraci se nic nemění. Okamžitě. |
| `git.merge_fast_forward` | `"never"` | Co udělá merge, který spustíte (nabídka větve, přetažení, paleta, `gitpoulpi merge`), když lze větev posunout fast-forwardem: `never` vždy vytvoří merge commit (`--no-ff`), `allowed` provede fast-forward, když lze (výchozí chování gitu, platí `merge.ff`), `only` provede fast-forward, nebo odmítne. Vlastní volba repozitáře (Nastavení > Možnosti merge, `merge_fast_forward` v jeho `repo-state.toml`) má přednost; přepínače CLI `--ff`, `--no-ff` a `--ff-only` mají přednost před oběma. Okamžitě. |
| `git.default_encoding` | `"utf-8"` | Kódování textu, který **není** platné UTF-8 (obsah souborů, blame, diffy, zprávy commitů bez hlavičky `encoding`): libovolný popisek WHATWG (`windows-1252`, `shift_jis`, ...). Jen zobrazení; staging nikdy nepřekóduje. Repozitář ho může přepsat. |
| `git.lfs_enabled` | `true` | Zobrazí a ovládá Git LFS. Repozitář ho může přepsat. Viz [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | Před pull nebo push repozitáře používajícího LFS nainstaluje jeho filtry LFS / hook pre-push (`git lfs install --local`, jen tento repozitář), pokud chybějí. Viz [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Nepoužívá se*: `core.autocrlf` / `core.eol` repozitáře jsou vlastní nastavení gitu, upravují se v Nastavení > Git a kódování (nebo `gitpoulpi repo-config`). Totéž platí pro `core.fsmonitor` a `core.untrackedCache` (přepínače stránky zapisují `true`, nebo klíč odstraní). |
| `credentials.https_mode` | `"credential_helper"` | Autentizace HTTPS pro fetch, pull, push, clone: `credential_helper` (gitu), `prompt` (helpery se ignorují; git se zeptá v terminálu, takže v daemonu na pozadí selže), `none` (jen veřejné remote). Staré hodnoty `encrypted_file` se čtou jako `credential_helper`. |
| `ssh.key_type` | `"ed25519"` | Typ vytvářený akcí *Vygenerovat pár klíčů*: `ed25519`, `rsa` (4096 bitů), `ecdsa` (NIST P-256); soubor je `gitpoulpi_<type>`. Samotné SSH vždy používá váš ssh-agent a konfiguraci ssh. |
| `ssh.private_key_path`, `ssh.public_key_path` | nenastaveno | Zapisuje *Vygenerovat pár klíčů*. Je-li `ssh.private_key_path` nastaveno, fetch, pull, push a clone spouštějí git s `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`; `ssh.public_key_path` dělá totéž (ssh vybere odpovídající klíč agenta), když je cesta k privátnímu klíči prázdná. Přednost má `GIT_SSH_COMMAND`/`GIT_SSH` v prostředí nebo `core.sshCommand` v git konfiguraci (připnutí pro repozitář, `gitpoulpi ssh-command set --key`). Čte se před každým přenosem, takže se změny uplatní při dalším. |

## `[git_backend]` (která implementace dělá práci gitu)

Nastavení > **Backend gitu**. Živě: daemon tyto klíče čte s každým požadavkem,
takže změna platí od další operace bez restartu (přepínač `--backend`, se kterým
byl daemon spuštěn, má pro hlavní backend stále přednost).

```toml
[git_backend]
main = "system-git"           # chybí: general.default_backend, jinak libgit2

[git_backend.operations]
status = "libgit2"            # chybí nebo "inherit": hlavní backend
```

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `git_backend.main` | nenastaveno (libgit2) | `libgit2` (v procesu, u většiny čtení bez procesu; co neumí udělat přesně jako git, dál předává programu `git`), `system-git` (nainstalovaný `git`) nebo `wsl` (git v distribuci WSL, jen Windows, viz [Git ve WSL](#git-ve-wsl)). Starší slova `git2` a `system` se přijímají. |
| `git_backend.wsl_distro` | `""` | Distribuce WSL, ve které `wsl` spouští git, tak, jak ji pojmenovává `wsl --list`; prázdné: výchozí distribuce WSL. Vlastní hodnota repozitáře má přednost. |
| `git_backend.operations.repository` | `"inherit"` | Otevírání a vytváření repozitářů (repozitář ještě neexistuje, takže jeho vlastní volba neplatí). |
| `git_backend.operations.status` | `"inherit"` | Stav a stav rebase. libgit2 dál používá `git` v repozitáři s LFS a během rebase. |
| `git_backend.operations.log` | `"inherit"` | Log, zprávy a statistiky commitů, reflog, jména z mailmap. libgit2 dál používá `git` pro log omezený cestou. Celkový počet commitů určuje `log.commit_count`. |
| `git_backend.operations.diff` | `"inherit"` | Diffy. libgit2 dál používá `git` pro diffy pracovního stromu a indexu v repozitáři s LFS. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Obsah souborů, výpisy stromů, hledání ve stromu, seznamy ukazatelů LFS. |
| `git_backend.operations.refs` | `"inherit"` | Seznamy větví, tagů, remote, stashů, worktree a submodulů; vyhledání revize, báze merge, ahead/behind. |
| `git_backend.operations.conflicts` | `"inherit"` | Seznamy konfliktů a jejich fáze, předpověď konfliktů. Jakmile konflikty jsou, jejich výpis a třícestný merge souboru používají `git`. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, zahození změn. Části a řádky a vše v repozitáři s LFS používají `git`. |
| `git_backend.operations.commit` | `"inherit"` | Commit. S commit hooky nebo při dokončení merge, cherry-picku či revertu předá libgit2 commit gitu. |
| `git_backend.operations.branches` | `"inherit"` | Vytvoření, přejmenování, smazání, nastavení upstreamu, fast-forward. Fast-forward aktuální větve a vše v repozitáři s LFS používají `git`. |
| `git_backend.operations.tags` | `"inherit"` | Vytvoření, smazání, anotace a přesun tagů. |
| `git_backend.operations.reset` | `"inherit"` | Reset: libgit2 dělá jen `soft`; `mixed` a `hard` vždy používají `git`. |
| `git_backend.operations.reword` | `"inherit"` | Reword a amend. |
| `git_backend.operations.config` | `"inherit"` | Konfigurace gitu repozitáře, jeho příkaz SSH, URL remotů (remote, který ještě nemá URL, používá `git`). |
| `git_backend.operations.snapshots` | `"inherit"` | Snímky historie pro vracení zpět; samotná historie vracení zkouší nejdřív libgit2, ať je zvoleno cokoli. |

Každý klíč `git_backend.operations.*` výše přijímá `inherit`, `libgit2`, `system-git` nebo `wsl` (jen Windows).

Skupiny, které dělá jen program git, přijímají `inherit`, `system-git` nebo `wsl` (jen Windows); `libgit2` se přijímá, ale nikdy za ně neodpovídá. `inherit` použije hlavní backend, pokud je to program git (`system-git` nebo `wsl`), jinak `system-git`.

| Klíč | Výchozí | Co pokrývá |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, kontroly vzdálených repozitářů a vzdálené refy. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, vyznačená sledovaná větev, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick a revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktree. |
| `git_backend.operations.submodules` | `"inherit"` | Submoduly. |
| `git_backend.operations.rewrite` | `"inherit"` | Přepis historie, rozdělení commitu, úpravy mailmap. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Soubory patchů, `git am`, zahazování hunků. |
| `git_backend.operations.file_history` | `"inherit"` | Historie souboru. |
| `git_backend.operations.patch_ids` | `"inherit"` | Ekvivalence podle patch-id (`git cherry`). Patch-id z libgit2 není ten, který porovnává git. |
| `git_backend.operations.remotes` | `"inherit"` | Přidání, přejmenování a odebrání vzdálených repozitářů. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Řešení konfliktů. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Úpravy ignore, atributů a konců řádků, mazání souborů. |
| `git_backend.operations.recovery` | `"inherit"` | Přerušené operace, zámek indexu, ztracené commity. |

`gitpoulpi config set` odmítne `wsl` mimo Windows; soubor, který ho uvádí (synchronizovaný z počítače s Windows), se přesto načte a tam tuto práci dělá systémový git. Přepínač `--backend` zná jen `git2` a `system`.

Repozitář je přepisuje ve svém `repo-state.toml` (`[preferences.git_backend]`,
stejný tvar). Od nejsilnější: volba repozitáře pro danou operaci, `main`
repozitáře, globální volba pro operaci, globální `main`.

### Git ve WSL

`wsl` spouští git uvnitř linuxové distribuce Subsystému Windows pro Linux. Potřebuje WSL, distribuci a v ní git 2.34 nebo novější; jinak každá tam poslaná operace selže se zprávou, co chybí, a Nastavení tuto volbu nenabízí. GitPoulpi spouští jediný `wsl.exe` na distribuci pro všechny své příkazy gitu (spuštění `wsl.exe` stojí mnohem víc než většina příkazů gitu) a v něm běží malý pomocník, který se při prvním použití zkopíruje do `~/.cache/gitpoulpi/` v distribuci. Fungují distribuce WSL 1 i WSL 2: GitPoulpi komunikuje jen s `wsl.exe`. Pro repozitář na disku Windows bývá pro git rychlejší WSL 1 (čte disk přímo, zatímco WSL 2 jde přes vrstvu sdílení souborů); pro repozitář ve vlastním souborovém systému distribuce je to WSL 2.

| Téma | Co se děje |
|---|---|
| Cesty | Cesty Windows se mění na cesty WSL a zpět: `C:\x` je `/mnt/c/x`, `\\wsl.localhost\<distro>\x` (nebo `\\wsl$\...`) je `/x` v dané distribuci. Repozitář v jiné distribuci nebo na síťovém sdílení nelze zpřístupnit. |
| Konce řádků | Git pro Windows obvykle nastavuje `core.autocrlf` ve své vlastní konfiguraci, kterou Git ve WSL nečte. Pro pracovní strom na disku Windows GitPoulpi předá Gitu ve WSL windowsové `core.autocrlf` a `core.eol` jako jeho systémovou konfiguraci, aby oba viděly stejné soubory; váš `~/.gitconfig` ve WSL a konfigurace samotného repozitáře mají stále přednost. |
| Režimy souborů | Na disku Windows se soubory Linuxu jeví jako spustitelné; repozitáře vytvořené Gitem pro Windows mají `core.filemode = false`, což Git ve WSL dodržuje. Repozitář vytvořený Gitem ve WSL na disku Windows dostane stejnou odpověď od samotného gitu. |
| Jedna strana na repozitář | Git pro Windows a Git ve WSL ukládají do indexu jiné podrobnosti souborů, takže jakmile ho jeden obnoví, druhý znovu přečte každý soubor. Držte repozitář na jedné straně: Nastavení a log varují, když jsou operace s indexem repozitáře rozdělené mezi obě. |
| Vzdálené repozitáře a konfigurace | Hodnoty zapsané do konfigurace repozitáře si ponechají svůj zápis, aby je nástroje Windows mohly dál používat: vzdálený repozitář přidaný jako `C:\x\repo.git` takový zůstane a Git ve WSL se k němu dostane přes přepis URL, který mu GitPoulpi předá při každém síťovém příkazu (stejně tak tvar `file:///C:/...` u Git LFS). Ostatní hodnoty konfigurace s cestami Windows (pomocník pro přihlašovací údaje nebo příkaz hooku, podpisový klíč, `lfs.url`) se nepřekládají. |
| Obnovení indexu | Před příkazy, které důvěřují podrobnostem souborů v indexu bez ověření (`reset`, `read-tree`, `sparse-checkout`), GitPoulpi obnoví index pro Git ve WSL, aby podrobnosti zapsané Gitem pro Windows nezpůsobily, že odmítne soubor jako změněný. |
| Worktree | Worktree vytvořený Gitem ve WSL zapisuje do svého souboru `.git` cesty Linuxu, které nástroje Windows nemohou sledovat (a naopak). |
| Reftable | Repozitář ve formátu reftable vyžaduje v distribuci git 2.45 nebo novější. |
| Přihlašovací údaje | Git ve WSL používá pomocníka pro přihlašovací údaje ze své vlastní konfigurace. Chcete-li sdílet Správce přihlašovacích údajů Gitu pro Windows, nastavte ve WSL `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`. Vlastní přihlášení repozitáře nastavené v GitPoulpi se dál uplatní, cesty programů se přeloží. |
| SSH | Vlastní `ssh`, klíče a agent distribuce. Soubor klíče na disku Windows tam ssh obvykle odmítne (jeho oprávnění vypadají příliš otevřeně). |
| Hooky, LFS, podepisování | Hooky běží v Linuxu (s linuxovými nástroji); Git LFS potřebuje `git-lfs` nainstalovaný v distribuci; podepisování používá `gpg` nebo ssh distribuce. |

## `[[integrations]]` (hosting a issue trackery)

Zapisuje Nastavení > Integrace nebo `gitpoulpi hosting integrations add`. Každý
druh má klienta (pouze osobní tokeny, žádné OAuth).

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

Server hostovaný vlastními silami může běžet na prostém http: `url = "http://localhost:3000"`
se ponechá tak, jak je zadáno (schéma i port se použijí u každého požadavku a remote
na tomto hostiteli odpovídá profilu). Token odeslaný přes prosté http putuje
nešifrovaně, proto používejte http jen v místní nebo důvěryhodné síti.

`kind` přijímá také `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` a `gerrit`
(Gitea a Forgejo sdílejí jednoho klienta; profil Forgejo má výchozí `https://codeberg.org`). Jira,
Trello, Linear, YouTrack a Redmine jsou pouze issue trackery; Gerrit slouží jen ke kontrole (jeho změny
jsou pull requesty, issues nemá). Bitbucket Cloud nemá issue tracker.

`account` je neutajovaná identita vedle tokenu, u většiny druhů prázdná a
vynechaná: e-mail účtu Atlassian pro `jira_cloud` a `bitbucket` (prázdný účet
Bitbucket znamená token workspace nebo repozitáře, odesílaný jako Bearer), klíč
API pro `trello`, uživatelské jméno pro `gerrit` (token je jeho HTTP heslo, odesílané jako HTTP basic).
Samotný token zůstává jediným tajemstvím. U `azure_devops` je
`url` `https://dev.azure.com/<organization>`; URL
`https://<organization>.visualstudio.com` se čte jako táž organizace. U
`azure_devops_server` je to kořen kolekce, například
`https://tfs.example.com/tfs/DefaultCollection`.

`user` (připojený účet) a `ssh` (volba klíče profilu) se zapisují za vás. Token
pochází z `GITPOULPI_TOKEN_<ID>` (id velkými písmeny, nealfanumerické znaky jako
`_`), jinak z uloženého tokenu, jinak z vašeho credential helperu pro daného
hostitele, když ho používá jen jeden profil (pouze profily GitHub a GitLab:
ostatní druhy credential helper nikdy nečtou). Podrobnosti: [Hostingové služby a issue trackery](hosting-integration.md). Stará tabulka
`[[hosting]]` se *nepoužívá*.

U `local_markdown` (složka poznámek Markdown jako zdroj issues) je `url` složka,
relativní k repozitáři nebo absolutní, a token neexistuje. Její volitelná tabulka
`[integrations.local]` nastavuje `statuses` (pořadí sloupců tabule, výchozí `todo`, `doing`,
`done`), `done_status` (výchozí `done`), `reference_prefix` (`LOC` zobrazí `LOC-12`)
a `me` (koho znamená „přiřazené mně“). Viz [Lokální issues a Obsidian](local-issues.md).

### `git_https` (použít tento účet pro git přes HTTPS)

Volitelný klíč profilu hostingu kódu, ve výchozím stavu `false` (a vynechaný):

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # fetch, pull a push https:// remotů na gitlab.example.com se přihlašují tímto tokenem
```

Když je zapnutý, každý repozitář s `https://` remotem na hostiteli profilu
používá pro git token profilu místo systémového credential helperu (žádné okno
Git Credential Manageru). Přednost, od nejvyšší: vlastní nastavení HTTPS
`repo-auth` repozitáře, pak tato výchozí hodnota, pak systémové helpery.
`gitpoulpi repo-auth show` jmenuje skutečný zdroj (`https_source`:
`repository`, `integration_default` nebo `system`, a `https_source_text`,
například `integration default: gitlab`). Platí stejná odmítnutí jako u
explicitního `repo-auth set --https integration:<id>`: token se posílá jen
vlastnímu hostiteli profilu, jen přes `https` a profil, který je zakázaný,
nedůvěryhodný nebo bez tokenu, přenos odmítne místo návratu k přihlašovacím
údajům počítače. Repozitáře, jejichž remoty jsou ssh, na jiném hostiteli nebo na
holém `http`, se to netýká. Zapnutý ho může mít jen jeden profil na hostitele:
zapnutí u druhého se odmítne (ručně upravený soubor se dvěma se čte jako první
v pořadí souboru a `repo-auth show` varuje). Nastavíte ho příkazem
`gitpoulpi hosting integrations git-https <id> --enabled on|off` nebo v
Nastavení > Integrace (políčko připojeného profilu). Repozitář, který má remoty i
na jiném hostiteli, by si měl ponechat explicitní nastavení `repo-auth`: při
výchozí hodnotě ten jiný hostitel od tohoto profilu žádné přihlašovací údaje ani
dotaz nedostane.

### `[integrations.radar]` (seznamy za celý účet)

Volitelná tabulka profilu hostitele kódu (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; ne Bitbucket Cloud). Chybějící
tabulka znamená, že je každý klíč vypnutý. Zapisuje ji `gitpoulpi hosting integrations radar`; čtou ji
`gitpoulpi hosting radar` a Radar a upravuje se v Nastavení > Integrace (blok Radar připojeného profilu).

```toml
[integrations.radar]
review_requests = true    # žádosti čekající na mou kontrolu, každý repozitář
open_requests = false     # každá otevřená žádost mých jmenných prostorů
include_drafts = false    # ponechat koncepty žádostí v těchto seznamech
assigned_issues = true    # otevřené issues přiřazené mně, každý repozitář
namespaces = ["acme", "orbit/products"]  # jedna položka na řádek v Nastavení; prázdné = bez omezení
namespaces_regex = false  # true: každá položka je regulární výraz nad celou cestou repozitáře
review_mode = "ask"       # ask | clone | api
```

| Klíč | Výchozí | Význam |
|---|---|---|
| `review_requests` | `false` | Otevřené žádosti, které žádají o vaši kontrolu, ať je repozitář naklonovaný, nebo ne |
| `open_requests` | `false` | Každá otevřená žádost vašeho vlastního jmenného prostoru a každé organizace nebo skupiny, jejímž jste členem (nebo `namespaces`), nikdy „vše, co token vidí“ |
| `include_drafts` | `false` | Koncepty žádostí jsou z těchto seznamů vynechány, pokud to není zapnuto |
| `assigned_issues` | `false` | Otevřené issues přiřazené vám, každý repozitář |
| `namespaces` | `[]` | Které repozitáře si každý seznam ponechá (žádosti ke kontrole, přiřazené issues, otevřené žádosti); prázdné znamená bez omezení a `open_requests` pak prohledá váš vlastní jmenný prostor plus každé členství (GitHub: prohledá se nejvýše 12, GitLab: 10 skupin a 10 vlastních projektů, Gitea, Forgejo a Gerrit: 10). Položka odpovídá celé cestě repozitáře (`skupina/podskupina/projekt`, Azure DevOps `Project/repo`, Bitbucket Data Center `KEY/repo`), když se jí rovná nebo je její předponou končící na `/`: `orbit` ponechá `orbit/products/x`, ne `orbitx/y`; velikost písmen se ignoruje. Nastavení ukazuje jednu položku na řádek; starší soubor může držet jeden řetězec oddělený čárkami (`"orbit, formation"`), který se stále načte a uloží zpět jako seznam |
| `namespaces_regex` | `false` | Číst každou položku `namespaces` jako regulární výraz porovnávaný s celou cestou repozitáře tak, jak ji zapisujete (takže `^orbit/(products\|infra)/` kotví na začátku; bez `^` nebo `$` odpovídá kdekoli v cestě; `(?i)` přidáte pro ignorování velikosti písmen). `open_requests` pak prohledá vaše členství a výrazy filtrují řádky. Neplatný výraz se ukáže pod polem v Nastavení a neuloží se; v ručně upraveném souboru nechá seznamy prázdné s poznámkou |
| `review_mode` | `"ask"` | Co udělá kontrola žádosti, jejíž repozitář není naklonovaný: `ask`, `clone` (naklonovat, pak zkontrolovat) nebo `api` (zkontrolovat přes API hostitele) |

Odpovědi se pro každý profil na pět minut ukládají do mezipaměti `radar-account.json` vedle
`config.toml`; soubor je mezipaměť, lze ho bezpečně smazat.

### Úložiště důvěry (není v `config.toml`)

Čemu byla každá integrace a profil AI s klíčem API důvěřována (její adresa,
id účtu, připnutý klíč certifikátu, zda bylo povoleno prosté http) žije v
`trust.toml` v soukromé datové složce jen pro uživatele (`<data>/private/trust.toml`:
`%APPDATA%\GitPoulpi\private\` ve Windows, `~/.local/share/gitpoulpi/private/`
v Linuxu). Záměrně není součástí `config.toml`: kdo může upravovat
konfiguraci, nesmí moci rozšířit důvěru jejím úpravou. Mění se příkazy
`gitpoulpi hosting integrations trust` a `gitpoulpi ai trust` (viz
[kontrola zabezpečení](hosting-integration.md#kontrola-zabezpečení)); soubor
přepisuje GitPoulpi, ne ruční úprava.

## `[mcp]` (co smějí dělat AI agenti)

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `mcp.allow_mutations` | `false` | Vypnuto: nástroje MCP, které cokoli mění, se odmítnou; čtení, `ui_*` a návrhy dál fungují. `true` agentům dovolí měnit repozitář. |
| `mcp.mutation_allowlist` | `[]` | Neprázdné: měnit smějí jen tyto názvy nástrojů (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: odmítne nástroje `ui_*`, které hýbou vaším oknem (ne `ui_state` / `ui_viewers`). |
| `mcp.ui_control` | `"ask"` | `ask` (okno ukáže čip, který potvrdíte), `auto` (použije se, pokud nejste zaneprázdněni), `off`. `--ui-control` u příkazu serveru ho přebíjí pro daného agenta. Platí i pro `gitpoulpi ui show`. |
| `mcp.allow_ui_propose` | `false` | Povolí `ui_propose_*` / `gitpoulpi ui propose`: předvyplněné dialogy, které potvrdíte sami. |
| `mcp.allow_history_purge` | `false` | Jen v `config.toml` (žádný řádek v Nastavení). `true` zpřístupní agentům nástroj `rewrite_purge` (stále vyžaduje `allow_mutations`). Vypnuto, agent ten nástroj vůbec nevidí: purge smaže nadobro starou historii přepisu, její vrácení zpět i její reflogy. CLI a TUI touto volbou omezeny nejsou. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (a jeho alias `gitpoulpi-mcp`) odmítnou start se zprávou pojmenovávající tento klíč. Nastavení > Agenti a MCP > *Server MCP*. Čte se, když agent spouští server. |
| `mcp.bind` | `"127.0.0.1:8808"` | Adresa, na které `--http` naslouchá, když žádnou nezadáte (`--http ADDR` / `--bind` mají přednost). Jen loopback, pokud není `--allow-remote`. Prázdné nebo starý `"stdio"` znamenají výchozí. Nastavení > Agenti a MCP > *Port serveru MCP* upraví port a ponechá hostitele. |
| `mcp.http_auth` | `true` | `--http` odpovídá jen na požadavek s `Authorization: Bearer <token>` (token z `gitpoulpi mcp token`). `false` kontrolu odstraní; server pak varuje na stderr a `--allow-remote` se odmítne. Nastavení > Agenti a MCP > *Ověřování HTTP*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (certifikát vygenerovaný jednou v soukromé datové složce, jeho otisk SHA-256 se vypíše při startu) nebo `files` (`tls_cert` a `tls_key`). Se zapnutým TLS server TLS ukončuje sám a žádný prostý posluchač neexistuje. Nastavení > Agenti a MCP > *TLS*. |
| `mcp.tls_cert` | `""` | Řetěz certifikátů PEM používaný s `tls = "files"`. |
| `mcp.tls_key` | `""` | Soukromý klíč PEM používaný s `tls = "files"`. |
| `mcp.behind_proxy` | `false` | Prohlašujete, že šifrování zajišťuje tunel nebo reverzní proxy před endpointem. Zevnitř serveru to nelze ověřit, takže `--allow-remote` bez TLS vyžaduje, aby to bylo nastaveno. Úsek mezi proxy a serverem je v té síti prostý text. Nastavení > Agenti a MCP > *Za tunelem nebo reverzní proxy*. |
| `mcp.allow_sensitive_staging` | `false` | Jen v `config.toml`. Vypnuto, nástroje MCP pro stage nenabízejí `allow_sensitive` a přidání do indexu, které by zahrnulo označený soubor (viz `[privacy]`), se odmítne se zprávou, že se agent má zeptat vás. Zapnuto, agent smí předat `allow_sensitive`. CLI a TUI touto volbou omezeny nejsou: ptají se vás. |

`allow_mutations`, `mutation_allowlist` a `allow_ui` hlídají jen server MCP;
CLI je váš vlastní shell a těmito klíči se neřídí. Viz [MCP a
agenti](mcp-and-agents.md#oprávnění).

## `[ai]` (vestavěná AI, ve výchozím stavu vypnuta)

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `ai.enabled` | `false` | Přepínač. Vypnuto: nikde se nic z AI nezobrazuje a nic se neodesílá. |
| `ai.default_profile` | `"default"` | Id profilu, který akce používají, když žádný nepojmenují. |
| `ai.global_instructions` | `""` | Text přidaný do promptu každé akce. Může používat `${repo}`, `${uilang}`, ... (viz [AI > Proměnné promptu](ai.md#proměnné-promptu)); totéž platí pro instrukce jednotlivých akcí a repozitáře. |
| `ai.actions.<action>.profile` | `""` | Profil pro jednu akci; prázdné = výchozí. Akce: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Pracovní prostor (`workspaces.toml`, `[workspace.ai_instructions]` a `[workspace.ai_overrides.<action>]`) i repozitář mohou tyto instrukce doplnit nebo nahradit: viz [AI](ai.md#instrukce). |
| `ai.actions.<action>.instructions` | `""` | Text přidaný jen pro tuto akci. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` nebo `no`: zda místní agent konceptu kontroly kódu pracuje pro daný běh uvnitř repozitáře, což přepíše `workdir` profilu AI. Repozitář může mít vlastní hodnotu (`gitpoulpi ai review-context --repo`). Viz [AI > Kontext kontroly](ai.md#kontext-kontroly). |
| `ai.review.include_claude_md` | `true` | Předat konceptu kontroly kódu soubor `CLAUDE.md` repozitáře (kořen, čtený ve větvi, na kterou žádost míří; oříznutý na 200 KB). |
| `ai.review.include_agents_md` | `true` | Totéž pro `AGENTS.md`. |
| `ai.review.extra_file` | `""` | Ještě jeden soubor pro koncept kontroly kódu: cesta relativní ke kořeni repozitáře, absolutní cesta nebo odkaz na soubor na hostiteli kódu (čte se přes odpovídající profil integrace, jinak anonymně). Všechny soubory dohromady se ořezávají na 200 KB. |
| `ai.privacy.redact_secrets` | `true` | Nahradí každou tajnou hodnotu, kterou skener v požadavku pozná (token, blok soukromého klíče, heslo v URL, hodnotu `password = ...`, která vypadá náhodně), za `[REDACTED:<rule>]`, než požadavek odejde. Nastavení > AI ukazuje červené varování, dokud je vypnuto. |
| `ai.privacy.exclude_sensitive_files` | `true` | Vynechá z odesílaného diff každého souboru odpovídajícího `privacy.sensitive_patterns`. Lokální agent, který pracuje ve složce repozitáře, si soubory stále může přečíst sám: viz [AI > Soukromí](ai.md#soukromí). |
| `ai.limits.conflict_bytes` | `40000` | Nejvíc bajtů, které smí mít jeden konflikt merge (jeho bloky base, current a incoming dohromady), když ho odesílá „Navrhnout řešení“. Nad limitem GitPoulpi neselže: upozorní a nabídne *Odeslat přesto* (jen tento požadavek), *Otevřít nastavení* a *Zrušit*; konflikt se nikdy neřeže. Limit je vlastní pojistka GitPoulpi, ne limit modelu: zvyšte ho, pokud na to váš model má kapacitu. Drží se mezi 1000 a 50000000; nastavitelné v Nastavení > AI > Limity. Ostatní limity níže fungují stejně a jsou všechny v té skupině. |
| `ai.limits.diff_bytes` | `200000` | Nejvíc bajtů diffu, které smí nést zpráva commitu, vysvětlení, název stashe, popis pull requestu, plán commitů nebo rozdělení commitu, a celého diffu revize kódu. Nad limitem se nic neřeže potichu: v TUI *Nad limitem AI* nabídne *Odeslat vše* (jen tento požadavek, nic se neřeže), *Odeslat zkráceně* (konec se vynechá, jako dřív), *Otevřít nastavení* a *Zrušit*; CLI a MCP zkracují a hlásí to v `truncated` (`--send-all` odešle všechno). Drží se mezi 1000 a 50000000. |
| `ai.limits.review_file_bytes` | `200000` | Nejvíc bajtů diffu jednoho souboru v revizi kódu. Nad limitem stejná otázka a stejné dvě odpovědi; *Odeslat zkráceně* ten soubor zkrátí s viditelnou poznámkou. Stejný rozsah. |
| `ai.limits.review_text_bytes` | `200000` | Nejvíc bajtů popisu revidovaného pull requestu. Nad limitem *Odeslat zkráceně* popis ořízne s poznámkou `[text cut]`. Stejný rozsah. |
| `ai.limits.review_threads_bytes` | `200000` | Nejvíc bajtů seznamu již existujících komentářů revize (uvádějí se, aby je model neopakoval). Nad limitem *Odeslat zkráceně* seznam ořízne. Stejný rozsah. |
| `ai.limits.review_context_file_bytes` | `200000` | Nejvíc bajtů jednoho kontextového souboru projektu (`CLAUDE.md`, `AGENTS.md`, další soubor) předaného revizi kódu. Nad limitem *Odeslat zkráceně* soubor zkrátí s poznámkou. Stejný rozsah. |
| `ai.limits.review_context_bytes` | `200000` | Nejvíc bajtů všech kontextových souborů dohromady. Nad limitem *Odeslat zkráceně* zkrátí soubor, který ho překročí, a následující vynechá. Stejný rozsah. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Nejvíc bajtů všeho, co navržená odpověď (nebo popis issue) dostane kromě vašeho vlastního textu: položka a její konverzace. Nad limit se nejdřív vynechají nejstarší komentáře a ořez se hlásí v `truncated`. Stejný rozsah jako u ostatních bajtových limitů. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Nejvíc bajtů jednoho souboru repozitáře, který dostane navržená odpověď. Používá se, když AI čte repozitář. Stejný rozsah. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Nejvíc bajtů mapy repozitáře, kterou dostane navržená odpověď. Používá se, když AI čte repozitář. Stejný rozsah. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Nejvíc nálezů ponechaných na jeden hledaný výraz navržené odpovědi. Používá se, když AI čte repozitář. Drží se mezi 1 a 200. |
| `ai.limits.hosting_reply_terms` | `8` | Nejvíc hledaných výrazů, které navržená odpověď vyhledá. Používá se, když AI čte repozitář. Drží se mezi 1 a 50. |
| `ai.limits.<limit>_enabled` | `true` | Zda platí limit stejného jména, jeden klíč pro každý limit výše (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): políčko těsně před jeho číslem v Nastavení > AI > Limity. `false` znamená žádný limit pro tento vstup: odešle se celý, bez dotazu, a nic se nehlásí jako ořezané (včetně CLI a MCP). Číslo zůstane v souboru, takže `true` vrátí stejný limit. Když klíč chybí, platí `true`. |
| `ai.hosting_reply.base_prompt` | `""` | Základní prompt obou psacích akcí (`hosting_reply`, `issue_body`). Prázdné použije vestavěný; text zde ho nahradí a úrovně pokynů po něm stále následují. Upravuje se v Nastavení > AI > Odpovědi na hostiteli. |
| `ai.hosting_reply.read_repository` | `false` | Zda volba „Nechat AI číst repozitář“ začíná zaškrtnutá. Ve výchozím stavu vypnuto: repozitář se čte, jen když ji pro dané použití zaškrtnete. Lokální agent nebo profil API ho pak čte tak, jak popisuje [kapitola o AI](ai.md#přístup-k-repozitáři). |
| `ai.hosting_reply.reuse_agent_session` | `true` | Zachová relaci lokálního agenta mezi dvěma odpověďmi, když to jeho harness podporuje. Projeví se, jakmile smí AI číst repozitář. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Jak dlouho se kontext repozitáře sestavený pro odpověď znovu používá. Drží se mezi 1 a 1440. Projeví se, jakmile smí AI číst repozitář. |
| `ai.sent_preview.<action>` | `true` | Jeden klíč na akci (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): před odesláním požadavku ukáže "Co se odešle". "Příště nezobrazovat pro ..." v dialogu zapíše `false`; Nastavení > AI > *Zobrazit, co se odesílá, před...* je znovu zapne. `rewrite_script` a `rewrite_rules` se přijímají, ale nemají účinek: dialogy přepisu historie vždy ukazují vlastní podokno. `worktree_name` se také přijímá, ale nemá účinek: odesílá jen to, co jste napsali v dialogu Vytvořit worktree, a názvy lokálních větví. |

Vlastní tabulka repozitáře `[preferences.ai_review]` (v jeho `repo-state.toml`, nebo záznam repozitáře, který není
naklonovaný, v `remote-reviews.toml`) má stejné klíče, všechny nepovinné, a navíc `no_extra_file = true`: pro tento
repozitář žádný další soubor, ať `ai.review.extra_file` říká cokoli. Nenastavený klíč, nenastavený `extra_file`
a chybějící `no_extra_file` zdědí globální hodnotu; nastavení `extra_file` na soubor vymaže přepínač a naopak.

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

`harness` vybírá návrhy, které nabízí Nastavení > AI (bezobslužné argumenty,
volby, přepínač a seznam modelů, proměnné prostředí) nezávisle na `command`;
oba klíče se při prázdné hodnotě ze souboru vynechají. Hodnoty prostředí se
nikdy nelogují a v Nastavení se skrývají, když vypadají jako tajemství.

Nastavení > AI nabízí předvolby pro `harness`/`command`/`args`/`env` (běžná CLI agentů s jejich
bezobslužnými přepínači, přepínačem modelu a užitečnými proměnnými prostředí) a pro `kind`/`base_url`/`model` (hostované
i místní poskytovatele HTTP); viz [AI > Konfigurace](ai.md#konfigurace-ai).

Profil s názvem *Default* se vytvoří, pokud žádný není. Staré soubory s
`[[ai.presets]]` / `[ai.defaults]` se při načtení migrují a uchovají v
`[[ai.legacy_presets]]`. Vše ostatní: [Asistence AI](ai.md).

## `[repos]`, `[session]`

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `repos.clone_root` | `""` | Odkud začíná dialog Klonovat; prázdné = `%USERPROFILE%\source\repos` nebo `~/src`. |
| `repos.clone_start_source` | `"last"` | Zdroj, na kterém se dialog Klonovat otevře: `last` (výchozí, nebo prázdné) = ten, který zobrazoval při posledním zavření, `url` = vždy Klonovat z URL, nebo id profilu integrace (`id` v jejím záznamu `[[integrations]]`). Profil, který zmizel, je vypnutý nebo není připojený, se vrátí na Klonovat z URL. Poslední zdroj samotný je stav, uložený v `clone-source.toml` ve složce konfigurace, ne zde. |
| `repos.browse_root` | `""` | Kde se otevře Procházet; prázdné = naposledy zvolená složka, pak domovská. |
| `repos.show_hidden` | `false` | Výběr složky zobrazuje skryté složky (`Alt+H` to přepíná a ukládá). |
| `repos.show_siblings` | `false` | Levý strom výběru složky uvádí i ostatní složky každé otevřené úrovně, jako skutečnou hierarchii (`Alt+S` to přepíná a ukládá). |
| `session.per_repo_state_dir` | `"in_git_dir"` | Kde si GitPoulpi pamatuje data o jednom repozitáři (filtry refů, stav sbalení, osobní přepsání workflow, mezipaměť hostingu): `in_git_dir` = `<git dir>/gitpoulpi` (sdíleno všemi worktree, v `git status` se nikdy neukáže), `in_worktree` = `<repo>/.gitpoulpi` (jediné místo, kde tým může commitnout `workflow.toml`), `user_data` = `<datová složka OS>/repos/<name>-<id>` (`%APPDATA%\GitPoulpi\data` ve Windows, `$XDG_DATA_HOME/gitpoulpi` v Linuxu, `~/Library/Application Support/GitPoulpi` v macOS). Stará hodnota `".gitpoulpi"` dál znamená `in_worktree`. Změna nic nepřesouvá zpět: data nalezená ve starší složce `<repo>/.gitpoulpi` se přesunou na zvolené místo, když jsou poprvé potřeba. |

## `[log]` (protokol aplikace)

Co zobrazuje karta Aplikace v Protokolu aktivity a co cituje „Kopírovat diagnostiku“. Podrobnosti: [Když něco selže](troubleshooting.md#když-něco-selže).

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `log.level` | `"info"` | Nejpodrobnější řádek, který se zaznamenává: `error`, `warn`, `info`, `debug` nebo `trace`. Pole úrovně v Protokolu aktivity ji změní (a uloží sem). |
| `log.retention_days` | `7` | Počet dnů, po které se uchovávají soubory protokolu, včetně dneška: 1 až 3650, tedy deset let (větší nebo menší hodnota se ořízne). Vždy jde o počet dnů, ať ho Nastavení ukazuje v jakékoli jednotce. Starší soubory se smažou při spuštění GitPoulpi. Soubor jednoho dne je navíc omezen `log.max_file_mb`, takže nejhorší případ je asi `2 x max_file_mb x retention_days`. |
| `log.retention_unit` | `"auto"` | Jednotka, v níž Nastavení ukazuje `log.retention_days`: `days`, `weeks`, `months`, `years` nebo `auto`. Jen zobrazení, nikdy nemění, jak dlouho se soubory uchovávají. Týden je 7 dní, měsíc je 30 dní (ne kalendářní měsíc, takže je to vždy stejný počet dní) a rok je 365 dní. `auto`, a také konfigurace zapsaná před vznikem tohoto klíče, vybere největší jednotku, která dny dělí beze zbytku (14 dní se čte „2 týdny“, 45 dní „45 dní“). Jednotka, která dny nedělí (`retention_days = 10` s `weeks`), se ignoruje a zobrazí se dny. Nastavení zapisuje oba klíče; starší GitPoulpi jednotku ignoruje a dny čte dál. |
| `log.max_file_mb` | `5` | Soubor jednoho dne se při této velikosti přesune do jedné zálohy `.old`, takže den nikdy nezabere víc než dvojnásobek. |
| `log.max_file_unit` | `"auto"` | Jednotka, v níž Nastavení ukazuje velikost: `mib`, `gib` (1024 MiB) nebo `auto`. Jen zobrazení: velikost je vždy `max_file_mb` MiB, 1 až 1024. |
| `log.timings` | `true` | Karta Operace gitu v Protokolu aktivity ukazuje, jak dlouho každá operace trvala (`Push - 123 ms`: otevření repozitáře, obnovení, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). Doby měří okno, od požadavku po odpověď daemona, takže zahrnují cestu IPC tam a zpět. Vypnuto skryje doby a záznamy úspěšných operací. Selhání se vypisují vždy. |
| `log.extended` | `false` | „Rozšířené protokolování“: karta Operace gitu vypisuje i operace na pozadí (pravidelné obnovení, které se ptá na stav, auto-fetch) s jejich dobami. Do protokolu aplikace se vždy zapisují na úrovni `debug`. |
| `log.git_timings` | `false` | „Zobrazovat časy gitu v protokolu aktivity“: každé volání gitu z okna se vypíše s backendem, který ho vykonal (`git2`: libgit2, za nímž stojí systémový git pro to, co libgit2 nedělá; `system`: systémový git; `wsl`: git ve WSL), s každým procesem gitu, gitem, který ho spustil (`system git` nebo `wsl`), jeho argumenty a dobou trvání, s časem v procesu, s operací, ke které patří, a s cestou tam a zpět. Každé volání je řádek protokolu aplikace (karta Aplikace v Protokolu aktivity); karta Operace gitu dostane jeden záznam na akci (její volání) a jeden na obnovení po akci (doba od odpovědi na akci po překreslení, rozdělená na čekání, čtení a vykreslení, a pak každé čtení). Doba procesu běží do startu dalšího, takže zahrnuje čtení jeho výstupu. Platí živě. |
| `log.commit_count` | `"system-git"` | Jak stavový řádek zjistí celkový počet v údaji `načteno / celkem`. `"system-git"` spustí `git rev-list --count` (jeden proces, na běžném počítači nejrychlejší: git čte soubor commit-graph). `"libgit2"` počítá uvnitř procesu průchodem libgit2 a nespouští nic: zvolte ho tam, kde je spouštění procesu pomalé; u 50 000 commitů to na pozadí trvá asi 200 ms místo 12 ms, ale žádný proces se nespustí. `"off"` nepočítá nikdy: lišta ukazuje jen načtené commity. Platí živě. Počet omezený cestou vždy používá systémový git. |
| `log.use_mailmap` | `true` | Zobrazí každého autora tak, jak ho pojmenovává `.mailmap` repozitáře (a `mailmap.file`), v Logu, v blame i v historii souboru: daemon se zeptá gitu na `%aN`/`%aE` (systémový backend) nebo použije tytéž soubory sám (backend libgit2), takže odpověď je stejná. Uložené commity se nemění a nic se nepřepisuje. Hledání v Logu podle autora odpovídá jménům tak, jak se zobrazují. Platí živě; Log se znovu načte během svého 2s dotazování. |

Soubory se jmenují `gitpoulpi-YYYY-MM-DD.log` a leží ve složce stavu operačního systému (`~/.local/state/gitpoulpi/logs` na Linuxu; `<cache>\logs` ve Windows a macOS; `<config>/cache/logs` s `GITPOULPI_CONFIG_DIR`). Tokeny, hesla a hlavičky `Authorization` se maskují dřív, než se cokoli zapíše.

## `[search]` (hledání v pracovním prostoru)

Co prohledává `gitpoulpi search` (a jeho nástroj MCP). Podrobnosti: [Pracovní prostory a hledání v CLI](cli-reference.md#pracovní-prostory-a-hledání).

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `search.commit_limit` | `200000` | Commity (nejnovější první, přes každou větev, vzdálenou větev a tag), jejichž zprávy index hledání drží v paměti pro každý repozitář, zhruba 100 bajtů plus zpráva. Delší historie se tu ořízne a odpověď říká, že je `partial`. `0` vypne hledání commitů (větve, tagy, stashe a worktrees se prohledávají dál). Čte se živě: příští hledání změnu respektuje. |

## `[rewrite]` (přepis historie)

Co `gitpoulpi rewrite` a nástroj pro přepis historie chrání. Podrobnosti: [Přepis historie](history-rewrite.md).

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Větve (názvy nebo vzory, kde `*` odpovídá libovolnému textu), které přepis nechá být, pokud už jsou odeslané, dokud je běh nevyjmenuje (`--include-protected BRANCH`; `--include-all-protected` pro push; políčko u každé větve v nástroji). Přidávají se k základním větvím, které `workflow.toml` repozitáře označí jako `protected`. Push přepisu je přeskočí stejně. Je to vlastní pojistka GitPoulpi: o přijetí force push stále rozhoduje ochrana větví u hostitele. Čte se živě: další náhled se změnou řídí. |
| `rewrite.external_scripts` | `["shell"]` | Které jazyky externích skriptů smí pravidlo Skript používat: libovolné z `"shell"` (bash nebo sh; pwsh nebo powershell pro skripty v PowerShellu), `"python"`, `"lua"` (nainstalovaná Lua; vestavěná Lua je vždy zapnutá a záznam nepotřebuje). **Externí skript není v izolaci: běží s vašimi oprávněními.** Jazyk, který není v seznamu, je v nástroji zašedlý a CLI, MCP i daemon ho odmítnou (`scripts_disabled`). I když je v seznamu, externí skript z repozitáře nebo ze sdílené sady se spustí až poté, co mu důvěřujete (`gitpoulpi rewrite script trust FILE` nebo otázka v nástroji); důvěra se váže na hash obsahu skriptu, takže změněný skript se zeptá znovu. Python zapnete úpravou `config.toml` (seznam nelze nastavit přes `config set`): `[rewrite]` a pak `external_scripts = ["shell", "python"]`. Čte se živě. |
| `rewrite.script_timeout_ms` | `5000` | Jak dlouho má externí skript na odpověď u jednoho commitu. Při překročení se ukončí celý strom procesů a přepis selže (`script_failed` s názvem commitu); nic se nepřesunulo. `0` se čte jako výchozí hodnota. Čte se živě. |
| `rewrite.script_timeout_unit` | `"auto"` | Jednotka, v níž Nastavení ukazuje časový limit: `milliseconds`, `seconds` nebo `auto`. Jen zobrazení: limit je vždy `script_timeout_ms` milisekund. Nastavení přijímá 1 až 600000 (deset minut); `0` se stále čte jako výchozí hodnota. Čte se živě. |
| `rewrite.script_total_timeout_s` | `3600` | Jak dlouho smí trvat celý jeden průchod externího skriptu. `0` se čte jako výchozí hodnota. Čte se živě. |
| `rewrite.script_total_timeout_unit` | `"auto"` | Jednotka, v níž Nastavení ukazuje časový limit: `seconds`, `minutes`, `hours` nebo `auto`. Jen zobrazení: limit je vždy `script_total_timeout_s` sekund. Nastavení přijímá 1 až 86400 (den); `0` se stále čte jako výchozí hodnota. Čte se živě. |

## `[updates]` (hledání novějšího vydání)

Co dělá verzový čip v záhlaví okna s novějšími vydáními. Podrobnosti: [Aktualizace](updates.md).

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"` se jednou denně na pozadí zeptá GitHubu, zda existuje novější vydání, a změní verzový čip na `vX.Y.Z k dispozici`. `"auto"` navíc samo stáhne a připraví aktualizaci, pokud sestavení pochází z archivu vydání (před restartem se stále zeptá); u jiného sestavení se chová jako `"notify"`. `"off"` neodešle nikdy žádný požadavek. Platí živě. |
| `updates.channel` | `"stable"` | `"stable"` bere v úvahu jen plná vydání; `"prerelease"` nabízí i kandidáty na vydání (`-rc.1`). Platí živě. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | `owner/name` na github.com, jehož vydání se kontrolují. Dokud je repozitář soukromý, GitHub odpovídá 404, pokud pro github.com není uložen token (Nastavení > Integrace); bez něj kontrola tiše selže a zapíše jeden řádek do protokolu aplikace. |

Správce může v souboru politiky platné pro celý počítač nebo v registru Windows nastavit `mode`, `channel` (jako `release_channel`) a `repo`, plus několik dalších voleb aktualizací. Klíč, který politika nastaví, má přednost před `config.toml` a v Nastavení se zobrazí jako **Nastaveno vaším správcem**. `mode` v politice je strop: můžete zvolit nižší hodnotu, nikdy vyšší. Viz [Podniková distribuce](enterprise-distribution.md#soubor-politiky-a-registr).

## `[privacy]` (citlivé soubory)

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Vzory cest ve stylu gitignore. Vzor bez `/` odpovídá názvu souboru v jakékoli hloubce, vzor s `/` celé cestě (úvodní `/` ho ukotví v kořeni); `*` a `?` zůstávají uvnitř jedné složky, `**` složky překračuje; `!` znovu povolí to, čemu odpovídal dřívější vzor, a vyhrává poslední shoda; velikost písmen se ignoruje. Používá je ochrana přidávání do indexu a `ai.privacy.exclude_sensitive_files`. |
| `privacy.staging_guard` | `true` | Přidání souboru do indexu, který odpovídá vzoru nebo jehož obsah obsahuje rozpoznanou tajnou hodnotu, se nejprve zeptá (TUI), je odmítnuto, pokud není zadáno `--allow-sensitive` (CLI), nebo pokud `mcp.allow_sensitive_staging` nedovolí agentovi předat `allow_sensitive` (MCP). Čtou se textové soubory do 1 MiB každý a 32 MiB celkem; binární soubory se porovnávají jen podle názvu. Viz [Přidávání do indexu a commitování](staging-and-committing.md#citlivé-soubory). |

## `[conflict_prevention]` (seznamy základních větví)

Které větve smí proaktivní detekce konfliktů vzít za základ aktuální větve, je seznam vzorů (viz [Řešení konfliktů při slučování](merge-conflicts.md#prevence-konfliktů)). Seznamy mohou mít názvy a být sdílené; upravuje je Nastavení > Prevence konfliktů.

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `conflict_prevention.default_list` | `""` | Název seznamu, který repozitář používá, když nemá vlastní. Prázdný, nebo název, který žádný seznam nemá, znamená vestavěné `**` (každá větev). Čte se znovu při každé kontrole, takže změna platí pro otevřené repozitáře bez restartu. |
| `conflict_prevention.lists` | žádné | Pojmenované seznamy, každý jako jedna tabulka: `[conflict_prevention.lists.release]` s `patterns = ["origin/release/**", "!origin/release/old"]`. Prázdné `patterns` povolí každou větev. Úprava seznamu platí pro každý repozitář, který ho sleduje. |

Který seznam repozitář sleduje, je v jeho `repo-state.toml` (níže). Pořadí přednosti: vlastní vzory repozitáře, pak pojmenovaný seznam, který sleduje, pak `default_list`, pak `**`.

## `[installation]` (jeden záznam na každé GitPoulpi na tomto počítači)

Jeden `config.toml` může sdílet několik instalací (balíček, vývojová kopie, sestavení přes cargo, rozbalený archiv). Každá se pozná podle své složky (16místné hexadecimální id) a vzhled a názvy si drží ve vlastní `[installation.settings.<id>]`, takže barva ani aliasy jedné instalace nikdy nezmění jinou. Nikdo není hlavní instalací, dokud ji nezvolíte; hlavní vlastní prosté názvy spouštěčů `GitPoulpi` a sdílené klíče `ui.logo_color`, `ui.command_alias` a `ui.command_alias_add`, které čtou starší verze. Zapisuje je GitPoulpi samo (a `set_installation_in_file`), ne `config set`.

| Klíč | Výchozí | Hodnoty a účinek |
|---|---|---|
| `installation.primary` | chybí | Id hlavní instalace. Chybí: žádná. |
| `installation.settings.<id>` | žádná | Jedna tabulka na instalaci: `path` (její složka, obnoví se při přesunu), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (informativní), `name` (název spouštěče, `GitPoulpi (<label>)`, zafixovaný při prvním spuštění), `desktop_name` (název spouštěče desktopového programu; prázdné: `GitPoulpi Desktop`, očíslovaný `GitPoulpi Desktop 2`, když ho už má jiná instalace, počítá se a nikdy se neukládá), `name_with_version` (ve výchozím stavu vypnuto; zapnuto přidá k názvu `<major>.<minor>`, u desktopového programu `GitPoulpi Desktop 1.5`), `logo_color` (barva chobotnice terminálového rozhraní), `desktop_logo_color` (barva chobotnice desktopového programu, vybraná v jeho okně O aplikaci nebo v Nastavení; prázdné: nosí `logo_color`, dokud se barva terminálu poprvé nezmění, pak si drží vlastní: volba jednoho programu nikdy nepřebarví druhý), `command_alias`, `command_alias_add`, `folder_menu_submenu` (prázdné: položka nabídky složek je v kořeni), `env` (prázdné: vlastní id; instalace se stejným názvem sdílejí démony, relace a historii vrácení), `mcp_bind` (prázdné: `mcp.bind`). Prázdná hodnota se vrací k `ui.*` u hlavní instalace, jinak k výchozí hodnotě druhu (vývojová kopie nosí `sun`). |

## `[[sequences]]`

Pojmenované sekvence akcí: seznam příkazů palety spouštěných jeden po druhém
(například Záloha: stage všeho, zpráva od AI, commit, push). Jedna tabulka na sekvenci,
její kroky jako `[[sequences.steps]]`.

```toml
[[sequences]]
id = "backup"                    # the slug: its key in [keybindings.sequence] and its CLI name
name = "Backup"                  # your text, never translated
description = "Stage, commit with an AI message, push"   # optional
scope = "installation"           # installation (default) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # the installation id; set with scope = "installation"

[[sequences.steps]]
run = "stage_all"                # a palette command id

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # a template: ${branch} ${date} (yyyy-mm-dd) ${time} (hh-mm) ${n} (first free number)
open_tab = true
```

| Klíč | Význam |
|---|---|
| `scope` | `installation`: vidí ji jen instalace, jejíž id je `owner`. `machine`: každá instalace sdílející tento `config.toml`. `repo`: uložena v repozitáři v `.gitpoulpi/sequences.toml` (stejný tvar `[[sequences]]`), viditelná jen tam a až poté, co tomu souboru začnete důvěřovat, protože commitnutý soubor jsou cizí příkazy. |
| `steps[].run` | Id příkazu palety, název v snake_case zobrazený v `[keybindings.palette]`. Přijímá se jen pevný seznam povolených: stage, commit, stash push, nová větev / tag, fetch, pull, push (a varianty push na všechny cíle, pull všeho, push tagů), příkazy zprávy od AI a composeru commitů, vytvoření worktree, otevření karty nebo terminálu a force push s lease. Destruktivní příkazy (zahodit, reset, mazání, odebrání worktree, stash drop, přepis historie, ukončení, Nastavení) a jiné sekvence kroky být nemohou. Krok, který tato verze nezná, se v souboru ponechá a nahlásí se. |
| `steps[].pause` | `default`: krok se zastaví na svém obvyklém dialogu, když potřebuje vstup. `always`: zastavit před ním a zeptat se, zda pokračovat. `never`: nikdy se nezastavit; krok pak potřebuje volby, na které by se jeho dialog zeptal (`name` pro novou větev nebo worktree). Force push s lease nemůže být `never`. |
| `steps[].options` | Odpovědi pro jednotlivé kroky: `name` (nová větev, tag, worktree), `branch` (worktree z vybrané větve), `open_tab` (otevřít nový worktree v kartě), `message` (commit), `label` (položka Otevřít v), `profile` (profil agenta). |
| nejvýše 32 kroků | Sekvence má 1 až 32 kroků. |

Neznámé klíče sekvence nebo kroku se při přepisu souboru GitPoulpi ponechají. Duplicitní
id mezi sekvencemi, které vidíte, se nahlásí. Sekvenci přiřadíte klávesu přes
`[keybindings.sequence] <id> = "<chord>"`, například
`backup = "Ctrl+G b"`.
