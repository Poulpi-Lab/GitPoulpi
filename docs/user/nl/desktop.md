[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · **Nederlands** · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop is GitPoulpi in een eigen native venster. Het is geen apart
product: het heeft dezelfde functies, dezelfde namen, hetzelfde opdrachtenpalet
en dezelfde sneltoetsen als de terminal-UI, en het praat met hetzelfde
achtergrondproces per sessie. Een wijziging vanuit het desktopvenster, de
terminal-UI, de CLI of een AI-agent (MCP) verschijnt dus meteen in de andere.

Al het andere in deze documentatie geldt ook voor het desktopvenster. Deze
pagina noemt alleen wat er eigen aan is: hoe je het krijgt, waar de
instellingen staan, welke desktopconventies het toevoegt en welke paar
terminalfuncties het weglaat. Waar een gebaar of een scherm echt verschilt,
hebben de andere pagina's een korte **Desktop**-opmerking die hiernaartoe
verwijst.

## Wat het toevoegt aan de terminal-UI

![Het desktopvenster op een repository: de Refs-zijbalk, de commitgrafiek en de werkwijzigingen met het commitformulier](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/nl/desktop-main.png)

Het venster houdt de indeling van de terminal-UI (tabbladen, werkbalk,
Refs-zijbalk, Log, rechterpaneel, statusbalk) en elke opdracht, en voegt de
conventies van een desktoptoepassing toe:

- **Een menubalk**: Bestand, Bewerken, Beeld, Repository, Branch, Git, Hosting,
  Hulpmiddelen en Help. Elk item is een opdracht uit het palet, met de sneltoets
  rechts; de opdrachten van een groep staan in een submenu dat ernaast opengaat.
  Een item dat nu niet kan worden uitgevoerd is gedimd, en wie de aanwijzer erop
  laat rusten ziet de reden. Standaard is de balk verborgen tot je op `Alt` of
  `F10` drukt; `Alt` + de onderstreepte letter opent meteen een menu.
  **Instellingen > Weergave > Menubalk** houdt hem altijd zichtbaar, of toont
  hem nooit. De sneltoetskolom toont alleen toetscombinaties: een opdracht die
  maar op één plek bereikbaar is (een toets van het beheertabblad, een
  dubbelklik) toont er niets, en wie de aanwijzer erop laat rusten ziet waar.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` en `Ctrl+0` (ook op het numerieke
  toetsenblok) schalen de tekst van het hele venster; het menu Beeld en het
  palet hebben dezelfde rijen. **Instellingen > Weergave > Zoom (%)** stelt hem
  in van 50 tot 300.
- **De muis overal**, met de aanwijzervormen van het systeem: een hand op
  bedieningselementen, een I-balk overal waar slepen tekst selecteert,
  formaatpijlen op scheidingslijnen en kolomranden. Niets hangt af van de
  ondersteuning van een terminal.
- **Slepen en neerzetten**: refs op refs, bestanden tussen de lijsten Unstaged
  en Staged, rijen van het rebaseplan en van de lijsten in Instellingen,
  bordkaarten tussen kolommen. Wat je sleept volgt de aanwijzer als een
  vervaagde kopie van zichzelf: dezelfde refpil, rij, hetzelfde tabblad of
  dezelfde kolomkop.
- **Verplaatsbare en schaalbare dialogen**: sleep een dialoog aan zijn
  titelbalk, verander de grootte van de grotere aan elk van hun vier randen en
  vier hoeken, en dubbelklik op de titelbalk om een dialoog terug te zetten op
  zijn eigen grootte en plek. Het toetsenbordequivalent is hetzelfde als in de
  terminal-UI (`Ctrl+N` en dan `m`). Zie
  [Dialogen verplaatsen en schalen](mouse-and-gestures.md#dialogen-verplaatsen-en-schalen).
- **Tekstselectie** met de muis in de diff, het commitbericht van de
  commitdetails en de editor, gekopieerd naar het systeemklembord met `Ctrl+C`
  (of `y` in de diff).
- **Vensterknoppen in de titelbalk**: minimaliseren, maximaliseren en sluiten,
  en een knop **Palet** direct links van Globaal zoeken die het opdrachtenpalet
  opent (`Ctrl+P`); de tabbladrij houdt haar tabbladlijst `…`, maar heeft geen
  knop `⌘`.
- **Eigen lettertypen**: het interfacelettertype en het monospace-lettertype
  zijn in het programma ingebouwd, dus voor de pictogrammen is geen Nerd Font of
  emojilettertype nodig. Vijf delen van het venster (interface, Log, zijbalk,
  details, code) kunnen elk een eigen familie, grootte en dikte hebben.
- **Afbeeldingen die het venster zelf tekent**: de commitgrafiek, de avatars
  van auteurs en de afbeeldingsweergave hebben geen grafisch terminalprotocol
  nodig.

![De menubalk getoond met F10, met het Git-menu open: elk item met zijn sneltoets, de items die nu niet kunnen worden uitgevoerd gedimd](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/nl/desktop-menu-bar.png)

Het toetsenbordgerichte ontwerp blijft: `?` toont elke toets, `Ctrl+P` vindt
elke opdracht, `Ctrl+,` opent de Instellingen.

![Het opdrachtenpalet gefilterd op "stage"](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/nl/desktop-palette.png)

## GitPoulpi Desktop verkrijgen

Elke release levert GitPoulpi Desktop naast het terminalproduct, met dezelfde
versie: een releasearchief per systeem (Windows x86_64, Linux x86_64, macOS op
Apple silicon en Intel), een Windows-installatieprogramma en een MSI,
`install.sh --product desktop` voor Linux en macOS, en het pakket
`gitpoulpi-desktop` voor Chocolatey, Scoop, apt en Homebrew (een cask),
`GitPoulpi.GitPoulpiDesktop` voor winget en `gitpoulpi-desktop-bin` in de AUR.
De tabel en de stappen staan in [Installatie](installation.md#gitpoulpi-desktop).
Elk daarvan installeert het venster met een eigen kopie van het programma
`gitpoulpi`, naast (nooit over) een terminalinstallatie, en werkt via zijn eigen
kanaal bij, net als het terminalproduct (zie [Updates](updates.md)).

Je hebt nodig wat de terminal-UI nodig heeft (een systeem-`git` 2.34 of nieuwer,
zie [Wat je nodig hebt](installation.md#wat-je-nodig-hebt)), behalve de terminal
en de Nerd Font.

### Vanuit crates.io

Met een recente stabiele Rust-toolchain:

```
cargo install --locked gitpoulpi-desktop
```

Dit compileert het programma `gitpoulpi-desktop` in de `bin`-map van Cargo. Het
heeft niets ernaast nodig: het venster start zelf zijn achtergrondproces. De
starters voor de terminal-UI in de Instellingen zoeken `gitpoulpi` in dezelfde
map; `cargo install --locked gitpoulpi-cli` zet het daar neer. Op Linux heeft de
build de ontwikkelbestanden van xcb en xkbcommon nodig (Debian en Ubuntu:
`libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
libfontconfig-dev`). Voer om bij te werken dezelfde opdracht opnieuw uit; het
updatepaneel toont die zodra er een nieuwe release is.

### Zelf bouwen vanuit de broncode

Je hebt ook een recente stabiele Rust-toolchain nodig. Daarna, vanuit een
kloon van de repository:

```
cd desktop
cargo build --release
```

Het programma is `desktop/target/release/gitpoulpi-desktop` (`.exe` op
Windows). Vanuit de root van de kloon doet `./build-desktop.sh` (Windows:
`build-desktop`) hetzelfde en toont het de grootte; `build-desktop-opti` en
`build-desktop-custom` maken de geoptimaliseerde en de eigen build (zie
[Eigen builds](custom-builds.md#het-desktopvenster)).
De eerste build compileert de toolkit van de grafische interface en duurt enkele
minuten. De desktopcode heeft een eigen Cargo-workspace in `desktop/`, dus hij
hoort niet bij de build van de hoofdmap. Een programma dat uit de broncode is
gebouwd, werkt zichzelf niet bij (zie [Updates](updates.md)).

## Eerste start

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (of `--repo PATH`, de schrijfwijze van de terminal-UI) is een
  repository of een map daarbinnen; zonder argument de huidige map. Welk
  tabblad opent, volgt dezelfde regels als in de terminal-UI (de instellingen
  **Openingstabblad** van [Instellingen > Algemeen](settings.md#algemeen)).
- Eén venster: de desktop opnieuw starten terwijl een van zijn vensters open is
  (vanuit een terminal, een opdrachtalias of een snelkoppeling) opent de map als
  tabblad van dat venster, toont het tabblad als de map al open is, haalt het
  venster naar voren en stopt. Een start vanuit een snelkoppeling, of vanuit een
  map buiten elke repository, haalt alleen het venster naar voren. **Bestaand
  venster hergebruiken** (Instellingen > Starter,
  [`ui.reuse_window`](desktop-toml.md#ui-in-desktoptoml), standaard aan) zet dit
  uit: elke start opent dan een eigen venster.
- `-a`, `--add [PATH]` opent PATH (standaard: de huidige map) als tabblad van
  het open venster, ook als **Bestaand venster hergebruiken** uit staat; is er
  geen venster open, dan start het er een op die map. `--no-raise` laat het
  venster waar het is, `--new-window` opent eenmalig een eigen venster.
- `-s`, `--session NAME` sluit aan bij een andere benoemde sessie, zoals
  `--session` dat doet voor de CLI (zie de [CLI-referentie](cli-reference.md));
  met een van de opties hierboven wordt alleen een venster van die sessie
  gebruikt.
- `--theme`, `--lane-theme` en `--lang` overschrijven het thema, het
  kleurenpalet van de grafiek en de taal alleen voor deze keer. `-h` toont de
  opties, `-V` de versie; een onbekende optie wordt met de lijst geweigerd.
- `--shortcut install|remove [launcher|desktop|startmenu]` maakt of verwijdert
  de snelkoppeling van het venster, precies zoals **Instellingen > Starter**, en
  stopt zonder een venster te openen. De installatieprogramma's gebruiken het;
  `launcher` (de standaard) is het programmamenu, het Startmenu of
  Programma's.
- Op macOS telt het openen van de bundel `GitPoulpi Desktop.app` vanuit de
  Finder of het Dock als een start vanaf een snelkoppeling (`--launcher`).

Op Windows komt het venster naar voren. Op Linux vraagt het de
desktopomgeving om het naar voren te halen; afhankelijk van de desktop komt het
naar voren of wordt het alleen gemarkeerd als venster dat aandacht vraagt. Er
worden alleen desktopvensters gebruikt: een open terminal-UI krijgt het tabblad
nooit.

Het desktopvenster heeft geen ander GitPoulpi-programma nodig: het start het
achtergrondproces van de sessie zelf als er geen draait. De desktop en de
terminal-UI zijn twee aparte programma's, elk met eigen achtergrondprocessen,
dus geen van beide vindt de ander, haalt die naar voren of stopt die, zelfs niet
als ze uit dezelfde installatie of dezelfde broncodekopie komen. Een
`gitpoulpi`-CLI of AI-agent die vanuit het desktopvenster wordt gestart (een
terminal of een agent die het opent) sluit aan bij de sessie van de desktop,
zodat wat de agent doet in het venster verschijnt; elders gestart werken ze met
de sessies van de terminal-UI.

## Het starteritem

**Instellingen > Starter** werkt zoals in de terminal-UI (zie
[Instellingen](settings.md#starter)), met één verschil: de snelkoppelingen die
vanuit het desktopvenster worden gemaakt, starten het desktopvenster.
**Starter: Snelkoppeling maken** en **Starter: Bureaublad-snelkoppeling maken**
schrijven het eigen item van het desktopprogramma, met de naam
`GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` voor een build uit een kloon van
de broncode, met een nummer erachter als een andere installatie die naam al
heeft; de rij **Starternaam** van **Instellingen > Starter** hernoemt het), in de
app-starter of het Startmenu en op het Bureaublad. Het item voert
`gitpoulpi-desktop --launcher` direct uit, zonder terminal, dus
**Openingstabblad vanuit de starter** is erop van toepassing. De bestanden
hebben eigen namen, zodat de snelkoppelingen van de terminal-UI nooit worden
aangeraakt. Op Linux draagt het item de vensterklasse (`gitpoulpi-desktop`),
zodat een dock het venster eronder groepeert. Net als dat van de terminal-UI
volgt het item bij elke start vanzelf een verplaatst programma of een nieuwe
octopuskleur. Het desktopprogramma heeft een eigen octopuskleur: de rij
**Octopuskleur** van zijn Instellingen en zijn venster Over GitPoulpi stellen die
in (`desktop_logo_color`), en de kleur van de terminal-UI en die van de desktop
veranderen elkaar nooit.

De opdrachtaliassen, het PATH-item en het menu **Openen in GitPoulpi** van de
bestandsbeheerder horen bij de installatie en starten de terminal-UI, net als
vanuit de Instellingen van de terminal-UI.

## Instellingen: één gedeeld bestand, één bestand per interface

Het desktopvenster opent hetzelfde Instellingen-scherm als de terminal-UI
(dezelfde pagina's, namen, zoekfunctie en paletrijen) en schrijft naar drie
bestanden in dezelfde configuratiemap:

| Bestand | Bevat | Geschreven door |
|---|---|---|
| `config.toml` | Alles wat gemeenschappelijk is: repositories, accounts en integraties, git-gedrag, AI, MCP, updates, installaties, externe tools. | Beide interfaces, de CLI. |
| `tui.toml` | De interface-instellingen van de terminal-UI en haar `[keybindings]`. | Alleen de terminal-UI. |
| [`desktop.toml`](desktop-toml.md) | De interface-instellingen van het desktopvenster en zijn `[keybindings]`. | Alleen het desktopvenster. |

Een interface-instelling (taal, thema, grafiekkleuren, indeling, kolommen,
weergave van diffs en afbeeldingen, datums, sneltoetsen...) heeft daarom
**één waarde per interface**: het thema wijzigen in het desktopvenster wijzigt
dat van de terminal-UI niet, en omgekeerd. De indeling van elke sleutel staat
in `KEY_HOME` in `crates/gitpoulpi-config/src/split.rs`.

- **Een eerste start gebruikt de ingebouwde standaardwaarden.** `desktop.toml`
  wordt niet uit `tui.toml` gekopieerd: zonder het bestand start het venster
  met de taal **Auto** en het thema **Systeem** (`DesktopUiConfig::default()`
  in `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, dat elke gedeelde
  standaardwaarde overneemt uit `UiConfig::default()` in
  `crates/gitpoulpi-config/src/schema/ui.rs`). Eén standaardwaarde verschilt
  van die van de terminal-UI: **Avatars van auteurs**
  ([`ui.avatars`](desktop-toml.md#ui-in-desktoptoml)) is **grafiek** (in de
  terminal-UI uit). Een expliciete waarde in het bestand gaat voor.
- **Terminal (16 kleuren) blijft in de terminal-UI.** Dat thema (`terminal`)
  gebruikt alleen de 16 eigen kleuren van de terminal en is in een venster niet
  leesbaar: het desktopvenster toont het niet, en
  `gitpoulpi config set desktop.ui.theme terminal` weigert het. Een
  `desktop.toml` of een `--theme` die het nog noemt, krijgt het
  standaardthema **Systeem**; het bestand blijft zoals het is.
- **Wijzigingen van elders gelden binnen een seconde**: vanuit een
  teksteditor, de CLI of een ander venster.
- **Vanuit de CLI** heten de desktopsleutels `desktop.ui.<sleutel>`:
  `gitpoulpi config set desktop.ui.theme nord` schrijft `desktop.toml`, en
  `gitpoulpi config path` toont het pad als `desktop_file`. De variabele
  `GITPOULPI_DESKTOP_UI_<KEY>` overschrijft een sleutel voor één keer, zoals
  `GITPOULPI_UI_<KEY>` voor de terminal-UI.
- **Sneltoetsen**: **Instellingen > Toetsenbord & muis** bewerkt de tabel
  [`[keybindings]`](desktop-toml.md#keybindings) van `desktop.toml`, met
  dezelfde syntaxis en regels als die van de terminal-UI (zie
  [Sneltoetsen](keybindings.md#opnieuw-toewijzen)).
- `GITPOULPI_CONFIG_DIR` wijst het venster naar een andere configuratiemap,
  zoals bij elk GitPoulpi-programma.

### Instellingen die alleen het desktopvenster heeft

- **Menubalk** (Instellingen > Weergave): Altijd zichtbaar, Bij indrukken van
  Alt (standaard: verborgen tot `Alt` of `F10`) of Nooit (het commandopalet
  bereikt nog steeds elk commando). Sleutel:
  [`ui.menu_bar`](desktop-toml.md#menubalk-en-zoom).
- **Zoom (%)** (Instellingen > Weergave): de zoom van het hele venster, van 50
  tot 300. Sleutel: [`ui.zoom_percent`](desktop-toml.md#menubalk-en-zoom).
- **Lettertypen** (Instellingen > Weergave): een familie, een grootte en een
  dikte voor elk van de delen interface, Log, zijbalk, details en code.
  Sleutels: [`ui.font_<area>_*`](desktop-toml.md#lettertypen).
- **Chinese, Japanse en Koreaanse tekst**: in deze drie talen tekent het
  venster de tekens en hun leestekens met één lettertype van de juiste regio,
  het eerste geïnstalleerde van de gebruikelijke lettertypen van het systeem
  (bijvoorbeeld Microsoft YaHei, PingFang SC of Noto Sans CJK SC voor Chinees).
  Een lettertype dat je bij **Lettertypen** kiest, gaat altijd voor. Voor elk
  van deze talen biedt GitPoulpi ook één lettertype aan dat de taal zeker goed
  toont: Noto Sans SC (8 MB), Noto Sans JP (5 MB) of Noto Sans KR (5 MB), van
  `raw.githubusercontent.com` (het Noto CJK-project, SIL Open Font License).
  Het is optioneel. Een strook boven de Log biedt het één keer aan, als
  aanbeveling wanneer er geen geschikt lettertype is geïnstalleerd; er wordt
  niets gedownload zonder je klik, en **Nee, bedankt** wordt onthouden.
  **Details...** opent de volledige uitleg in Instellingen. Eenmaal gedownload
  gaat het voor op de lettertypen van het systeem. Alleen GitPoulpi gebruikt
  het: het wordt niet op het systeem geïnstalleerd. Op Windows en macOS tekent
  het ook de Latijnse letters van de interface, en code houdt de lettertypen
  van het systeem. Via **Instellingen > Weergave > Lettertypen** en de rijen
  `Lettertypen:` van het opdrachtenpalet kun je het lettertype later nog
  downloaden of verwijderen. Het bestand wordt voor gebruik gecontroleerd en
  staat met de licentie in `~/.local/share/gitpoulpi/fonts` (Linux),
  `%APPDATA%\GitPoulpi\data\fonts` (Windows) of `~/Library/Application
  Support/GitPoulpi/fonts` (macOS). Op een computer zonder netwerk zet je daar
  zelf hetzelfde bestand neer, uit de [release Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  onder zijn eigen naam (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` of
  `NotoSansKR-Regular.otf`), en start je het venster opnieuw.
- **Regelafstand** en **Grootte van de grafiekcirkels** (Instellingen > Log &
  grafiek): de ruimte tussen twee Log-rijen en de grootte van de cirkels van de
  grafiek. Sleutels:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#uiterlijk-van-de-log).
- **Weergave van merge-commits** (Instellingen > Log & grafiek): hoe de grafiek
  een merge-commit tekent: Stip met ring (een kleine stip met een ring
  eromheen), Gevulde stip (standaard, een stip gevuld met de kleur van zijn
  lijn, iets groter dan de kleine cirkels) of Avatar (de afbeelding van de
  auteur, zoals bij de andere commits, alleen als **Avatars van auteurs** op
  graph of grafiek en auteur staat; anders de gevulde stip). De andere commits volgen deze instelling
  niet: alleen **Avatars van auteurs** bepaalt of ze de afbeelding van hun
  auteur tonen. Sleutel:
  [`ui.log_node_style`](desktop-toml.md#uiterlijk-van-de-log).
- **Weergave van commits** (Instellingen > Log & grafiek): hoe de grafiek een
  commit zonder avatar tekent, dus alle commits behalve merge-commits zolang
  **Avatars van auteurs** niet op graph of grafiek en auteur staat: Ring
  (standaard, een kleine holle ring), Gevulde stip (een kleine stip gevuld met
  de kleur van zijn lijn, even breed als de ring) of Stip met ring (een kleine
  stip met een ring eromheen). Staat **Avatars van auteurs** op graph of grafiek
  en auteur, dan tonen de commits in plaats daarvan de afbeelding van hun
  auteur; merge-commits volgen **Weergave van merge-commits**. Sleutel:
  [`ui.log_commit_style`](desktop-toml.md#uiterlijk-van-de-log).

![Instellingen > Weergave in het desktopvenster, met de rijen Menubalk en Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/nl/desktop-settings.png)

Het venster onthoudt ook, in `[ui]` van `desktop.toml`, wat je door slepen
instelt: de
[grootte en positie van het venster, of het gemaximaliseerd is, en of de Refs-zijbalk en het rechterpaneel zichtbaar zijn en hoe breed](desktop-toml.md#venster-en-panelen),
de
[breedtes van de Log-kolommen en de commit-kolom naast een diff](desktop-toml.md#log-kolommen-en-commit-kolom).
De breedtes van de Log-kolommen kunnen ook
[per repository](desktop-toml.md#repospath) worden bewaard. Een waarde buiten
het bereik in het bestand wordt binnen het bereik teruggebracht. Elke sleutel,
zijn standaardwaarde en zijn bereik: [`desktop.toml`-naslag](desktop-toml.md).

### Instellingen die het desktopvenster niet toont

Deze instellingen bestaan alleen vanwege wat een terminal is, dus de
desktopinstellingen laten ze weg (`offered_to()` in
`crates/gitpoulpi-app/src/settings/rows.rs`, op basis van
`TERMINAL_ONLY_SETTINGS` in `crates/gitpoulpi-app/src/surface.rs` en de
sleutels van `KEY_HOME` die alleen in `tui.toml` staan).
[Instellingen](settings.md) markeert elk ervan met *(alleen terminal-UI)*.

| Pagina | Instellingen |
|---|---|
| Starter | Terminal voor snelkoppelingen, Bij dubbelklik opnieuw openen in die terminal |
| Agents & MCP | Een venster voor agents openen, Startopdracht (custom) |
| Weergave | Tekstcursor, Kleurdiepte |
| Log & grafiek | Grafiekweergave, Afbeeldingsprotocol, Kolombreedte aanpassen |
| Diff & editor | Breedte van blame-annotaties, Merge-editor: naast elkaar vanaf (kolommen) |
| Openen in | De map van het actieve tabblad volgen |
| Afbeeldingen | Zonder afbeeldingsprotocol |
| Toetsenbord & muis | Kitty-toetsenbordprotocol, Muis ingeschakeld, Regels per muiswielstap |

**Kolombreedte aanpassen** kiest alleen hoe je een kolomgrens vastpakt. Ook het
desktopvenster past de kolommen van de Log, de Radar en de commitkolom aan door
te slepen, altijd met de greep **line**.

Omdat elke rij van het tabblad **Algemeen** van **Toetsenbord & muis** een
terminalinstelling is, toont het desktopvenster dat tabblad niet: de pagina
opent meteen op de **Sneltoetsen**. Dat geldt voor elk tabblad van Instellingen
zonder rijen.

## Wat in de terminal-UI blijft

Een paar opdrachten hebben alleen zin in een terminal en ontbreken in het
desktopvenster, de menu's en het palet:

- **Een paneel zijwaarts scrollen** (`Alt+Left` / `Alt+Right` in de
  Refs-zijbalk, de commitdetails, de gewijzigde bestanden en de werkwijzigingen,
  en **Weergave: Het paneel naar links/rechts scrollen**): desktoppanelen
  korten lange namen in met een beletselteken en worden in plaats daarvan van
  grootte veranderd door hun scheidingslijn te slepen.
- **Tabblad: Afsluiten en cd hier** en **De map van het actieve tabblad
  volgen**: ze laten je shell in de map van de repository achter wanneer
  GitPoulpi afsluit, en een desktopvenster heeft geen shell om zich heen. Zie
  [De map van het actieve tabblad volgen](following-the-tab-folder.md).
- De terminalinstellingen hierboven (kleurdiepte, toetsenbordprotocol,
  muisondersteuning, afbeeldingsprotocollen en de tekstvervanging voor
  afbeeldingen, vorm van de tekstcursor, de terminal die de starter opent).

Al het andere, van het stagen van losse regels tot de werkbank voor het
herschrijven van de geschiedenis, de merge-editor, reviews, de Radar en
AI-hulp, zit in allebei.

Een weigering die in plaats daarvan acties voorstelt (zie [Voorgestelde acties
in plaats van
weigeringen](log-and-history.md#voorgestelde-acties-in-plaats-van-weigeringen))
opent haar menu bij de knop **Push**, net als in de terminal-UI. *Hier een
branch maken...* en *Andere naam kiezen...* vragen de naam in een klein
dialoogvenster.

![De diff van een niet-gestaged bestand, met de knoppen Hunk stagen en Hunk verwerpen](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/nl/desktop-diff.png)

## Gebaren die verschillen

De muisregels van [Muis en gebaren](mouse-and-gestures.md) gelden, met deze
verschillen:

- **Keuzelijsten in Instellingen kiezen met één klik**: een klik op een item
  kiest het en sluit de lijst, ook in keuzelijsten met een zoekveld.
- **De aanwijzer verandert altijd van vorm**: er is geen terminalondersteuning
  nodig (de aanwijzervormen van de terminal-UI hangen af van de terminal, zie
  [Vorm van de muisaanwijzer](mouse-and-gestures.md#vorm-van-de-muisaanwijzer)).
- **Kopiëren gaat rechtstreeks naar het systeemklembord**; de
  klembordsequentie van de terminal (OSC 52) en haar beperkingen via SSH gelden
  niet.
- **Lange namen worden ingekort, niet gescrold**: waar de terminal-UI een
  paneel zijwaarts scrolt, sleep je de scheidingslijn van het paneel om meer te
  zien.
- **Typen loopt via de tekstinvoer van het systeem**, zodat dode toetsen en
  het samenstellen met invoermethoden in de editor werken.
- **`Alt` en `F10`** tonen de menubalk zolang die verborgen is. Een tik op `Alt`
  geeft de balk het toetsenbord: de pijltjes bewegen erover, `Down` of `Enter`
  opent een menu, en `Esc` of een klik ergens anders verbergt hem weer. Met de
  menubalk op Nooit doen ze niets.

## Ontwikkelaars

Hoe het desktopvenster wordt gebouwd, gestart en getest staat in
[`desktop/README.md`](../../../desktop/README.md); de ontwerpbeslissing is
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
