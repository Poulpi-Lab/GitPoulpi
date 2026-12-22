[English](../../README.md) · **Čeština** · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português (Brasil)](README.pt-BR.md) · [Português (Portugal)](README.pt-PT.md) · [Русский](README.ru.md) · [Svenska](README.sv.md) · [Türkçe](README.tr.md) · [Українська](README.uk.md) · [简体中文](README.zh-CN.md)

# GitPoulpi

<p align="center"><img src="../../assets/logo/gitpoulpi-512.png" alt="Chobotnice GitPoulpi" width="128"></p>

**Git klient pro terminál, který se chová jako desktopová aplikace.**
GitPoulpi nabízí plnohodnotný graf commitů, na který lze klikat, který lze
přetahovat a otevírat pravým tlačítkem, paletu příkazů ovládanou z klávesnice,
jež dosáhne na každou funkci, integraci s hostingy kódu (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket, Gerrit; v cloudu i self-managed) a s issue trackery (Jira, Trello, Linear, YouTrack, Redmine nebo složkou poznámek v Markdownu) a stejné
operace jako skriptovatelné CLI a jako MCP server, takže jej AI agent ovládá
úplně stejně jako vy. GitPoulpi je inspirován GitKrakenem a od základu
přepsán v Rustu: nativní binární soubory, nenáročné na disk i paměť, bez Electronu, bez účtu a bez telemetrie. Běží ve vašem oblíbeném terminálu ([v kterém?](../../docs/user/cs/terminals.md)), protože někteří z nás v něm bydlí. Pro ostatní je tu [GitPoulpi Desktop](../../docs/user/cs/desktop.md): stejný klient ve vlastním nativním okně.

![GitPoulpi zobrazující graf commitů s větvemi, tagy a stashem, vlevo postranní panel Refs a vpravo rozpracované změny s formulářem commitu](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/hero.png)

- **Myš a klávesnice zcela rovnocenně.** Klikejte, dvakrát klikejte, otevírejte
  pravé tlačítko a přetahujte refs na commity; nebo stiskněte `Ctrl+P` a
  napište, co chcete. Každé gesto myši má klávesový protějšek a každý příkaz je
  v paletě.
- **Skutečný graf commitů.** Větve, merge, tagy, stashe i pracovní kopie v
  jednom posouvaném Logu, vykreslené jako pixely v terminálech, které to
  umějí, a jako znaky všude jinde. Mnoho tmavých i světlých barevných motivů,
  avatary autorů, hledání.
- **Přesný stage.** Přidejte do stage, odeberte ze stage nebo zahoďte soubor,
  složku, hunk či jediný řádek přímo z diffu. V jednom sloupci nebo vedle
  sebe, s minimapou.
- **Bezpečné úpravy historie.** Upravte libovolný commit (zprávu, autora,
  data), proveďte interaktivní rebase s kontrolní obrazovkou, přepište mnoho
  commitů najednou s náhledem a jedním vrácením, proveďte cherry-pick několika
  commitů, fast-forward, vytvářejte worktrees a patche.
- **Zabudované hostingové služby a issue trackery.** Procházejte, stahujte (checkout) a vytvářejte pull a merge requesty (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket) a kontrolujte změny v Gerritu. Procházejte a vytvářejte issues, work items a karty (také Jira, Trello, Linear, YouTrack, Redmine a lokální poznámky v Markdownu), chcete-li, na tabuli Kanban. Klonujte ze svého účtu a spravujte klíče SSH.
- **CLI a MCP pro agenty.** `gitpoulpi <příkaz> --json` pokrývá vše, co dělá
  rozhraní, a `gitpoulpi mcp serve` to nabízí jako nástroje MCP. Jeden démon na
  pozadí pro každý repozitář udržuje všechna rozhraní živá a synchronizovaná.
- **Volitelná AI, nikdy povinná.** Ve výchozím stavu vypnutá a bez účtu:
  použijte vlastní API klíč nebo lokální agentní CLI, například `claude -p`.
  Generujte zprávy commitů, vysvětlujte změny, pište popisy pull requestů,
  rozdělte rozpracované změny do několika commitů a nechte si navrhnout pravidla
  pro přepis historie.
- **Git LFS, submoduly, worktrees, patche, blame a historie souboru, diffy
  obrázků, zabudovaný editor.**

## Snímky obrazovky

| | |
|---|---|
| ![Graf Logu s paletou drah Material a zapnutým podbarvením řádků](../../docs/user/images/theme-material.png) **Graf commitů**, zde s paletou drah Material a podbarvením řádků. | ![Diff změněného souboru s tlačítky Stage hunk a Zahodit hunk u každého hunku](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/diff.png) **Diff** se stage a zahozením po hunku nebo po řádku. |
| ![Paleta příkazů filtrovaná na slovo stash](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/palette.png) **Paleta příkazů** (`Ctrl+P`) dosáhne na každý příkaz. | ![Editor commitů navrhující čtyři commity pro rozpracované změny, připravené ke kontrole](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/composer.png) **Editor commitů** dá ke kontrole commity navržené AI, než se cokoli commitne. |
| ![Nabídka pravého tlačítka u commitu s akcemi cherry-pick, revert, reset, rebase, větev a tag](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/context-menu.png) **Pravé tlačítko** na čemkoli otevře jeho akce. | ![Stránka AI v Nastavení s profily, instrukcemi pro jednotlivé akce a přepínačem zapnutí](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/settings-ai.png) **Nastavení** s hledáním, včetně volitelné stránky AI. |

Další obrázky s vysvětlením najdete v [uživatelské dokumentaci](../../docs/user/cs/README.md).

## Instalace

Potřebujete systémový `git`; `git-lfs` je volitelný.

### Linux a macOS (`install.sh`)

```
curl -fsSL https://github.com/Poulpi-Lab/GitPoulpi/releases/latest/download/install.sh | sh
```

### Homebrew (macOS, Linux)

```
brew install Poulpi-Lab/gitpoulpi/gitpoulpi
```

### apt (Debian, Ubuntu)

```
sudo install -d /etc/apt/keyrings
curl -fsSL https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi-archive-keyring.gpg | sudo tee /etc/apt/keyrings/gitpoulpi.gpg >/dev/null
sudo curl -fsSL -o /etc/apt/sources.list.d/gitpoulpi.sources https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi.sources
sudo apt update && sudo apt install gitpoulpi
```

### Scoop (Windows)

```
scoop bucket add gitpoulpi https://github.com/Poulpi-Lab/scoop-gitpoulpi
scoop install gitpoulpi
```

### Instalátor pro Windows

Stáhněte `gitpoulpi-<version>-x86_64-pc-windows-msvc-setup.exe` z
[nejnovějšího vydání](https://github.com/Poulpi-Lab/GitPoulpi/releases/latest) a
spusťte jej. Pro správce je k dispozici MSI:

```
msiexec /i gitpoulpi-<version>-x86_64-pc-windows-msvc.msi /qn
```

### Docker

```
docker pull poulpilab/gitpoulpi
```

Viz [Spuštění v Dockeru](../user/cs/docker.md).

### cargo

```
cargo binstall gitpoulpi-cli          # prebuilt
cargo install --locked gitpoulpi-cli  # compiles
```

### Archiv vydání

Stáhněte jej z
[nejnovějšího vydání](https://github.com/Poulpi-Lab/GitPoulpi/releases/latest),
rozbalte jej a postupujte podle `INSTALL.txt` uvnitř.

### Ze zdrojových kódů

```
git clone https://github.com/Poulpi-Lab/GitPoulpi.git
cd GitPoulpi
cargo build --release
```

Vlastní archiv vydání, menší vlastní sestavení a poznámky pro jednotlivé systémy:
[docs/user/cs/installation.md](../user/cs/installation.md) a
[docs/user/cs/custom-builds.md](../user/cs/custom-builds.md).

## Rychlý start

```
cd path/to/your/repository
gitpoulpi
```

- `?` otevře nápovědu se všemi klávesami a gesty, `Ctrl+P` paletu příkazů,
  `Ctrl+,` Nastavení, `q` program ukončí.
- Kliknutím na commit zobrazíte jeho změny; kliknutím na horní řádek Logu
  (rozpracované změny) můžete přidávat soubory do stage a commitovat.
- V terminálu, který to podporuje (kitty, Ghostty, WezTerm, iTerm2 (a také Windows Terminal a foot přes sixel)), se graf
  kreslí jako pixely. V ostatních (běžná konzole Windows, tmux) se
  automaticky přepne na znaky.

Postup krok za krokem je v části [První kroky](../../docs/user/cs/getting-started.md)
a [prohlídka rozhraní](../../docs/user/cs/interface-tour.md) pojmenovává každou oblast
obrazovky.

```
gitpoulpi --json status            # the CLI, scriptable
gitpoulpi --json log --limit 20
claude mcp add gitpoulpi -- gitpoulpi mcp serve   # give an AI agent the same tools
```

AI je volitelná a ve výchozím stavu vypnutá: vlastní AI GitPoulpi zapnete v
*Nastavení > AI* ([AI asistence](../../docs/user/cs/ai.md)); externímu agentovi
dovolíte GitPoulpi ovládat přes [MCP a agenty](../../docs/user/cs/mcp-and-agents.md)
(oprávnění, každý nástroj) a skill agenta
[`skills/gitpoulpi/SKILL.md`](../../skills/gitpoulpi/SKILL.md).

## Dokumentace

Kompletní uživatelská dokumentace začíná na **[docs/user/cs/README.md](../../docs/user/cs/README.md)**:

| | |
|---|---|
| [První kroky](../../docs/user/cs/getting-started.md) | Instalace, otevření repozitáře, první commit |
| [Prohlídka rozhraní](../../docs/user/cs/interface-tour.md) | Každá oblast okna s názvem |
| [Práce s Logem](../../docs/user/cs/log-and-history.md) | Graf, refs, větve, tagy, stashe, rebase, cherry-pick |
| [Stage a commit](../../docs/user/cs/staging-and-committing.md) | Stav, diff, hunky a řádky, editor commitů, editor |
| [Nastavení](../../docs/user/cs/settings.md) | Každá stránka a volba Nastavení |
| [AI asistence](../../docs/user/cs/ai.md) | Nastavení zabudované AI, každá akce AI, soukromí |
| [Hostingové služby a issue trackery](../../docs/user/cs/hosting-integration.md) | GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket, Gerrit, Jira, Trello, Linear, YouTrack, Redmine: tokeny, propojení repozitáře, pull a merge requesty |
| [CLI](../../docs/user/cs/cli-reference.md) a [MCP](../../docs/user/cs/mcp-and-agents.md) | Skriptování, nebo ovládání agentem (oprávnění, každý nástroj) |
| [Klávesové zkratky](../../docs/user/cs/keybindings.md) (a každý příkaz palety), [myš](../../docs/user/cs/mouse-and-gestures.md), [konfigurace](../../docs/user/cs/config-reference.md), [LFS](../../docs/user/cs/lfs.md), [zpět](../../docs/user/cs/undo-redo.md), [řešení potíží](../../docs/user/cs/troubleshooting.md) | Reference a nápověda |

Vývojáři: [CLAUDE.md](../../CLAUDE.md) a `docs/architecture/overview.md` popisují
crates a návrh; [CHANGELOG.md](../../CHANGELOG.md) uvádí, co je v jednotlivých
vydáních.

## Licence

[MIT](../../LICENSE).

## Poděkování a licence třetích stran

GitPoulpi staví na open-source knihovnách a používá barevné hodnoty z publikovaných motivů. Jejich licence a poděkování, včetně autorů motivů, jsou v [THIRD-PARTY-LICENSES.txt](../../THIRD-PARTY-LICENSES.txt). Soubor je součástí každého vydání; zobrazí ho také okno O aplikaci a příkaz `gitpoulpi licenses`.

## Ochranné známky

GitKraken je ochranná známka svého příslušného vlastníka. GitPoulpi je nezávislý projekt, který není s tímto vlastníkem spojen ani jím schválen či sponzorován; název je uveden pouze pro popis kompatibility a inspirace.
