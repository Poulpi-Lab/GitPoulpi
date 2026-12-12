[English](../config-reference.md) · **Čeština** · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Referenční příručka konfigurace

Který konfigurační soubor obsahuje co, kde soubory jsou a jak se volí hodnota. Každý klíč, jeho výchozí hodnotu a účinek najdete na stránce jeho souboru: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) a [`desktop.toml`](desktop-toml.md). Soubor je jen
zřídka potřeba upravovat ručně: [obrazovka Nastavení](settings.md) (`Ctrl+,`) je
zapisuje při každé vaší změně a totéž dělá `gitpoulpi config set`.

## Dva soubory: `config.toml` a `tui.toml`

Nastavení jsou ve dvou souborech téže složky.

| Soubor | Co obsahuje |
|---|---|
| `config.toml` | Vše, co je společné každému způsobu používání GitPoulpi: repozitáře, účty a integrace, chování gitu, AI, MCP, aktualizace, instalace, externí nástroje a těch pár klíčů `[ui]`, které jsou uvedeny v části [`[ui]` v `config.toml`](config-toml.md#ui-v-configtoml). |
| `tui.toml` | Nastavení rozhraní terminálového UI: většina `[ui]` (motiv, rozvržení, sloupce, zobrazení diffu a obrázků, jazyk, volby myši a terminálu, ...), celá tabulka `[keybindings]` a `merge.side_by_side_min_width`. Jsou uvedeny v částech [`[ui]` v `tui.toml`](tui-toml.md#ui-v-tuitoml), [`[keybindings]`](tui-toml.md#keybindings) a [`[merge]`](tui-toml.md#merge). |

[GitPoulpi Desktop](desktop.md) má třetí soubor, [`desktop.toml`](desktop-toml.md), ve stejné složce:
vlastní kopii klíčů `[ui]` patřících každému rozhraní a `[keybindings]` a k tomu několik vlastních
klíčů (velikost okna, přiblížení, panel nabídek). Nikdy nečte ani nezapisuje `tui.toml`. Viz
[Nastavení: jeden sdílený soubor, jeden soubor pro každé rozhraní](desktop.md#nastavení-jeden-sdílený-soubor-jeden-soubor-pro-každé-rozhraní).

- **Jak `tui.toml` vznikne.** GitPoulpi ho vytvoří samo, jako kopii nastavení
  rozhraní nalezených v `config.toml`: při spuštění terminálového UI, pokud
  `config.toml` existuje, nebo při první změně nastavení rozhraní.
  `config.toml` se tím nikdy nemění.
- **Jakmile existuje, je jediným zdrojem** pro klíče, které vlastní. Klíč, který
  neuvádí, má výchozí hodnotu, ne hodnotu, kterou o něm může starý `config.toml`
  ještě nést. Chcete-li takový klíč vynulovat, odstraňte ho z `tui.toml`.
- **Starší GitPoulpi** nainstalované vedle tohoto dál čte svůj vlastní úplný
  `config.toml`. Nastavení, které pak změníte ve starší verzi, novější nepřevezme,
  a naopak.
- **V kterém souboru klíč je.** `gitpoulpi config get <key>` vypíše soubor v poli
  JSON `file` (s `--json`), `gitpoulpi config set <key> <value>` zapisuje do něj
  a `gitpoulpi config path` vypíše `path` (`config.toml`) a `tui_file`
  (`tui.toml`). `gitpoulpi config get`, `set` a proměnné `GITPOULPI_UI_*`
  ponechávají stejné názvy klíčů (`ui.theme`), ať klíč drží kterýkoli soubor;
  proměnná stále vyhrává nad oběma soubory.
- **Instalace.** Vzhled jiné než hlavní instalace zůstává v jejím záznamu
  `[installation.settings.<id>]` v `config.toml` (viz
  [`[installation]`](config-toml.md#installation-jeden-záznam-na-každé-gitpoulpi-na-tomto-počítači)).

## Kde je a jak se hodnota vybírá

| | |
|---|---|
| Soubor | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS) a vedle něj `tui.toml` a `desktop.toml`. `gitpoulpi config path` je vypíše. |
| Jiná složka | `GITPOULPI_CONFIG_DIR=<dir>` přesune celou konfigurační složku (soubory, `sessions/`, soubory s porty daemona): přenosná instalace, test nebo agent držený stranou od vašeho nastavení. |
| Přednost | vestavěná výchozí hodnota, pak `config.toml` (`tui.toml` pro klíče, které vlastní), pak proměnná `GITPOULPI_*`, pak přepínač příkazové řádky. Vyhrává nejvyšší. Chybná hodnota (překlep ve volbě v souboru, špatná proměnná) je chyba, nikdy se tiše neignoruje. |
| Proměnné | Klíč napište velkými písmeny a tečky změňte na podtržítka: `general.auto_prune` je `GITPOULPI_GENERAL_AUTO_PRUNE`. Jen pro klíče, které GitPoulpi skutečně čte (ne ty označené *nepoužívá se* na stránkách [`config.toml`](config-toml.md) a [`tui.toml`](tui-toml.md), ani seznamy jako `ui.log_columns_hidden`). |
| Přepínače | `--backend git2\|system` nastaví hlavní backend gitu (`git_backend.main`) daemona, kterého tento příkaz spustí, bez ohledu na to, co říkají soubory. |
| Tokeny a klíče | Nikdy v tomto souboru. Tokeny hostingu a klíče API AI jdou do systémového credential helperu (Git Credential Manager, libsecret / `pass`, Keychain); soubor obsahuje jen odkaz (`token_ref`). Bez helperu uložení tokenu selže se zprávou a token vydrží jen po dobu relace. |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set` udržuje soubor řídký (jen klíče, které někdo nastavil) a zachovává
klíče, na které se neptáte, ale zahazuje komentáře. Odmítá seznamy a celé
tabulky, kromě `keybindings.*` (více akordů oddělených mezerami; prázdné zruší
vazbu). `[[profiles]]`, `[[integrations]]` a `[[ai.profiles]]` upravujte v
Nastavení nebo ručně.

## Nastavení pro jednotlivé repozitáře: `.gitpoulpi/repo-state.toml`

Uloženo uvnitř repozitáře; složka ignoruje sama sebe (`.gitignore` s `*`), takže
se nikdy nezobrazí jako změna. Zapisuje ji TUI a CLI; upravovat ji je potřeba
zřídka.

| Klíč | Co to je | Nastavuje se |
|---|---|---|
| `[preferences] encoding` | Zde přepíše `git.default_encoding` | Nastavení > Git a kódování |
| `[preferences] lfs_enabled` | Zde přepíše `git.lfs_enabled` | Nastavení > Git a kódování |
| `[preferences.git_backend]` | `main` a `[preferences.git_backend.operations]`: vlastní volby backendu gitu tohoto repozitáře, ve tvaru [`[git_backend]`](config-toml.md#git_backend-která-implementace-dělá-práci-gitu); mají přednost před globálními | Nastavení > Git a kódování (**Backend gitu**, ten hlavní) |
| `[preferences] profile` | Id z `[[profiles]]`, které zde podepisuje commity; chybějící znamená `general.active_profile` | výběr profilu na panelu nástrojů, **Repozitář: Změnit profil...** |
| `[preferences] autocrlf`, `eol` | *Zatím se nepoužívá* | Nastavení > Git a kódování |
| `[preferences] push_after_commit` | Po každém commitu poslat větev do jejího upstreamu (bez záznamu vypnuto) | Nastavení > Nastavení repozitáře > Commit |
| `[preferences] skip_hooks_by_default` | Formulář commitu začíná se zaškrtnutým Přeskočit hooky (bez záznamu vypnuto) | Nastavení > Nastavení repozitáře > Commit |
| `[preferences] squash_merge` | Merge lokální větve dělá squash: přidá do indexu, bez merge commitu (bez záznamu vypnuto) | Nastavení > Nastavení repozitáře > Možnosti merge |
| `[preferences] template_apply`, `template_strip_comments` | Předvyplnit prázdný formulář commitu šablonou; při commitu odstranit řádky komentářů `#` (obojí bez záznamu vypnuto) | Nastavení > Nastavení repozitáře > Šablona zprávy |
| `[preferences] conflict_detection` | Proaktivní detekce konfliktů pro tento repozitář; bez záznamu platí `general.conflict_detection` | Nastavení > Nastavení repozitáře > Prevence konfliktů |
| `[preferences] conflict_base_branches` | Vlastní vzory Základních větví repozitáře, jeden na řádek (dál se používají jako **Vlastní seznam**) | Nastavení > Nastavení repozitáře > Prevence konfliktů |
| `[preferences] conflict_base_source` | Odkud Základní větve pocházejí: `default` (globální výchozí seznam), `list` (`conflict_base_list`) nebo `own` (`conflict_base_branches`). Bez záznamu: vlastní vzory, pokud nějaké jsou, jinak výchozí | Nastavení > Nastavení repozitáře > Prevence konfliktů |
| `[preferences] conflict_base_list` | `[conflict_prevention.lists.<name>]`, který tento repozitář sleduje, když je zdrojem `list`; smazaný seznam se vrátí k výchozímu | Nastavení > Nastavení repozitáře > Prevence konfliktů |
| `commit-template.txt` (soubor vedle `repo-state.toml`) | Šablona commitu; ukazuje na ni `commit.template` gitu | Nastavení > Nastavení repozitáře > Šablona zprávy |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: instrukce AI tohoto repozitáře | Nastavení > Nastavení repozitáře > AI |
| `[preferences.ai_overrides.<action>]` | `profile`, `instructions` pro jednu akci zde | Nastavení > Nastavení repozitáře > AI |
| `[preferences] merge_fast_forward` | Přepíše zde `git.merge_fast_forward`: `never`, `allowed` nebo `only` | Nastavení > Nastavení repozitáře > Možnosti merge |
| `[preferences] default_push_targets` | Remotes, na které nová větev také pushuje; zkopírují se do větve, až poprvé dostane upstream | Nastavení > Nastavení repozitáře > Git a kódování; viz [Několik remote](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | Vlastní hodnoty tohoto repozitáře pro klíče `[ai.review]` a `[ai.hosting_reply]`; chybějící klíče dědí globální | Nastavení > Nastavení repozitáře > AI |
| `hosting_post_as`, `hosting_identity` | Jméno, pod kterým se zde vaše zprávy odesílají hostiteli (přepisuje `general.hosting_post_as`), a login, který se GitPoulpi naučí z první zprávy odeslané botovým tokenem, když žádný není nastaven | Nastavení > Nastavení repozitáře > SSH a přihlášení; viz [Konverzace](conversations.md#odesílání-jako) |
| `assignment_blocked` | V issues a pull requestech tohoto repozitáře nelze z GitPoulpi nikomu nic přiřadit | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | Štítky, které jsou sloupci tabule issues u hostitele bez workflow, v pořadí tabule | tlačítko **Sloupce** tabule |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Co jste naposledy přečetli v každé konverzaci (zbytek je nepřečtený), zda se zobrazují systémové události, a komentáře, které tato instalace odeslala (ty smí bot upravit nebo smazat) | zapisuje pohled konverzace |
| `reviews` | Místní stav revize v aplikaci pro každý požadavek: čekající komentáře, zobrazené soubory | zapisuje pohled revize |
| `default_remote` | Remote, který používají jednoklikové Push/Pull/Fetch | nabídka remote, `gitpoulpi remote default <name>` |
| `hosting_integration` | Zde připnutý profil `[[integrations]]` | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | Projekt poskytovatele, který čtou seznamy PR / issues, jako `{ integration, project, filter }`. `filter` je volitelný: další klauzule v syntaxi poskytovatele (fragment JQL Jiry, podmínka WIQL Azure, názvy seznamů Trella) připojená přes AND k dotazu na seznam; GitHub a GitLab ji ignorují. | sekce postranního panelu, `gitpoulpi hosting link` |
| `ref_visibility` | Skryté / solo refs | postranní panel Refs, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Remotes skryté v grafu jako celek (každá větev, i ty načtené později) | ⊙ a nabídka remote, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Sbalené sekce postranního panelu a složky větví a tagů. `[folds]` obsahuje také `status_folders` (sbalené složky stromů souborů Unstaged / Staged) a `commit_folders` (sbalené složky stromu změněných souborů commitu, stejné pro každý commit), každé omezené na 500 cest, nejstarší se zahazují první | postranní panel, stromy souborů |
| `pending_auto_stash` | Stash, který GitPoulpi vytvořil a nevrátil | zapisuje daemon; viz [Auto-stash](log-and-history.md#auto-stash) |

## Další proměnné prostředí

| Proměnná | Účinek |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Konfigurační složka (viz výše). |
| `GITPOULPI_TOKEN_<ID>` | Token hostingu pro profil `<ID>`, nad uloženým (CI, jednorázové použití). |
| `GITPOULPI_GIT` | Spouštěný program `git` (výchozí: `git` na `PATH`; ve Windows skutečný `mingw64\bin\git.exe` za zástupcem `cmd\git.exe` z Git for Windows, což ušetří jeden proces na volání). |
| `GITPOULPI_LANG=fr` | Jazyk rozhraní, nad `ui.language` (libovolná hodnota `ui.language`; `qps` je pseudo-locale pro překladatele). Neznámá nebo prázdná hodnota se ignoruje. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Žádné obrázky vůbec, ať konfigurace říká cokoli. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Nápovědy k rozlišení obrázku (velikost buňky v pixelech; nadvzorkování, výchozí 2, `1` šetří CPU). |
| `GITPOULPI_NO_BROWSER=1` | Nikdy nespouštět webový prohlížeč (URL se stále zobrazí). |
| `GITPOULPI_TIMING=1` | Zapisovat časování požadavků do `gitpoulpi-timing.log` v dočasné složce (zprávy o výkonu). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | Nečekat na Enter po ukončení TUI s chybou. |
