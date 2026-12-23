[English](../desktop.md) · **Čeština** · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop je GitPoulpi ve vlastním nativním okně. Není to samostatný
produkt: má stejné funkce, stejné názvy, stejnou paletu příkazů a stejné
klávesové zkratky jako terminálové UI a komunikuje se stejným procesem na pozadí
pro každou relaci. Změna provedená z desktopového okna, z terminálového UI, z
CLI nebo AI agentem (MCP) se proto okamžitě projeví i v ostatních.

Vše ostatní v této dokumentaci platí i pro desktopové okno. Tato stránka uvádí
jen to, co je pro něj specifické: jak ho získat, kde jsou jeho nastavení, jaké
desktopové konvence přidává a těch několik terminálových funkcí, které
vynechává. Kde se gesto nebo obrazovka opravdu liší, nesou ostatní stránky
krátkou poznámku **Desktop** s odkazem sem.

## Co přidává k terminálovému UI

![Desktopové okno nad repozitářem: postranní panel Refs, graf commitů a pracovní změny s formulářem commitu](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/desktop-main.png)

Okno zachovává rozvržení terminálového UI (karty, panel nástrojů, postranní
panel Refs, Log, pravý panel, stavový řádek) a všechny příkazy a přidává
konvence desktopové aplikace:

- **Panel nabídek**: Soubor, Úpravy, Zobrazení, Repozitář, Větev, Git, Hosting,
  Nástroje a Nápověda. Každá položka je příkazem palety a vpravo ukazuje svou
  klávesovou zkratku; příkazy jedné skupiny jsou v podnabídce, která se otevře
  vedle. Položka, kterou teď nelze spustit, je ztlumená, a když na ní necháte
  ukazatel, řekne důvod. Ve výchozím stavu je panel skrytý, dokud nestisknete
  `Alt` nebo `F10`; `Alt` + podtržené písmeno otevře nabídku přímo. **Nastavení
  > Vzhled > Panel nabídek** ho nechá vždy viditelný, nebo ho nezobrazí nikdy.
  Sloupec zkratek ukazuje jen kombinace kláves: příkaz dostupný jen na jednom
  místě (klávesa karty správy, dvojklik) tam nemá nic, a když na něm necháte
  ukazatel, řekne kde.
- **Přiblížení**: `Ctrl+Plus`, `Ctrl+Minus` a `Ctrl+0` (také na numerické
  klávesnici) mění velikost textu celého okna; nabídka Zobrazení a paleta mají
  stejné řádky. **Nastavení > Vzhled > Přiblížení (%)** ho nastaví od 50 do
  300.
- **Myš všude**, se systémovými tvary ukazatele: ruka nad ovládacími prvky,
  textový kurzor (I) všude, kde tažení vybírá text, tvary pro změnu velikosti
  na oddělovačích a okrajích sloupců. Nic nezávisí na podpoře terminálu.
- **Přetahování**: refy na refy, soubory mezi seznamy Unstaged a Staged, řádky
  plánu rebase a seznamů v Nastavení, karty nástěnky mezi sloupci. To, co
  přenášíte, sleduje ukazatel jako svá vlastní vybledlá kopie: tatáž pilulka
  refu, řádek, karta nebo záhlaví sloupce.
- **Dialogy, které lze přesouvat a měnit jejich velikost**: dialog přetáhnete
  za jeho záhlaví, velikost větších změníte za kterýkoli ze čtyř okrajů a čtyř
  rohů a dvojklik na záhlaví vrátí dialog na jeho vlastní velikost a místo.
  Klávesová obdoba je stejná jako v terminálovém UI (`Ctrl+N` a pak `m`). Viz
  [Přesun a změna velikosti dialogů](mouse-and-gestures.md#přesun-a-změna-velikosti-dialogů).
- **Výběr textu** myší v diffu, ve zprávě commitu v detailech commitu a v
  editoru, kopírovaný do systémové schránky pomocí `Ctrl+C` (nebo `y` v diffu).
- **Tlačítka okna v záhlaví**: minimalizovat, maximalizovat a zavřít a tlačítko
  **Paleta** hned vlevo od Globálního hledání, které otevře paletu příkazů
  (`Ctrl+P`); řádek karet si nechává seznam karet `…`, ale nemá tlačítko `⌘`.
- **Vlastní písma**: písmo rozhraní i neproporcionální písmo jsou vestavěná v
  programu, takže pro ikony není potřeba žádný Nerd Font ani písmo s emoji. Pět
  částí okna (rozhraní, Log, postranní panel, podrobnosti, kód) může mít každá
  vlastní rodinu, velikost a tloušťku.
- **Obrázky kreslené oknem**: graf commitů, avatary autorů a zobrazení obrázků
  nepotřebují žádný grafický protokol terminálu.

![Panel nabídek zobrazený klávesou F10 s otevřenou nabídkou Git: každá položka se svou zkratkou, položky, které teď nelze spustit, jsou ztlumené](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/desktop-menu-bar.png)

Zůstává stejný důraz na klávesnici: `?` vypíše všechny klávesy, `Ctrl+P` najde
každý příkaz, `Ctrl+,` otevře Nastavení.

![Paleta příkazů filtrovaná na „stage“](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/desktop-palette.png)

## Jak ho získat

Každé vydání obsahuje GitPoulpi Desktop vedle terminálového produktu, se
stejnou verzí: archiv vydání pro každý systém (Windows x86_64, Linux x86_64,
macOS na Apple silicon i Intel), instalátor pro Windows a MSI, `install.sh
--product desktop` pro Linux a macOS a balíček `gitpoulpi-desktop` pro
Chocolatey, Scoop, apt a Homebrew (cask), `GitPoulpi.GitPoulpiDesktop` pro
winget a `gitpoulpi-desktop-bin` v AUR. Tabulka a postup jsou v
[Instalaci](installation.md#gitpoulpi-desktop). Každý z nich instaluje okno s
vlastní kopií programu `gitpoulpi`, vedle terminálové instalace (nikdy přes
ni), a aktualizuje se vlastním kanálem stejně jako terminálový produkt (viz
[Aktualizace](updates.md)).

Potřebujete totéž co terminálové UI (systémový `git` 2.34 nebo novější, viz
[Co potřebujete](installation.md#co-potřebujete)), kromě terminálu a Nerd
Fontu.

### Z crates.io

S aktuálním stabilním toolchainem Rustu:

```
cargo install --locked gitpoulpi-desktop
```

Tím se program `gitpoulpi-desktop` zkompiluje do složky `bin` nástroje Cargo.
Nic dalšího vedle sebe nepotřebuje: okno si samo spustí svůj proces na pozadí.
Spouštěče terminálového UI v jeho Nastavení hledají `gitpoulpi` ve stejné
složce; `cargo install --locked gitpoulpi-cli` ho tam nainstaluje. Na Linuxu
potřebuje sestavení vývojové soubory xcb a xkbcommon (Debian a Ubuntu:
`libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
libfontconfig-dev`). Pro aktualizaci spusťte stejný příkaz znovu; panel
aktualizací ho ukáže, když vyjde nové vydání.

### Sestavení ze zdrojového kódu

Potřebujete také aktuální stabilní toolchain Rustu. Pak v klonu repozitáře:

```
cd desktop
cargo build --release
```

Program je `desktop/target/release/gitpoulpi-desktop` (`.exe` ve Windows). Z
kořene klonu udělá `./build-desktop.sh` (Windows: `build-desktop`) totéž a vypíše
jeho velikost; `build-desktop-opti` a `build-desktop-custom` vytvoří
optimalizované a vlastní sestavení (viz
[Vlastní sestavení](custom-builds.md#desktopové-okno)).
První sestavení kompiluje sadu nástrojů grafického rozhraní a trvá několik
minut. Desktopový kód má vlastní pracovní prostor Cargo v `desktop/`, takže není
součástí sestavení kořenové složky. Program sestavený ze zdrojů se sám
neaktualizuje (viz [Aktualizace](updates.md)).

## První spuštění

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (nebo `--repo PATH`, zápis z terminálového UI) je repozitář nebo
  složka uvnitř něj; bez něj aktuální složka. Která karta se otevře, se řídí
  stejnými pravidly jako v terminálovém UI (nastavení **Karta při spuštění** v
  [Nastavení > Obecné](settings.md#obecné)).
- Jedno okno: nové spuštění desktopu, když je otevřené některé z jeho oken (z
  terminálu, aliasu příkazu nebo zástupce), otevře složku jako kartu tohoto
  okna, zobrazí kartu, pokud už je složka otevřená, přenese okno do popředí a
  skončí. Spuštění ze zástupce nebo ze složky mimo jakýkoli repozitář jen
  přenese okno do popředí. **Použít otevřené okno** (Nastavení > Spouštěč,
  [`ui.reuse_window`](desktop-toml.md#ui-v-desktoptoml), ve výchozím stavu
  zapnuto) toto chování vypne: každé spuštění pak otevře vlastní okno.
- `-a`, `--add [PATH]` otevře PATH (výchozí: aktuální složka) jako kartu
  otevřeného okna, i když je **Použít otevřené okno** vypnuto; když žádné okno
  otevřené není, spustí nové s touto složkou. `--no-raise` nechá okno, kde je,
  `--new-window` jednorázově otevře vlastní okno.
- `-s`, `--session NAME` se připojí k jiné pojmenované relaci, stejně jako
  `--session` u CLI (viz [Referenční příručka CLI](cli-reference.md)); s
  některou z voleb výše se použije jen okno této relace.
- `--theme`, `--lane-theme` a `--lang` přepíšou motiv, barevnou paletu grafu a
  jazyk jen pro toto spuštění. `-h` vypíše volby, `-V` verzi; neznámá volba je
  odmítnuta i se seznamem voleb.
- `--shortcut install|remove [launcher|desktop|startmenu]` vytvoří nebo odebere
  zástupce okna, přesně jako **Nastavení > Spouštěč**, a skončí bez otevření
  okna. Používají ho instalátory; `launcher` (výchozí) je nabídka aplikací,
  nabídka Start nebo Aplikace.
- Na macOS se otevření balíčku `GitPoulpi Desktop.app` z Finderu nebo z Docku
  počítá jako spuštění ze zástupce (`--launcher`).

Ve Windows se okno přenese do popředí. V Linuxu požádá desktopové prostředí,
aby ho přeneslo do popředí; podle prostředí se okno přenese do popředí, nebo
se jen označí jako vyžadující pozornost. Používají se jen okna desktopu:
otevřené terminálové UI kartu nikdy nedostane.

Desktopové okno nepotřebuje žádný jiný program GitPoulpi: proces relace na
pozadí spustí samo, když žádný neběží. Desktop a terminálové UI jsou dva
samostatné programy, každý s vlastními procesy na pozadí, takže žádný z nich
nenajde, nepřenese do popředí ani nezastaví ten druhý, a to ani tehdy, když
oba pocházejí z jedné instalace nebo z jedné kopie zdrojového kódu. CLI
`gitpoulpi` nebo AI agent spuštěný z desktopového okna (terminál nebo agent,
který okno otevře) se připojí k relaci desktopu, takže to, co agent dělá, se
ukáže v okně; spuštěné jinde pracují s relacemi terminálového UI.

## Položka spouštěče

**Nastavení > Spouštěč** funguje jako v terminálovém UI (viz
[Nastavení](settings.md#spouštěč)), s jedním rozdílem: zástupci vytvoření z
desktopového okna spouštějí desktopové okno. **Spouštěč: Vytvořit zástupce** a
**Spouštěč: Vytvořit zástupce na ploše** zapíšou vlastní položku desktopového
programu s názvem `GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` pro program
sestavený z klonu zdrojů, s číslem na konci, když už tento název nese jiná
instalace; řádek **Název spouštěče** v **Nastavení > Spouštěč** ji přejmenuje)
do spouštěče aplikací nebo nabídky Start a na plochu. Položka spouští
`gitpoulpi-desktop --launcher` přímo, bez terminálu, takže se na ni vztahuje
**Karta při spuštění ze spouštěče**. Její soubory mají vlastní názvy, takže
zástupců terminálového UI se nikdy nedotkne. V Linuxu nese položka třídu okna
(`gitpoulpi-desktop`), takže dok pod ní okno seskupí. Stejně jako položka
terminálového UI se i tato při každém spuštění sama přizpůsobí přesunutému
programu nebo nové barvě chobotnice. Desktopový program má vlastní barvu
chobotnice: nastavuje ji řádek **Barva chobotnice** v jeho Nastavení a jeho okno
„O aplikaci GitPoulpi“ (`desktop_logo_color`) a barva terminálového UI ani barva
desktopu nikdy nezmění tu druhou.

Aliasy příkazů, položka v PATH a nabídka **Otevřít v GitPoulpi** ve správci
souborů patří k instalaci a spouštějí terminálové UI, stejně jako při
vytvoření z Nastavení terminálového UI.

## Nastavení: jeden sdílený soubor, jeden soubor pro každé rozhraní

Desktopové okno otevírá stejnou obrazovku Nastavení jako terminálové UI
(stejné stránky, názvy, hledání a řádky palety) a zapisuje do tří souborů ve
stejné konfigurační složce:

| Soubor | Obsahuje | Zapisuje |
|---|---|---|
| `config.toml` | Vše společné: repozitáře, účty a integrace, chování gitu, AI, MCP, aktualizace, instalace, externí nástroje. | Obě rozhraní, CLI. |
| `tui.toml` | Nastavení rozhraní terminálového UI a jeho `[keybindings]`. | Jen terminálové UI. |
| [`desktop.toml`](desktop-toml.md) | Nastavení rozhraní desktopového okna a jeho `[keybindings]`. | Jen desktopové okno. |

Nastavení rozhraní (jazyk, motiv, barvy grafu, rozvržení, sloupce, zobrazení
diffů a obrázků, data, klávesové zkratky...) má proto **jednu hodnotu pro každé
rozhraní**: změna motivu v desktopovém okně nezmění motiv terminálového UI a
naopak. Zařazení každého klíče je `KEY_HOME` v
`crates/gitpoulpi-config/src/split.rs`.

- **První spuštění používá vestavěné výchozí hodnoty.** `desktop.toml` se
  nekopíruje z `tui.toml`: bez souboru se okno spustí s jazykem
  **Automaticky** a motivem **Systém** (`DesktopUiConfig::default()` v
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, které přebírá každou
  sdílenou výchozí hodnotu z `UiConfig::default()` v
  `crates/gitpoulpi-config/src/schema/ui.rs`). Jedna výchozí hodnota se od
  terminálového UI liší: **Avatary autorů**
  ([`ui.avatars`](desktop-toml.md#ui-v-desktoptoml)) mají hodnotu **graf** (v
  terminálovém UI jsou vypnuté). Explicitní hodnota v souboru má přednost.
- **Terminal (16 colors) zůstává v terminálovém UI.** Tento motiv (`terminal`)
  používá jen vlastních 16 barev terminálu a v okně není čitelný, proto ho
  desktopové okno nenabízí a
  `gitpoulpi config set desktop.ui.theme terminal` ho odmítne. Soubor
  `desktop.toml` nebo `--theme`, které ho stále uvádějí, dostanou výchozí motiv
  **Systém**; soubor zůstane beze změny.
- **Úpravy provedené jinde se projeví do sekundy**: v textovém editoru, v CLI
  nebo v jiném okně.
- **V CLI** mají desktopové klíče tvar `desktop.ui.<klíč>`:
  `gitpoulpi config set desktop.ui.theme nord` zapíše `desktop.toml` a
  `gitpoulpi config path` vypíše jeho cestu jako `desktop_file`. Proměnná
  `GITPOULPI_DESKTOP_UI_<KEY>` přepíše klíč pro jedno spuštění, stejně jako
  `GITPOULPI_UI_<KEY>` pro terminálové UI.
- **Klávesové zkratky**: **Nastavení > Klávesnice a myš** upravuje tabulku
  [`[keybindings]`](desktop-toml.md#keybindings) v `desktop.toml` se stejnou
  syntaxí a pravidly jako u terminálového UI (viz
  [Klávesové zkratky](keybindings.md#přemapování)).
- `GITPOULPI_CONFIG_DIR` nasměruje okno na jinou konfigurační složku, stejně
  jako u každého programu GitPoulpi.

### Nastavení, která má jen desktopové okno

- **Panel nabídek** (Nastavení > Vzhled): Vždy viditelný, Po stisku Alt
  (výchozí: skrytý až do `Alt` nebo `F10`) nebo Nikdy (paleta příkazů dál nabízí
  každý příkaz). Klíč:
  [`ui.menu_bar`](desktop-toml.md#panel-nabídek-a-přiblížení).
- **Přiblížení (%)** (Nastavení > Vzhled): přiblížení celého okna, od 50 do
  300. Klíč: [`ui.zoom_percent`](desktop-toml.md#panel-nabídek-a-přiblížení).
- **Písma** (Nastavení > Vzhled): rodina, velikost a tloušťka pro každou z
  částí rozhraní, Log, postranní panel, podrobnosti a kód. Klíče:
  [`ui.font_<area>_*`](desktop-toml.md#písma).
- **Čínský, japonský a korejský text**: v těchto třech jazycích okno kreslí
  znaky a jejich interpunkci jedním písmem správné oblasti, prvním
  nainstalovaným z obvyklých písem systému (například Microsoft YaHei, PingFang
  SC nebo Noto Sans CJK SC pro čínštinu). Písmo zvolené v části **Písma** má
  vždy přednost. Pro každý z těchto jazyků GitPoulpi také nabízí písmo, které
  ho spolehlivě zobrazí: Noto Sans SC (8 MB), Noto Sans JP (5 MB) nebo Noto
  Sans KR (5 MB) z `raw.githubusercontent.com` (projekt Noto CJK, SIL Open Font
  License). Je volitelné. Pruh nad Logem ho nabídne jednou, a pokud není
  nainstalováno žádné vhodné písmo, doporučí ho; bez vašeho kliknutí se nic
  nestahuje a odpověď **Ne, děkuji** se pamatuje. **Podrobnosti...** otevře
  úplné vysvětlení v Nastavení. Po stažení má přednost před písmy systému.
  Používá ho jen GitPoulpi: do systému se neinstaluje. Ve Windows a macOS
  kreslí i latinská písmena rozhraní a kód si ponechá písma systému.
  **Nastavení > Vzhled > Písma** a řádky `Písma:` palety příkazů umožňují písmo
  stáhnout později nebo ho odebrat. Soubor se před použitím ověří a zůstává i s
  licencí v `~/.local/share/gitpoulpi/fonts` (Linux),
  `%APPDATA%\GitPoulpi\data\fonts` (Windows) nebo `~/Library/Application
  Support/GitPoulpi/fonts` (macOS). Na počítači bez sítě tam vložte stejný
  soubor z [vydání Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF)
  pod jeho vlastním názvem (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf`
  nebo `NotoSansKR-Regular.otf`) a okno restartujte.
- **Řádkování** a **Velikost kroužků grafu** (Nastavení > Log a graf): mezera
  mezi dvěma řádky Logu a velikost kroužků grafu. Klíče:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#vzhled-logu).
- **Vzhled commitů typu merge** (Nastavení > Log a graf): jak graf kreslí
  commit typu merge: Tečka s kroužkem (malá tečka obklopená kroužkem), Plná
  tečka (výchozí, tečka vyplněná barvou své linie, o něco větší než malé
  kroužky) nebo Avatar (obrázek autora jako u ostatních commitů, jen když jsou
  **Avatary autorů** nastavené na graph nebo graf a autor; jinak plná tečka). Ostatní commity se
  tím neřídí: zda ukazují obrázek autora, určují jen **Avatary autorů**. Klíč:
  [`ui.log_node_style`](desktop-toml.md#vzhled-logu).
- **Vzhled commitů** (Nastavení > Log a graf): jak graf kreslí commit bez
  avataru, tedy všechny commity kromě commitů typu merge, dokud nejsou **Avatary
  autorů** nastavené na graph ani na graf a autor: Kroužek (výchozí, malý dutý
  kroužek), Plná tečka (malá tečka vyplněná barvou své linie, stejně široká jako
  kroužek) nebo Tečka s kroužkem (malá tečka obklopená kroužkem). Když jsou
  **Avatary autorů** nastavené na graph nebo graf a autor, ukazují commity místo
  toho obrázek autora; commity typu merge se řídí nastavením **Vzhled commitů
  typu merge**. Klíč: [`ui.log_commit_style`](desktop-toml.md#vzhled-logu).

![Nastavení > Vzhled v desktopovém okně s řádky Panel nabídek a Přiblížení (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/desktop-settings.png)

Okno si také v `[ui]` souboru `desktop.toml` pamatuje, co nastavíte tažením:
[velikost a polohu okna, zda je maximalizované a zda jsou postranní panel Refs a pravý panel zobrazené a jak jsou široké](desktop-toml.md#okno-a-panely),
[šířky sloupců Logu a sloupec commitů vedle diffu](desktop-toml.md#sloupce-logu-a-sloupec-commitů).
Šířky sloupců Logu lze uchovávat i
[pro každý repozitář](desktop-toml.md#repospath). Hodnota mimo rozsah v
souboru se vrátí do svého rozsahu. Každý klíč, jeho výchozí hodnota a rozsah:
[Referenční příručka `desktop.toml`](desktop-toml.md).

### Nastavení, která desktopové okno nezobrazuje

Tato nastavení existují jen kvůli povaze terminálu, takže je desktopové
Nastavení vynechává (`offered_to()` v
`crates/gitpoulpi-app/src/settings/rows.rs`, podle `TERMINAL_ONLY_SETTINGS` v
`crates/gitpoulpi-app/src/surface.rs` a klíčů z `KEY_HOME`, které patří jen do
`tui.toml`). [Nastavení](settings.md) označuje každé z nich
*(jen terminálové UI)*.

| Stránka | Nastavení |
|---|---|
| Spouštěč | Terminál pro zástupce, Po dvojkliku znovu otevřít v tomto terminálu |
| Agenti a MCP | Otevřít okno pro agenty, Příkaz ke spuštění (custom) |
| Vzhled | Textový kurzor, Barevná hloubka |
| Log a graf | Vykreslování grafu, Protokol obrázků, Změna velikosti sloupců |
| Diff a editor | Šířka anotací blame, Editor merge: vedle sebe od (sloupců) |
| Otevřít v | Sledovat složku aktivní karty |
| Obrázky | Bez protokolu obrázků |
| Klávesnice a myš | Klávesnicový protokol Kitty, Myš zapnuta, Řádků na kolečko myši |

**Změna velikosti sloupců** volí jen způsob, jak se chytá hranice sloupce. Okno
desktopové aplikace mění tažením šířku sloupců Logu, Radaru a sloupce commitů
také, vždy s úchytem **line**.

Protože každý řádek karty **Obecné** na stránce **Klávesnice a myš** je
terminálové nastavení, desktopové okno tuto kartu nezobrazuje: stránka se
otevírá rovnou na **Klávesových zkratkách**. Totéž platí pro každou kartu
Nastavení, která nemá žádné řádky.

## Co zůstává v terminálovém UI

Několik příkazů dává smysl jen v terminálu a v desktopovém okně, jeho
nabídkách ani paletě nejsou:

- **Posouvání panelu do stran** (`Alt+Left` / `Alt+Right` v postranním panelu
  Refs, v detailech commitu, ve změněných souborech a v pracovních změnách, a
  **Zobrazení: Posunout panel doleva/doprava**): desktopové panely zkracují
  dlouhé názvy výpustkou a místo toho se jim mění velikost tažením oddělovače.
- **Karta: Ukončit a cd sem** a **Sledovat složku aktivní karty**: po ukončení
  GitPoulpi nechají váš shell ve složce repozitáře, a desktopové okno kolem sebe
  žádný shell nemá. Viz
  [Sledování složky aktivní karty](following-the-tab-folder.md).
- Terminálová nastavení uvedená výše (barevná hloubka, protokol klávesnice,
  zachytávání myši, protokoly obrázků a textová náhrada obrázků, tvar textového
  kurzoru, terminál, který spouštěč otevírá).

Všechno ostatní, od stagování jednotlivých řádků přes nástroj pro přepis
historie, editor merge, kontroly, Radar až po pomoc AI, je v obou.

Odmítnutí, které místo toho navrhuje akce (viz [Navržené akce místo
odmítnutí](log-and-history.md#navržené-akce-místo-odmítnutí)), otevře svou
nabídku u tlačítka **Push**, stejně jako terminálové UI. *Vytvořit zde větev...*
a *Zvolit jiný název...* se na název zeptají v malém dialogu.

![Diff souboru mimo index s tlačítky Stage hunk a Zahodit hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/cs/desktop-diff.png)

## Gesta, která se liší

Pravidla myši ze stránky [Myš a gesta](mouse-and-gestures.md) platí, s těmito
rozdíly:

- **Rozbalovací seznamy v Nastavení vybírají jedním kliknutím**: kliknutí na
  položku ji vybere a seznam zavře, i v rozbalovacích seznamech s polem pro
  hledání.
- **Ukazatel vždy mění tvar**: není potřeba podpora terminálu (tvary ukazatele
  v terminálovém UI závisí na terminálu, viz
  [Tvar ukazatele myši](mouse-and-gestures.md#tvar-ukazatele-myši)).
- **Kopírování jde přímo do systémové schránky**; sekvence schránky terminálu
  (OSC 52) a její omezení přes SSH se neuplatní.
- **Dlouhé názvy se zkracují, neposouvají**: kde terminálové UI posouvá panel
  do strany, přetáhněte oddělovač panelu, abyste viděli víc.
- **Psaní prochází systémovým zadáváním textu**, takže mrtvé klávesy a
  skládání ve vstupních metodách v editoru fungují.
- **`Alt` a `F10`** zobrazí panel nabídek, dokud je skrytý. Krátký stisk `Alt`
  předá panelu klávesnici: šipky se po něm pohybují, `Down` nebo `Enter` otevře
  nabídku a `Esc` nebo kliknutí jinam ho znovu skryje. S panelem nabídek
  nastaveným na Nikdy nedělají nic.

## Pro vývojáře

Jak se desktopové okno sestavuje, spouští a testuje, popisuje
[`desktop/README.md`](../../../desktop/README.md); návrhové rozhodnutí je
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
