[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · **Svenska** · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop är GitPoulpi i ett eget inbyggt fönster. Det är ingen separat
produkt: det har samma funktioner, samma namn, samma kommandopalett och samma
kortkommandon som terminalgränssnittet, och det pratar med samma
bakgrundsprocess för sessionen, så en ändring som görs i skrivbordsfönstret, i
terminalgränssnittet, i CLI:t eller av en AI-agent (MCP) syns direkt i de
andra.

Allt annat i den här dokumentationen gäller även skrivbordsfönstret. Den här
sidan tar bara upp det som är specifikt för det: hur du får tag på det, var dess
inställningar finns, vilka skrivbordskonventioner det lägger till och de få
terminalfunktioner som det utelämnar. Där en gest eller en skärm verkligen
skiljer sig har de andra sidorna en kort **Desktop**-notis som länkar hit.

## Vad det lägger till terminalgränssnittet

![Skrivbordsfönstret med ett repository: Refs-sidofältet, commit-grafen och arbetsändringarna med commit-formuläret](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/desktop-main.png)

Fönstret behåller terminalgränssnittets layout (flikar, verktygsfält,
Refs-sidofältet, Log, högerpanelen, statusraden) och alla kommandon, och lägger
till konventionerna för ett skrivbordsprogram:

- **En menyrad**: Arkiv, Redigera, Visa, Repository, Gren, Git, Hosting, Verktyg
  och Hjälp. Varje post är ett kommando i paletten, med sitt kortkommando till
  höger; kommandona i en grupp ligger i en undermeny som öppnas bredvid. En post
  som inte kan köras just nu är nedtonad, och låter du pekaren vila på den visas
  orsaken. Som standard är raden dold tills du trycker `Alt` eller `F10`; `Alt`
  + den understrukna bokstaven öppnar en meny direkt. **Inställningar > Utseende
  > Menyrad** gör den alltid synlig, eller visar den aldrig. Kolumnen för
  kortkommandon visar bara tangentkombinationer: ett kommando som bara nås på
  ett ställe (en tangent på hanteringsfliken, ett dubbelklick) visar inget där,
  och låter du pekaren vila på det visas var.
- **Zoom**: `Ctrl+Plus`, `Ctrl+Minus` och `Ctrl+0` (även på det numeriska
  tangentbordet) skalar texten i hela fönstret; menyn Visa och paletten har
  samma rader. **Inställningar > Utseende > Zoom (%)** ställer in den från 50
  till 300.
- **Musen överallt**, med systemets pekarformer: en hand över kontroller, en
  textmarkör överallt där en dragning markerar text, storleksformer på
  avdelare och kolumnkanter. Inget beror på terminalens stöd.
- **Dra och släpp**: refs på refs, filer mellan listorna Unstaged och Staged,
  rader i rebase-planen och i listorna i Inställningar, kort på tavlan mellan
  kolumner. Det du drar följer pekaren som en blek kopia av sig själv: samma
  ref-pill, rad, flik eller kolumnrubrik.
- **Flyttbara dialogrutor med ändringsbar storlek**: dra en dialogruta i
  namnlisten, ändra storlek på de större i vilken som helst av de fyra kanterna
  och fyra hörnen, och dubbelklicka på namnlisten för att ställa tillbaka en
  dialogruta till dess egen storlek och plats. Tangentbordsmotsvarigheten är
  densamma som i terminalgränssnittet (`Ctrl+N` och sedan `m`). Se
  [Flytta och ändra storlek på dialogrutor](mouse-and-gestures.md#flytta-och-ändra-storlek-på-dialogrutor).
- **Textmarkering** med musen i diffen, i commit-meddelandet i commit-detaljerna
  och i redigeraren, som kopieras till systemets urklipp med `Ctrl+C` (eller `y`
  i diffen).
- **Fönsterknappar i namnlisten**: minimera, maximera och stäng, och en knapp
  **Palett** direkt till vänster om Global sökning som öppnar kommandopaletten
  (`Ctrl+P`); flikraden behåller sin fliklista `…` men har ingen knapp `⌘`.
- **Egna typsnitt**: gränssnittets typsnitt och det monospacade typsnittet är
  inbyggda i programmet, så varken Nerd Font eller ett emojitypsnitt behövs för
  ikonerna. Fem delar av fönstret (gränssnitt, Log, sidofält, detaljer, kod) kan
  var och en ha egen familj, storlek och vikt.
- **Bilder som ritas av fönstret**: commit-grafen, författaravatarerna och
  bildvyn behöver inget grafikprotokoll för terminalen.

![Menyraden visad med F10, med Git-menyn öppen: varje post med sitt kortkommando, de poster som inte kan köras just nu nedtonade](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/desktop-menu-bar.png)

Samma tangentbordsfokuserade design finns kvar: `?` listar alla tangenter,
`Ctrl+P` hittar alla kommandon, `Ctrl+,` öppnar Inställningar.

![Kommandopaletten filtrerad på ”stage”](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/desktop-palette.png)

## Så får du det

Varje release levererar GitPoulpi Desktop bredvid terminalprodukten, med samma
version: ett releasearkiv per system (Windows x86_64, Linux x86_64, macOS på
Apple silicon och Intel), en Windows-installerare och en MSI, `install.sh
--product desktop` för Linux och macOS, och paketet `gitpoulpi-desktop` för
Chocolatey, Scoop, apt och Homebrew (en cask), `GitPoulpi.GitPoulpiDesktop` för
winget och `gitpoulpi-desktop-bin` i AUR. Tabellen och stegen finns i
[Installation](installation.md#gitpoulpi-desktop). Var och en installerar
fönstret med en egen kopia av programmet `gitpoulpi`, bredvid (aldrig över) en
terminalinstallation, och uppdateras genom sin egen kanal precis som
terminalprodukten (se [Uppdateringar](updates.md)).

Du behöver samma saker som terminalgränssnittet (`git` installerat i systemet, 2.34 eller
senare, se [Vad du behöver](installation.md#vad-du-behöver)), utom terminalen och
Nerd Font.

### Från crates.io

Med en aktuell stabil Rust-verktygskedja:

```
cargo install --locked gitpoulpi-desktop
```

Det här kompilerar programmet `gitpoulpi-desktop` till Cargos `bin`-mapp. Det
behöver inget bredvid sig: fönstret startar själv sin bakgrundsprocess.
Startarna för terminalgränssnittet i dess Inställningar letar efter `gitpoulpi`
i samma mapp; `cargo install --locked gitpoulpi-cli` lägger det där. På Linux
behöver bygget utvecklingsfilerna för xcb och xkbcommon (Debian och Ubuntu:
`libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev libvulkan-dev
libfontconfig-dev`). Kör samma kommando igen för att uppdatera;
uppdateringspanelen visar det när en ny release kommer ut.

### Bygga från källkod

Du behöver också en aktuell stabil Rust-verktygskedja. Sedan, från en klon av
repositoryt:

```
cd desktop
cargo build --release
```

Programmet är `desktop/target/release/gitpoulpi-desktop` (`.exe` på Windows).
Från klonens rot gör `./build-desktop.sh` (Windows: `build-desktop`) samma sak
och skriver ut dess storlek; `build-desktop-opti` och `build-desktop-custom`
gör det optimerade och det anpassade bygget (se
[Anpassade byggen](custom-builds.md#skrivbordsfönstret)).
Det första bygget kompilerar det grafiska gränssnittets verktygslåda och tar
flera minuter. Skrivbordskoden har en egen Cargo-arbetsyta i `desktop/`, så den
ingår inte i bygget av rotmappen. Ett program som byggts från källkod uppdaterar
sig inte självt (se [Uppdateringar](updates.md)).

## Första start

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (eller `--repo PATH`, terminalgränssnittets stavning) är ett
  repository eller en mapp inuti ett; utan det används den aktuella mappen.
  Vilken flik som öppnas följer samma regler som i terminalgränssnittet
  (inställningarna för **Startflik** under
  [Inställningar > Allmänt](settings.md#allmänt)).
- Ett fönster: startar du skrivbordsversionen igen medan ett av dess fönster är
  öppet (från en terminal, ett kommandoalias eller en genväg) öppnas mappen som
  en flik i det fönstret, fliken visas om mappen redan är öppen, fönstret tas
  fram och starten avslutas. En start från en genväg, eller från en mapp utanför
  alla repositoryn, tar bara fram fönstret. **Återanvänd öppet fönster**
  (Inställningar > Startare, [`ui.reuse_window`](desktop-toml.md#ui-i-desktoptoml),
  på som standard) stänger av detta: varje start öppnar då ett eget fönster.
- `-a`, `--add [PATH]` öppnar PATH (standard: den aktuella mappen) som en flik i
  det öppna fönstret även när **Återanvänd öppet fönster** är avstängt; om inget
  fönster är öppet startas ett på den mappen. `--no-raise` lämnar fönstret där
  det är, `--new-window` öppnar ett eget fönster en gång.
- `-s`, `--session NAME` ansluter till en annan namngiven session, som
  `--session` gör för CLI:t (se [CLI-referens](cli-reference.md)); med något av
  alternativen ovan används bara ett fönster i den sessionen.
- `--theme`, `--lane-theme` och `--lang` åsidosätter temat, grafens färgpalett
  och språket bara för den här körningen. `-h` visar alternativen, `-V`
  versionen; ett okänt alternativ avvisas med listan.
- `--shortcut install|remove [launcher|desktop|startmenu]` skapar eller tar bort
  fönstrets genväg, precis som **Inställningar > Startare** gör, och avslutas
  utan att öppna något fönster. Installerarna använder det; `launcher`
  (standard) är programmenyn, Startmenyn eller mappen Program.
- På macOS räknas det som en start från en genväg (`--launcher`) att öppna
  paketet `GitPoulpi Desktop.app` från Finder eller Dock.

På Windows kommer fönstret fram. På Linux ber det skrivbordsmiljön att ta fram
det; beroende på skrivbordsmiljön kommer det fram eller markeras bara som att
det vill ha uppmärksamhet. Bara skrivbordsversionens fönster används: ett öppet
terminalgränssnitt får aldrig fliken.

Skrivbordsfönstret behöver inget annat GitPoulpi-program: det startar själv
sessionens bakgrundsprocess när ingen körs. Skrivbordsversionen och
terminalgränssnittet är två separata program, vart och ett med egna
bakgrundsprocesser, så inget av dem hittar, tar fram eller stoppar det andra,
inte ens när båda kommer från samma installation eller samma kopia av
källkoden. Ett `gitpoulpi`-CLI eller en AI-agent som startas från
skrivbordsfönstret (en terminal eller en agent som det öppnar) ansluter till
skrivbordsversionens session, så det som agenten gör syns i fönstret; startade
någon annanstans arbetar de med terminalgränssnittets sessioner.

## Startarens post

**Inställningar > Startare** fungerar som i terminalgränssnittet (se
[Inställningar](settings.md#startare)), med en skillnad: genvägarna som skapas
från skrivbordsfönstret startar skrivbordsfönstret. **Startare: Skapa genväg**
och **Startare: Skapa skrivbordsgenväg** skriver skrivbordsprogrammets egen
post, med namnet `GitPoulpi Desktop` (`GitPoulpi Desktop (dev)` för ett bygge
från en källkodsklon, med ett nummer efter när en annan installation redan har
namnet; raden **Startarnamn** under **Inställningar > Startare** byter namn på
den), i programstartaren eller Start-menyn och på skrivbordet. Posten kör
`gitpoulpi-desktop --launcher` direkt, utan terminal, så **Startflik från
startaren** gäller för den. Dess filer har egna namn, så terminalgränssnittets
genvägar rörs aldrig. På Linux bär posten fönstrets klass (`gitpoulpi-desktop`),
så en docka grupperar fönstret under den. Precis som terminalgränssnittets post
följer den av sig själv, vid varje start, ett flyttat program eller en ny
bläckfiskfärg. Skrivbordsprogrammet har en egen bläckfiskfärg: raden
**Bläckfiskens färg** i dess Inställningar och dess fönster Om GitPoulpi ställer
in den (`desktop_logo_color`), och varken terminalgränssnittets färg eller
skrivbordets ändrar någonsin den andra.

Kommandoaliasen, PATH-posten och filhanterarens meny **Öppna i GitPoulpi** hör
till själva installationen och startar terminalgränssnittet, precis som från
terminalgränssnittets Inställningar.

## Inställningar: en gemensam fil, en fil per gränssnitt

Skrivbordsfönstret öppnar samma inställningsskärm som terminalgränssnittet
(samma sidor, namn, sökning och palettrader) och skriver till tre filer i samma
konfigurationsmapp:

| Fil | Innehåller | Skrivs av |
|---|---|---|
| `config.toml` | Allt gemensamt: repositoryn, konton och integrationer, git-beteende, AI, MCP, uppdateringar, installationer, externa verktyg. | Båda gränssnitten, CLI:t. |
| `tui.toml` | Terminalgränssnittets gränssnittsinställningar och dess `[keybindings]`. | Bara terminalgränssnittet. |
| [`desktop.toml`](desktop-toml.md) | Skrivbordsfönstrets gränssnittsinställningar och dess `[keybindings]`. | Bara skrivbordsfönstret. |

En gränssnittsinställning (språk, tema, grafens färger, layout, kolumner, visning
av diff och bilder, datum, tangentbindningar...) har därför **ett värde per
gränssnitt**: att byta tema i skrivbordsfönstret ändrar inte
terminalgränssnittets, och tvärtom. Klassificeringen av varje nyckel är
`KEY_HOME` i `crates/gitpoulpi-config/src/split.rs`.

- **En första start använder de inbyggda standardvärdena.** `desktop.toml`
  kopieras inte från `tui.toml`: utan filen startar fönstret med språket
  **Auto** och temat **System** (`DesktopUiConfig::default()` i
  `crates/gitpoulpi-config/src/schema/desktop_ui.rs`, som hämtar varje gemensamt
  standardvärde från `UiConfig::default()` i
  `crates/gitpoulpi-config/src/schema/ui.rs`). Ett standardvärde skiljer sig från
  terminalgränssnittets: **Författaravatarer**
  ([`ui.avatars`](desktop-toml.md#ui-i-desktoptoml)) är **graph**
  (terminalgränssnittets är avstängt). Ett uttryckligt värde i filen vinner.
- **Terminal (16 färger) stannar i terminalgränssnittet.** Det temat
  (`terminal`) använder bara terminalens egna 16 färger och går inte att läsa i
  ett fönster: skrivbordsfönstret listar det inte, och
  `gitpoulpi config set desktop.ui.theme terminal` vägrar det. En
  `desktop.toml` eller ett `--theme` som fortfarande anger det får
  standardtemat **System**; filen lämnas som den är.
- **Ändringar som görs någon annanstans gäller inom en sekund**: i en
  textredigerare, via CLI:t eller i ett annat fönster.
- **Från CLI:t** heter skrivbordsnycklarna `desktop.ui.<nyckel>`:
  `gitpoulpi config set desktop.ui.theme nord` skriver `desktop.toml`, och
  `gitpoulpi config path` skriver ut dess sökväg som `desktop_file`. Variabeln
  `GITPOULPI_DESKTOP_UI_<NYCKEL>` åsidosätter en nyckel för en körning, som
  `GITPOULPI_UI_<NYCKEL>` för terminalgränssnittet.
- **Tangentbindningar**: **Inställningar > Tangentbord & mus** redigerar
  tabellen [`[keybindings]`](desktop-toml.md#keybindings) i `desktop.toml`, med
  samma syntax och regler som terminalgränssnittets (se
  [Kortkommandon](keybindings.md#binda-om)).
- `GITPOULPI_CONFIG_DIR` pekar fönstret mot en annan konfigurationsmapp, som för
  alla GitPoulpi-program.

### Inställningar som bara skrivbordsfönstret har

- **Menyrad** (Inställningar > Utseende): Alltid synlig, När Alt trycks ned
  (standard: dold tills `Alt` eller `F10`) eller Aldrig (kommandopaletten når
  fortfarande alla kommandon). Nyckel:
  [`ui.menu_bar`](desktop-toml.md#menyrad-och-zoom).
- **Zoom (%)** (Inställningar > Utseende): zoomen för hela fönstret, från 50
  till 300. Nyckel: [`ui.zoom_percent`](desktop-toml.md#menyrad-och-zoom).
- **Typsnitt** (Inställningar > Utseende): en familj, en storlek och en vikt för
  var och en av delarna gränssnitt, Log, sidofält, detaljer och kod. Nycklar:
  [`ui.font_<area>_*`](desktop-toml.md#typsnitt).
- **Kinesisk, japansk och koreansk text**: i de här tre språken ritar fönstret
  tecknen och deras skiljetecken med ett enda typsnitt för rätt region, det
  första installerade av systemets vanliga (till exempel Microsoft YaHei,
  PingFang SC eller Noto Sans CJK SC för kinesiska). Ett typsnitt du väljer
  under **Typsnitt** går alltid först. För vart och ett av språken erbjuder
  GitPoulpi också ett typsnitt som säkert visar det bra: Noto Sans SC (8 MB),
  Noto Sans JP (5 MB) eller Noto Sans KR (5 MB), från
  `raw.githubusercontent.com` (projektet Noto CJK, SIL Open Font License). Det
  är valfritt. En remsa över Log erbjuder det en enda gång, som en
  rekommendation när inget lämpligt typsnitt är installerat; inget laddas ned
  utan ditt klick, och **Nej tack** kommer ihåg. **Detaljer...** öppnar hela
  förklaringen i Inställningar. När det är nedladdat går det före systemets
  typsnitt. Bara GitPoulpi använder det: det installeras inte i systemet. På
  Windows och macOS ritar det även gränssnittets latinska bokstäver, och kod
  behåller systemets typsnitt. Under **Inställningar > Utseende > Typsnitt**
  och med raderna `Typsnitt:` i kommandopaletten kan du ladda ned typsnittet
  senare eller ta bort det. Filen kontrolleras före användning och sparas med
  sin licens i `~/.local/share/gitpoulpi/fonts` (Linux),
  `%APPDATA%\GitPoulpi\data\fonts` (Windows) eller `~/Library/Application
  Support/GitPoulpi/fonts` (macOS). På en dator utan nätverk lägger du själv
  samma fil där, från [Noto CJK
  2.004](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF),
  under dess eget namn (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf`
  eller `NotoSansKR-Regular.otf`), och startar om fönstret.
- **Radavstånd** och **Storlek på grafens cirklar** (Inställningar > Log &
  graf): utrymmet mellan två Log-rader och storleken på grafens cirklar.
  Nycklar: [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#loggens-utseende).
- **Utseende för merge-commits** (Inställningar > Log & graf): hur grafen
  ritar en merge-commit: Prick med ring (en liten prick med en ring runt),
  Fylld prick (standard, en prick fylld med linjens färg, lite större än de små
  cirklarna) eller Avatar (författarens bild, som på de andra commits, bara när
  **Författaravatarer** är satt till graph eller graf och författare; annars den fyllda pricken). De
  andra commits följer inte inställningen: endast **Författaravatarer** avgör
  om de visar författarens bild. Nyckel:
  [`ui.log_node_style`](desktop-toml.md#loggens-utseende).
- **Utseende för commits** (Inställningar > Log & graf): hur grafen ritar en
  commit utan avatar, alltså alla commits utom merge-commits så länge
  **Författaravatarer** varken är satt till graph eller graf och författare:
  Ring (standard, en liten ihålig ring), Fylld prick (en liten prick fylld med
  linjens färg, lika bred som ringen) eller Prick med ring (en liten prick med
  en ring runt). När **Författaravatarer** är satt till graph eller graf och
  författare visar commits i stället författarens bild; merge-commits följer
  **Utseende för merge-commits**. Nyckel:
  [`ui.log_commit_style`](desktop-toml.md#loggens-utseende).

![Inställningar > Utseende i skrivbordsfönstret, med raderna Menyrad och Zoom (%)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/desktop-settings.png)

Fönstret kommer också ihåg, i `[ui]` i `desktop.toml`, det du ställer in genom
att dra: [fönstrets storlek och position, om det är maximerat och om
Refs-sidofältet och högerpanelen visas och hur breda de är](desktop-toml.md#fönster-och-paneler),
[Log-kolumnernas bredder och commit-kolumnen bredvid en diff](desktop-toml.md#log-kolumner-och-commit-kolumnen).
Log-kolumnernas bredder kan också sparas
[per repository](desktop-toml.md#repospath). Ett värde utanför intervallet i
filen dras tillbaka in i intervallet. Varje nyckel, dess standardvärde och dess
intervall: [Referens för `desktop.toml`](desktop-toml.md).

### Inställningar som skrivbordsfönstret inte visar

De här inställningarna finns bara på grund av vad en terminal är, så
skrivbordets Inställningar utelämnar dem (`offered_to()` i
`crates/gitpoulpi-app/src/settings/rows.rs`, utifrån `TERMINAL_ONLY_SETTINGS` i
`crates/gitpoulpi-app/src/surface.rs` och de nycklar i `KEY_HOME` som bara hör
till `tui.toml`). [Inställningar](settings.md) märker var och en av dem med
*(bara terminalgränssnittet)*.

| Sida | Inställningar |
|---|---|
| Startare | Terminal för genvägar, Öppna igen i den terminalen vid dubbelklick |
| Agenter & MCP | Öppna ett fönster för agenter, Startkommando (custom) |
| Utseende | Textmarkör, Färgdjup |
| Log & graf | Grafritare, Bildprotokoll, Kolumnstorlek |
| Diff & redigerare | Bredd på blame-annoteringar, Merge-redigerare: sida vid sida från (kolumner) |
| Öppna i | Följ aktiva flikens mapp |
| Bilder | Utan bildprotokoll |
| Tangentbord & mus | Kitty-tangentbordsprotokoll, Mus aktiverad, Rader per musskroll |

**Kolumnstorlek** väljer bara hur en kolumngräns greppas. Skrivbordsfönstret
ändrar också storlek på kolumnerna i Log, Radar och commit-kolumnen genom att
dra, alltid med greppet **line**.

Eftersom varje rad på fliken **Allmänt** under **Tangentbord & mus** är en
terminalinställning visar skrivbordsfönstret inte den fliken: sidan öppnas
direkt på **Tangentbindningar**. Detsamma gäller varje flik i Inställningar
utan rader.

## Det som stannar i terminalgränssnittet

Några kommandon är bara meningsfulla i en terminal och saknas i
skrivbordsfönstret, dess menyer och dess palett:

- **Rulla en panel i sidled** (`Alt+Left` / `Alt+Right` i Refs-sidofältet,
  commit-detaljerna, de ändrade filerna och arbetsändringarna, samt **Vy: Rulla
  panelen åt vänster/höger**): skrivbordspanelerna förkortar långa namn med en
  ellips, och deras storlek ändras i stället genom att du drar avdelaren.
- **Flik: Avsluta och cd hit** och **Följ aktiva flikens mapp**: de lämnar ditt
  skal i repositoryts mapp när GitPoulpi avslutas, och ett skrivbordsfönster har
  inget skal runt sig. Se
  [Följa den aktiva flikens mapp](following-the-tab-folder.md).
- Terminalinställningarna som anges ovan (färgdjup, tangentbordsprotokoll,
  musrapportering, bildprotokoll och textersättningen för bilder, textmarkörens
  form, terminalen som startaren öppnar).

Allt annat, från att stage:a enskilda rader till omskrivningsvyn, merge-redigeraren, granskningar, Radar och AI-hjälpen, finns i båda.

Ett nej som i stället föreslår åtgärder (se [Föreslagna åtgärder i stället för nej](log-and-history.md#föreslagna-åtgärder-i-stället-för-nej)) öppnar sin meny vid knappen **Push**, som i terminalgränssnittet. *Skapa en gren här...* och *Välj ett annat namn...* frågar efter namnet i en liten dialogruta.

![Diffen för en fil som inte är stagad, med knapparna Stage hunk och Förkasta hunk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/desktop-diff.png)

## Gester som skiljer sig

Musreglerna i [Mus och gester](mouse-and-gestures.md) gäller, med dessa
skillnader:

- **Rullgardinslistor i Inställningar väljer med ett enda klick**: ett klick på
  en post väljer den och stänger listan, även i rullgardinslistor som har ett
  sökfält.
- **Pekaren byter alltid form**: inget terminalstöd behövs (pekarformerna i
  terminalgränssnittet beror på terminalen, se
  [Muspekarens form](mouse-and-gestures.md#muspekarens-form)).
- **Kopiering går direkt till systemets urklipp**; terminalens
  urklippssekvens (OSC 52) och dess begränsningar över SSH gäller inte.
- **Långa namn förkortas, de rullas inte**: där terminalgränssnittet rullar en
  panel i sidled drar du panelens avdelare för att se mer.
- **Inmatning går via systemets textinmatning**, så döda tangenter och
  inmatningsmetodens teckensammansättning fungerar i redigeraren.
- **`Alt` och `F10`** visar menyraden medan den är dold. Ett kort tryck på `Alt`
  ger raden tangentbordet: pilarna flyttar, `Down` eller `Enter` öppnar en meny,
  och `Esc` eller ett klick någon annanstans döljer den igen. Med menyraden
  inställd på Aldrig gör de ingenting.

## Utvecklare

Hur skrivbordsfönstret byggs, körs och testas står i
[`desktop/README.md`](../../../desktop/README.md); designbeslutet är
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md).
