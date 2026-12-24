[English](../settings.md) · [Čeština](../cs/settings.md) · [Deutsch](../de/settings.md) · [Español](../es/settings.md) · [Français](../fr/settings.md) · [Italiano](../it/settings.md) · [日本語](../ja/settings.md) · [한국어](../ko/settings.md) · [Nederlands](../nl/settings.md) · [Polski](../pl/settings.md) · [Português (Brasil)](../pt-BR/settings.md) · [Português (Portugal)](../pt-PT/settings.md) · [Русский](../ru/settings.md) · **Svenska** · [Türkçe](../tr/settings.md) · [Українська](../uk/settings.md) · [简体中文](../zh-CN/settings.md)

# Inställningar

Öppna Inställningar med `Ctrl+,`, `Ctrl+N` och sedan `,`, kugghjulet i
titelraden (till vänster om `×`), eller `Ctrl+P` > *Inställningar*. Inställningsskärmen ersätter
fönstret medan den är öppen. Stäng den med `✕` uppe till höger, `Esc` eller `q`. Den frågar först bara när en stängning skulle förlora något (se [Stänga Inställningar](#stänga-inställningar)).

Ändringar sparas direkt: gränssnittsinställningar (tema, layout, kolumner, diff- och
bildvisning, genvägar...) i `tui.toml`, allt annat i `config.toml`, båda i din
konfigurationsmapp ([varför två filer](config-reference.md#två-filer-configtoml-och-tuitoml)). Varje nyckel, dess standardvärde och dess miljövariabel beskrivs på sidan för dess fil: [`config.toml`](config-toml.md) eller [`tui.toml`](tui-toml.md). Den här sidan
beskriver inställningsskärmen.

**Desktop.** [GitPoulpi Desktop](desktop.md) öppnar samma skärm och skriver sina
gränssnittsinställningar till [`desktop.toml`](desktop-toml.md) i stället för `tui.toml`, så varje
gränssnitt behåller sitt eget tema, språk, layout och sina egna tangentbindningar. En rad märkt
*(bara terminalgränssnittet)* visas inte där; en rad märkt *(bara skrivbordsfönstret)* finns bara där.

![Inställningsskärmen: en sökruta och sidlistan till vänster, sidan Allmänt till höger](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings.png)

## Använda inställningsskärmen

| För att | Gör så här |
|---|---|
| Flytta mellan sidlistan och alternativen | `Tab` / `Shift+Tab`, eller klicka. |
| Flytta | `j` / `k` eller piltangenterna. |
| Ändra ett alternativ | `Enter` eller `Space`, eller klicka på dess värde. Se nedan. |
| Stänga | Klicka på `✕`, eller tryck `Esc` eller `q`. Medan ett fält, en rullgardinslista eller en bekräftelse är öppen stänger `Esc` bara den. |

Vad `Enter` eller `Space` gör beror på raden:

- En kryssruta växlar.
- En rullgardinslista öppnas. Piltangenterna väljer, `Enter` godtar.
- Ett text- eller talfält börjar redigeras. Piltangenterna, `Home`, `End`,
  `Backspace` och `Delete` fungerar, och ett klick placerar markören. `Enter`,
  `Tab`, `Up`, `Down` eller ett klick någon annanstans sparar värdet. `Esc`
  avbryter. Ett avvisat värde stannar kvar i fältet, i rött, och statusraden
  anger orsaken.
- En rad med knappar (**Skapa**, **Ta bort**, **Testa**...) visar bara de knappar som gäller
  just nu. `Left` / `Right` väljer en, `Enter` trycker på den, eller klicka på den. En knapp
  som tar bort något frågar först.

På varje sida börjar värdena i en gemensam kolumn, så etiketterna står på rad till vänster
och fälten på rad till höger. En text eller ett tal är ett tonat band, ett val är ett band
som slutar med `▾`, en kryssruta är `[x]`. En lång etikett radbryts i stället för att kapas,
och i ett smalt fönster flyttas värdet under sin etikett.

En nedtonad rad säger varför den är inaktiv. Till exempel är **Styrka på radfärgning**
nedtonad medan **Bakgrund för grafspår** är **Av**.

### Listor

Sidor som redigerar flera objekt av samma slag (Profiler, AI, Arbetsflöde, Öppna i,
Bilder) visar dem som en **lista till vänster och det valda objektets fält till höger**.
I ett smalt fönster ligger listan ovanför fälten. Listan ser likadan ut överallt:

- En rads märke visar dess tillstånd: `●` den aktiva profilen, `★` standardposten, `⚠`
  ett objekt som inte är klart (en profil utan e-post), med orsaken där detaljerna annars
  skulle stå.
- Under listan: **+ Lägg till**, **Duplicera**, **Ta bort**, `↑` och `↓`. En knapp som inte
  går att använda just nu (`↑` på första raden) är nedtonad. **+ Lägg till ▾** öppnar en
  rullgardinslista där sidan erbjuder förinställningar eller slag.
- **Ta bort** frågar först, utom för ett objekt du nyss lagt till och inte ändrat.
- Dra en rad för att flytta den; ett streck visar var den hamnar och `Esc` avbryter
  dragningen. Ett dubbelklick går in i objektets fält.

| Tangent | Gör |
|---|---|
| `Up` / `Down`, `Home` / `End`, `PageUp` / `PageDown` | Välj ett objekt. |
| `Insert` | Lägg till ett objekt (öppnar rullgardinslistan när det finns en). |
| `Ctrl+D` | Duplicera objektet. |
| `Delete` | Ta bort objektet, efter en bekräftelse. |
| `Alt+Up` / `Alt+Down` | Flytta objektet upp eller ned. |
| `Enter` eller `Right` | Gå till objektets fält. |
| `Left` | Tillbaka till sidlistan. |
| `Alt+Left` / `Alt+Right` | Växlar mellan fliken Allmänt och listfliken (var som helst på sidan). |

Varje sådan sida har två **underflikar** under rubriken, så att en inställning för sidan aldrig förväxlas med en egenskap hos det valda objektet: **Allmänt**, sidans egna inställningar (den aktiva profilen, standardposten, instruktionerna som varje AI-åtgärd får, arbetsflödesmallen ...), och en flik uppkallad efter objekten (**Profiler**, **Profiler (anslutningar)**, **Poster**, **Redigerare**, **Regler**) med listan och det valda objektets fält. En sida öppnas på **Allmänt**; inställningarna minns fliken du lämnade varje sida på tills du avslutar, och likaså rullningspositionen och den markerade raden på varje sida (och flik). Klicka på en flik eller tryck `Alt+Left` / `Alt+Right`. Sökrutan, inställningsraderna (`Inställningar:`) i kommandopaletten och länkarna som säger ”ställ in i inställningarna” öppnar fliken där inställningen finns.
[Tangentbord & mus](#tangentbord--mus) har samma två flikar (**Allmänt**, **Tangentbindningar**).

Tangenterna kan bindas om under **Tangentbord & mus** (kontexten *preferences*, se
[Kortkommandon](keybindings.md)).

### Redigerare med flera rader

Inställningar som innehåller flera rader (till exempel sökvägarna för delvis utcheckning, beskrivningen i commitmallen, basgrenarna för konfliktförebyggande och arbetsflödeshookarna) öppnas i en liten redigerare med `Enter` eller ett klick; `Ctrl+S` behåller texten och `Esc` kastar den. Musen fungerar där som i vilket textfält som helst:

- Ett klick placerar markören där du klickade.
- Att dra markerar text; hjulet rullar.
- Ett dubbelklick markerar ordet under pekaren.
- `Shift` + klick utvidgar markeringen från markören till pekaren.

Tangentbordet erbjuder samma sak: `Shift` med piltangenterna markerar, `Ctrl` med piltangenterna hoppar ord för ord, `Ctrl+A` markerar allt, `Ctrl+C` och `Ctrl+X` kopierar och klipper ut.

### Stänga Inställningar

`✕`, `Esc` och `q` gör samma sak. Inställningar tillämpar varje ändring direkt, så oftast
stängs de bara. De frågar **Stänga Inställningar?** först när något skulle gå förlorat:

- sidan **Arbetsflöde** har ändringar som inte är sparade;
- meddelandemallen för commits har ändringar som inte är sparade;
- en profil saknar författarens e-post (commits den gör kan inte tillskrivas dig).

Rutan erbjuder **Gå dit** (öppnar den sidan), **Förkasta och stäng** eller **Stäng ändå**,
och **Avbryt**. De små redigerarna inuti Inställningar (en AI-instruktionstext, en
arbetsflödeshook, sökvägarna för delvis utcheckning) har egna `✕` och frågar
**Förkasta ändringar?** bara när deras text har ändrats.

### Popuper över Inställningar

Rubrikraden visar programmets bläckfisk och namn, som huvudfönstrets. Klicka på
bläckfisken för att öppna Om.

Några fönstergemensamma popuper öppnas över Inställningar och lämnar tillbaka
dem som de var (sidan, rullningsläget och osparade ändringar i Arbetsflöde eller
mallar finns kvar):

- kommandopaletten (`Ctrl+P`),
- temaväljaren (`Ctrl+N t`, **App: Byt tema...**), som förhandsvisar varje tema
  på Inställningar själva; `Esc` sätter tillbaka det förra temat,
- språk- och grafikfärgsväljarna (`Ctrl+N` och sedan samma bokstäver som i
  huvudfönstret),
- arbetsytesökningen (`Ctrl+Alt+F`),
- Om (`Ctrl+N a`, bläckfisken eller **Hjälp: Om GitPoulpi**) och hjälpöverlägget
  (`?`).

Stäng var och en med `Esc`, dess egen `✕` eller ett klick utanför. Kommandon som
verkar på det Inställningar täcker (en flik, en gren, en diff...) listas i
paletten men är nedtonade med ”stäng Inställningar först”, och `Ctrl+N`-
kortkommandona för dem visar den raden på Inställningars nedre kant: stäng
Inställningar och kör dem sedan.

`Ctrl+N` visar ett märke på varje kontroll på sidan: sökrutan, sidlistan (ett enda märke, på den aktuella sidan), underflikarna, listan och dess knappar, varje fält på skärmen och stängningskorset. Tryck på märkets tecken så händer detsamma som vid ett klick på kontrollen: ett textfält öppnas för redigering, en kryssruta kryssas, en rullgardinslista öppnas, en knapp körs. `Esc` avbryter. Ett fält som rullats utom synhåll har inget märke. Medan du skriver i ett fält, eller en rullgardinslista, en redigerare eller sökningen är öppen, tillhör `Ctrl+N` den. Se [Märken](keybindings.md#märken).

### Sökrutan

Rutan överst i sidlistan söker i namnet och beskrivningen på varje alternativ på
varje sida. Klicka på den, eller tryck `/` eller `Ctrl+F`, och skriv. En lista med
träffar fälls ned. Varje träff visar alternativet och dess sida. `Up` / `Down`
väljer, `Enter` går till alternativet, `Esc` stänger listan.

![Sökning i Inställningar efter ”diff”: de matchande alternativen från sidorna AI och Diff & redigerare](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-search.png)

## Inställningar från kommandopaletten

De flesta inställningar kan ändras utan att öppna den här skärmen: skriv `Inställningar:` eller `Settings:` i kommandopaletten (`Ctrl+P`). Raderna skapas från sidornas egna fält, så en ny inställning dyker upp på båda ställena.

- En kryssruta är **Inställningar: växla ...**. Den växlar direkt och raden visar `[x]` eller `[ ]`.
- En rullgardinslista är **Inställningar: ...**. `Enter` begränsar paletten till dess värden, det nuvarande markeras `nuvarande`; `Enter` på ett värde väljer det.
- Ett tal eller en text öppnar en inmatning med det nuvarande värdet. Ett värde som sidan skulle neka (inget tal, utanför intervallet) nekas på samma sätt och inmatningen förblir öppen.
- En inställning som behöver sin sida (en lista, en kombination med alternativ som upptäcks vid körning) öppnar Inställningar på den.

![Kommandopaletten filtrerad på Settings: med en rad per inställning och dess aktuella värde till höger](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/palette-settings.png)

Ett värde sparas i sin fil (`tui.toml` eller `config.toml`) och tillämpas precis som sidan gör. De engelska orden i inställningens nyckel (`remember tabs`) hittar raden på alla språk.

## Sidorna

Sidlistan har två grupper:

- **Inställningar**: globala inställningar.
- **Repo-specifika inställningar**: inställningar för den aktiva flikens
  repository. De visas bara medan ett repository är öppet.

### Allmänt

![Rullgardinslistan Språk på sidan Allmänt: Auto och de sjutton språken, med ett sökfält](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-language.png)

| Alternativ | Vad det gör |
|---|---|
| **Språk** | Gränssnittsspråket: **Auto** (ditt systemspråk, annars engelska), English, Français, Español, Português (Brasil), Português (Portugal), Italiano, Deutsch, 简体中文, 日本語, 한국어, Русский, Українська, Polski, Čeština, Nederlands, Svenska, Türkçe. Det gäller direkt, utan omstart. Månadsnamn och datum i Log följer det. Miljövariabeln `GITPOULPI_LANG` (till exempel `GITPOULPI_LANG=fr`) åsidosätter det här valet. Utdata från CLI och MCP förblir på engelska. |
| **Översätt git-termer** | Av som standard: commit, push, pull, stash, tag och de andra git-termerna förblir engelska på alla språk. På: språkets egna git-vokabulär används (franska: *Tirer*, *Pousser*, *Remiser*, *Étiquette*). Gäller direkt. |
| **Engelska git-ord** | Bara för japanska, koreanska och kinesiska: visar *stage*, *unstage*, *staged* som engelska ord i stället för deras transkription. Ingen effekt medan **Översätt git-termer** är på. |
| **Kom ihåg flikar** | Öppnar den senaste sessionens flikar igen vid start. När den är av öppnar en start i ett repository bara det repositoryt, och en start utanför ett repository börjar på Hem utan repositoryflik. Kräver omstart. |
| **Aktivera Radar** | På som standard ([`general.radar_enabled`](config-toml.md#general)). Av döljer Radar-fliken, dess palettkommandon och `Alt+R`, och inget hämtas för den i bakgrunden. Gäller direkt. Se [Radar](radar.md#stänga-fliken-eller-stänga-av-radar). Visas inte i ett bygge utan Radar. |
| **Startflik i ett repository** | Fliken som en start öppnar på när mappen den startar i ligger i ett repository ([`general.startup_tab_in_repo`](config-toml.md#general)): **Aktuellt repository** (standard, det repositoryts flik, öppnad vid behov), **Senaste fliken** (fliken som var aktiv vid senaste avslutet), **Hem**, **Radar**. Ett repository som anges med `--repo` öppnar alltid sin egen flik. **Senaste fliken** blir Hem när **Kom ihåg flikar** är av eller inget är sparat; **Radar** blir Hem när Radar är av eller saknas i bygget. Läses en gång vid start; kräver omstart. |
| **Startflik utanför ett repository** | Fliken som en start öppnar på när mappen den startar i inte är ett repository (till exempel en användarmapp) ([`general.startup_tab_outside_repo`](config-toml.md#general)): **Hem** (standard), **Senaste fliken**, **Radar**. **Senaste fliken** blir Hem när **Kom ihåg flikar** är av eller inget är sparat; **Radar** blir Hem när Radar är av eller saknas i bygget. Läses en gång vid start; kräver omstart. |
| **Startflik från startaren** | Fliken som en start öppnar på när GitPoulpi startas från genvägen på skrivbordet eller i Startmenyn som det skapade (den skickar `--launcher`), oavsett mapp ([`general.startup_tab_launcher`](config-toml.md#general)): **Senaste fliken** (standard), **Hem**, **Radar**. Har företräde framför de två inställningarna ovan. **Senaste fliken** blir Hem när **Kom ihåg flikar** är av eller inget är sparat; **Radar** blir Hem när Radar är av eller saknas i bygget. Genvägar från en äldre version får flaggan vid nästa start. Läses en gång vid start; kräver omstart. På Windows skrivs även en kopia som du fäst i aktivitetsfältet om vid nästa start, och en start utan skal runt sig (dubbelklick, själva exe-filen fäst i aktivitetsfältet) räknas som en start från startaren. |
| **Gruppera worktree-flikar** | På som standard ([`general.group_worktree_tabs`](config-toml.md#general)). Flikarna för ett repos länkade worktrees står direkt efter repots flik, och en bortdragen worktree-flik hoppar tillbaka dit. Av lämnar flikarna där du lägger dem. Att slå på det grupperar de öppna flikarna på nytt. |
| **Standardmapp för kloning** | Där Klona-dialogen börjar. Tomt: `%USERPROFILE%\source\repos` på Windows, `~/src` annars. |
| **Klona-dialogen startar på** | Källan som Klona-dialogen öppnas på ([`repos.clone_start_source`](config-toml.md#repos-session)): **Senast använd** (standard, källan som visades när dialogen stängdes sist, genom kloning eller avbrott), **Klona med URL** eller en av dina anslutna integrationer. En källa som inte längre är tillgänglig ersätts av Klona med URL. En kloning som startas från Radarn behåller sin egen källa. |
| **Standardmapp för bläddring** | Där Bläddra öppnas. Tomt: den senaste mappen du använde, annars din hemmapp. |
| **Plats för repositorydata** | Var GitPoulpi lagrar sina data per repository ([`session.per_repo_state_dir`](config-toml.md#repos-session)): **Inuti .git** (standard: inget dyker upp i din arbetskatalog och alla worktrees delar det), **I arbetskatalogen** (en mapp `.gitpoulpi`; krävs för att checka in en `workflow.toml` för teamet) eller **I min användardatamapp** (utanför repositoryt). En mapp `.gitpoulpi` som en äldre version lämnat flyttas till den nya platsen första gången den behövs och tas bort när den är tom; en fil som git spårar (en incheckad `workflow.toml`) flyttas eller raderas aldrig och förblir läsbar. |
| **Standardnamn på gren** | Den första grenen i ett repository du skapar med Init. Tomt: git bestämmer. Den byter inte namn på någon befintlig gren. |
| **Visa ref-ändringar direkt** | Av som standard ([`general.optimistic_display`](config-toml.md#general), gäller direkt). På visar borttagning, namnbyte, skapande eller snabbspolning av en gren, och skapande, flytt eller borttagning av taggar, sitt resultat innan åtgärden är klar: pillen försvinner, flyttas eller dyker upp direkt, ritad i kursiv som väntande tills det verkliga resultatet kommer. Om åtgärden misslyckas går Log och Refs-panelen tillbaka till det verkliga läget och statusraden säger att ändringen som visades i förväg har tagits tillbaka. Medan en ref väntar skickas inte en annan åtgärd på den (en checkout, en merge, en push av den taggen...): statusraden säger vilken åtgärd den väntar på. |
| **Loggnivå**, **Behåll loggfiler**, **Största storlek för en loggfil** | Programloggen bakom aktivitetsloggen: den mest utförliga nivån som spelas in ([`log.level`](config-toml.md#log-programloggen)), hur länge filer sparas (ett heltal och en enhet, dagar, veckor, månader eller år, på en rad: klicka på talet för att skriva det, Upp och Ned stegar det, Tab går till enheten och Enter öppnar dess lista; högst 10 år, standard 1 vecka, [`log.retention_days`](config-toml.md#log-programloggen) och [`log.retention_unit`](config-toml.md#log-programloggen)) och storleken då en dags fil roteras (ett tal och MiB eller GiB, 1 MiB till 1 GiB, [`log.max_file_mb`](config-toml.md#log-programloggen) och [`log.max_file_unit`](config-toml.md#log-programloggen)). |
| **Visa hur lång tid åtgärder tar**, **Utökad loggning** | Fliken Git-åtgärder i aktivitetsloggen: varje åtgärds tid ([`log.timings`](config-toml.md#log-programloggen), på som standard) och även bakgrundsarbetet, uppdatering och auto-fetch ([`log.extended`](config-toml.md#log-programloggen), av som standard). Se [När något misslyckas](troubleshooting.md#aktivitetsloggen). |
| **Visa git-tider i aktivitetsloggen** | Varje git-anrop som fönstret gör, med den backend som körde det (libgit2, systemets git eller Git i WSL), varje git-process med sina argument, den åtgärd den hör till och hur lång tid den tog, samt tiden från en åtgärds svar till omritningen ([`log.git_timings`](config-toml.md#log-programloggen), av som standard, gäller direkt). Använd det för att jämföra backends eller inställningar på en och samma dator. Se [När något misslyckas](troubleshooting.md#aktivitetsloggen). |
| **Ångra aktiverat**, **Djup på ångrahistoriken**, **Spela in ändringar gjorda utanför GitPoulpi** | Gruppen **Ångrahistorik**. Slår på eller av Ångra och anger hur många operationer det behåller (standard 100, `0` betyder obegränsat). Att stänga av Ångra raderar ångrahistoriken, efter en bekräftelse. Den sista inställningen spelar också in vad ett skal eller en agent gör med grenar, taggar, stashar och HEAD. Se [Ångra och gör om](undo-redo.md). |

Palettkommandot **App: Byt språk...** (`Ctrl+N l`) öppnar samma språklista. Där
förhandsvisas det markerade språket live; `Enter` behåller det och `Esc`
återställer det förra.

### Startare

Sidan **Startare** (`gitpoulpi ui show settings launcher`) skapar en genväg som startar GitPoulpi från
operativsystemets startare, i den terminal du väljer.

**Den här installationen** (sidans första grupp). Varje GitPoulpi på en dator (en dev-utcheckning, ett paket, en portabel kopia) har sitt eget startarnamn, sin egen färg, sina egna alias och sin egen filhanterarpost, sparade i en egen tabell `[installation.settings.<id>]` i `config.toml`; en ändring här rör aldrig en annan installation. Inget av det journalförs (det är systemintegration; **Ta bort** är vägen tillbaka).

| Rad | Vad den gör |
|---|---|
| **Installation** | Skrivskyddad: sorten, mappen och miljön för den här installationen. På en smal sida klipps mappen i mitten med en ellips; hjälpraden under raden har hela texten. |
| **Startarnamn** | Namnet på den här installationens genvägar och filhanterarpost. Vägras när en annan installation som fortfarande finns har det namnet. Att ändra det byter namn på de genvägar som den här installationen redan har (Startmenyn, skrivbordet, startposten i programlistan) och byter etikett på dess filhanterarpost på plats; ingen skapas. Den primära heter alltid `GitPoulpi`. I [GitPoulpi Desktop](desktop.md#startarens-post) namnger den här raden i stället skrivbordsprogrammets egna startare (tomt: `GitPoulpi Desktop`). |
| **Ta med versionen i startarnamnet** | Lägger till `<major>.<minor>` i namnet (`GitPoulpi 1.2`); av som standard, eftersom genvägarna byter namn vid varje uppdatering. |
| **Bläckfiskens färg** | Färgen på den här installationens bläckfisk och genvägar (samma val som i Om-fönstret). I [GitPoulpi Desktop](desktop.md#startarens-post) är den här raden skrivbordsprogrammets egen färg (`desktop_logo_color`); de två färgerna ändrar aldrig varandra. |
| **Gör till primär** | Den primära äger det vanliga namnet `GitPoulpi`, de äldre genvägarna och de `ui.*`-nycklar som äldre byggen läser; ingen är primär som standard. Frågar först när en annan installation är det. Den tidigare primära behåller sina startare under sitt eget namn (Windows och Linux). Ett rollbyte (att bli primär eller avsäga sig rollen) byter namn på den här installationens genvägar på plats, så det finns aldrig ett ögonblick utan genvägar, och flyttar dess filhanterarpost till det nya namnet. |
| **Miljö** | Installationer i samma miljö delar fönster, daemoner och ångrahistorik; standard är installationens egen. En ändring kräver att den här installationens öppna fönster startas om. |
| **Undermeny i filhanterarmenyn** | Samlar filhanterarposten under en undermeny med det namnet; installationer som anger samma namn delar en. Inte tillgängligt i macOS; Nemo och Thunar visar alltid posten i roten. |
| **Annan: \<namn\>** | De andra installationerna på den här datorn. En vars mapp är borta har en knapp **Glöm** (frågar först) som tar bort dess post och de startare, alias och filhanterarposter den lämnade efter sig. |
| **Äldre startare** | Så länge ingen är primär listas startare som ett äldre bygge har skapat under det vanliga namnet, med **Gör till primär** och **Ta bort äldre startare** (frågar först). En engångsnotis i statusraden pekar hit. |

Paletten har **Startare: Gör till primär installation**, **Startare: Ta bort äldre startare** och **Startare: Glöm borta installationer**, och varje rad är en `Settings:`-post. Kommandoaliasraderna nedan hör till den här installationen (`gpd` / `gpda` föreslås för en dev-utcheckning); ett alias som en annan installation har skapat visas som **Används av \<namn\>** och kan inte skapas här.

| Rad | Vad den gör |
|---|---|
| **Terminal för genvägar** *(bara terminalgränssnittet)* | [`ui.launch_terminal`](tui-toml.md#ui-i-tuitoml): **Automatiskt**, **Systemets standard** eller en av terminalerna som hittats på den här datorn (samma identifiering som för **Öppna i**). Automatiskt: Windows Terminal på Windows (annars WezTerm, Alacritty, den vanliga konsolen), `xdg-terminal-exec` på Linux (Omarchy; annars den första terminal som hittas), Terminal på macOS, om inte iTerm2, Ghostty, WezTerm eller kitty är installerad. |
| **Öppna igen i den terminalen vid dubbelklick** *(bara terminalgränssnittet)* | Endast Windows ([`ui.relaunch_in_terminal`](tui-toml.md#ui-i-tuitoml)). Ett dubbelklick på exe-filen öppnar standardkonsolen, som ritar bilder dåligt: GitPoulpi öppnar sig då igen i den valda terminalen och det första fönstret stängs. Görs inte när programmet startades från en terminal. |
| **Visa det öppna fönstret vid klick** | [`ui.reuse_window`](tui-toml.md#ui-i-tuitoml) (på som standard). Ett klick på en GitPoulpi-genväg (`gitpoulpi launch`) visar fönstret för en GitPoulpi som redan är öppen i stället för att starta en till. En ny terminal startas bara om ingen är öppen, inställningen är av eller fönstret inte kan komma fram. Det kommer fram i Windows, i WezTerm och i Hyprland; på andra Linux-skrivbord startar klicket fortfarande ett nytt fönster. Används inte i macOS (Dock gör redan det). Håll ned **Shift** när du klickar (Windows) eller använd startarens åtgärd **Nytt fönster** (Linux) för att medvetet öppna ett till fönster; `gitpoulpi launch --new-window` gör det från ett skript. |
| **Kommandoalias** | [`ui.command_alias`](config-toml.md#ui-i-configtoml): en rullgardinslista med **Inget** och `gp`, eller skriv ett eget namn (bokstäver, siffror, `-`, `_`, `.`; inga mellanslag eller sökvägstecken). Knappen **Skapa** på raden gör att namnet startar GitPoulpi (den blir **Ta bort** när aliaset finns, och tar bort varje alias som GitPoulpi har skapat). En varning visas under raden när namnet redan kör något annat i din PATH, och i Windows när PowerShell har ett inbyggt alias med det namnet (`gp` är `Get-ItemProperty` där, och det går före varje fil). Ett skalalias eller en skalfunktion syns inte härifrån: oh-my-zsh definierar `gp` själv och det går före vårt. Varje installation har sitt eget namn; bara den primära utgår från det delade `ui.command_alias`, och aldrig med ett namn som en annan installation redan använder. |
| **Alias för ny flik** | [`ui.command_alias_add`](config-toml.md#ui-i-configtoml): ett andra kommando, till exempel `gpa`, som öppnar den aktuella mappen som en ny flik i den GitPoulpi som redan körs (`gitpoulpi --add`) i stället för att starta en till; om ingen körs startar det GitPoulpi som vanligt, och om flera körs frågar det vilken som ska få fliken. En rullgardinslista med **Inget**, `gpa` och aliasnamnet följt av `a`, eller skriv ett eget namn (samma regler som ovan). Den enda knappen **Skapa** gör båda kommandona, **Ta bort** tar bort varje kommando som GitPoulpi har skapat; var och en har en egen statusrad. I Linux och macOS är det ett skript på två rader, i Windows en `.cmd`. Se [CLI-referensen](cli-reference.md#lägg-till-en-mapp-i-det-öppna-fönstret). |
| **Lägg till GitPoulpi i PATH** | Lägger mappen som GitPoulpi körs från och aliasmappen i din PATH, för nya terminaler. Radens knapp heter **Lägg till** eller **Ta bort**, och **Ta bort** tar bort exakt det som lades till. Mappar som redan finns i PATH lämnas orörda (raden säger då **finns redan i PATH**). |
| **Linux: Appstartare** | Skriver `~/.local/share/applications/gitpoulpi.desktop` (följer `XDG_DATA_HOME`) och ikonen i `~/.local/share/icons/hicolor/256x256/apps`. På Omarchy är posten densamma som `omarchy-tui-install` skapar (`xdg-terminal-exec --app-id=TUI.tile -e <exe>`); för andra terminaler motsvarande kommando (`kitty --class gitpoulpi`, `wezterm start --class gitpoulpi --`, `alacritty --class gitpoulpi -e`, `foot --app-id=gitpoulpi`, ...). Varje post kör sitt kommando genom `gitpoulpi launch --`, som visar en GitPoulpi som redan är öppen (se **Visa det öppna fönstret vid klick**). |
| **Linux: Skrivbord** | Samma post i din skrivbordsmapp, om du har en. |
| **Windows: Startmenyn** | `GitPoulpi.lnk` i `%APPDATA%\Microsoft\Windows\Start Menu\Programs`. En kopia som fästs i aktivitetsfältet följer själv ändringar av ikon och färg; om ikonen ändå förblir gammal, lossa den och fäst den igen (högerklicka på posten i Startmenyn, sedan **Fäst i aktivitetsfältet**). |
| **Windows: Skrivbord** | `GitPoulpi.lnk` på ditt skrivbord. |
| **macOS: Mappen Program** | `~/Applications/GitPoulpi.app`, ett litet paket som öppnar terminalen med GitPoulpi. |

Varje rad visar sitt tillstånd: **inte skapad**, **skapad**, **föråldrad, uppdateras...**
(exe-filen har flyttats eller en annan terminal har valts; GitPoulpi skriver om den själv inom en sekund, så du ser det sällan) eller **en fil som inte är från GitPoulpi finns där** (en fil
med det namnet finns och skapades inte av GitPoulpi, så den rörs aldrig).
**Ta bort** raderar bara filer som GitPoulpi skapat (de har markeringen `X-GitPoulpi=1`).
Ikonen är bläckfisken i din logotypfärg (Om GitPoulpi > färg); på Linux har varje färg sitt eget ikonnamn, så en startare som cachar ikoner visar den nya färgen. När en genväg väl är skapad håller den sig uppdaterad av sig själv: ändrar du färgen eller flyttas terminalen eller exe-filen skriver GitPoulpi om de genvägar det skapat (aldrig en det inte skapat, och det skapar aldrig en ny), vid start och medan det körs. Det finns ingen knapp Uppdatera; bara **Skapa** (för en genväg som inte finns än) och **Ta bort**.

**Gruppering i aktivitetsfältet och dockan.** GitPoulpi körs i ett terminalfönster, så aktivitetsfältet visar det normalt under terminalens ikon, utan punkten ”körs” under den fästa GitPoulpi-ikonen. Windows: genvägarna bär AppUserModelID `GitPoulpi.GitPoulpi`, och en GitPoulpi som startats från en av dem ger sitt terminalfönster samma ID och sin ikon (den hittar fönstret via terminalprogrammet som kör den, annars genom att ge det en unik titel en stund, och behåller `GitPoulpi` som fönstertitel; stegen syns i aktivitetsloggen som `window grouping: ...`), så fönstret hamnar under den fästa GitPoulpi-ikonen. Håll ned **Shift** när du klickar på den fästa ikonen för att öppna ett nytt fönster i stället för att visa det öppna. Ett terminalfönster med flera flikar flyttas som en helhet: alla dess flikar grupperas under GitPoulpis ikon så länge GitPoulpi körs i det. Genvägar och fästa objekt i aktivitetsfältet som gjorts tidigare skrivs om av samma synkronisering; visar ett fäst objekt fortfarande terminalens ikon, lossa det och fäst det igen. Ikonfilens namn innehåller en hash av bilden (`gitpoulpi-<hash>.ico` i GitPoulpi-mappen under lokala appdata), så en ny logofärg når även den fästa knappen; äldre filer tas bort så snart ingen genväg använder dem. Linux: kitty, foot, Alacritty, WezTerm och Ghostty startas med fönsterklassen `gitpoulpi` och `.desktop`-posten anger den (`StartupWMClass`), så en dock grupperar fönstret under startarens ikon; andra terminaler behåller sin egen ikon. macOS: inget att göra, Dock grupperar per app.

![Inställningar > Startare: terminalen för genvägar, startarbygget, kommando- och ny-flik-alias, aliasstatus och PATH-kontrollen](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-launcher.png)

#### Kommandoalias och PATH, per system

| System | Alias | PATH |
|---|---|---|
| Linux, macOS | En symbolisk länk `~/.local/bin/<namn>` till `gitpoulpi`. En länk kan inte bära en markering, så den räknas som vår när dess mål är en fil som heter `gitpoulpi` (eller `gitpoulpi-tui`, det gamla målet, som skrivs om till `gitpoulpi` automatiskt); en vanlig fil, eller en länk till något annat, är **inte vår** och ersätts eller tas aldrig bort. | Ett block mellan `# >>> GitPoulpi PATH (X-GitPoulpi=1) >>>` och `# <<< GitPoulpi PATH <<<` i `~/.bashrc` och `~/.zshrc` (de som finns; `~/.zshrc` i macOS, annars `~/.bashrc` när ingen av dem finns), och `~/.config/fish/conf.d/gitpoulpi-path.fish` när fish är konfigurerat. Ta bort raderar blocket (eller fish-filen) och inget annat. |
| Windows | `%LOCALAPPDATA%\Programs\GitPoulpi\bin\<namn>.cmd`, ett kort skal som innehåller `REM X-GitPoulpi=1` (det exporterar också `GITPOULPI_CMDCMDLINE`, som gör att en start från adressfältet känns igen). | Användarens PATH i `HKCU\Environment`, skriven via PowerShell, följd av ett `WM_SETTINGCHANGE`-meddelande så att nya program ser den. Värdet `GitPoulpiPathAdded` registrerar vad som lades till, och Ta bort tar bara bort det. |

Nya terminaler ser ändringen av PATH, inte de som redan är öppna. Ingen av åtgärderna journalförs: det finns inget Ångra för dem, **Ta bort** är vägen tillbaka.

Paletten har samma åtgärder (**Startare: Skapa genväg**, **Startare: Skapa
skrivbordsgenväg**, **Startare: Ta bort genvägar**, **Startare: Skapa kommandoalias**, **Startare: Ta bort kommandoalias**, **Startare: Lägg till i PATH**, **Startare: Ta bort från PATH**), och
`gitpoulpi desktop shortcut status|install|remove [--where launcher|desktop|startmenu]`
gör det från ett skript.

#### Skriva i adressfältet i Utforskaren (Windows)

Skriv aliaset (`gp`) eller `gitpoulpi` i adressfältet i ett Utforskaren-fönster och tryck Enter: GitPoulpi öppnas i terminalen som valts i **Terminal för genvägar**, på mappen som fönstret visar, utan att öppna **Senaste fliken**. Med **Visa det öppna fönstret vid klick** på och en GitPoulpi redan öppen blir mappen i stället en ny flik i det fönstret.

- **`gp` (kommandoaliaset).** När aliaset finns registrerar skapandet också `gp.exe` under `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths`, som pekar på `gitpoulpi-launch.exe`, och Ta bort raderar den nyckeln (bara när den är vår). När mappen med aliaset finns i din PATH (**Lägg till GitPoulpi i PATH**) kör Windows `.cmd`-skalet först, och ett konsolfönster kan blinka till en kort stund innan GitPoulpi visas. Ett skal som skrivits av en äldre version skrivs om automatiskt när Inställningar läser aliaset.
- **`gitpoulpi`.** Fungerar när **Filhanterarmeny** är installerad: Installera registrerar också `gitpoulpi.exe` under App Paths. Utan den hittas `gitpoulpi` bara när GitPoulpis mapp finns i din PATH, och då kan konsolen blinka till som ovan.

File Explorer behåller den PATH som gällde när du loggade in i Windows: en mapp som läggs till i PATH senare syns där först efter att du loggat ut och in igen. Fram till dess hittas bara posterna under App Paths, och ett namn som Windows inte hittar öppnas som webbadress i webbläsaren.

Linux och macOS har inget motsvarande: filhanterarnas platsfält kör inga program. Använd posten i **Filhanterarmeny** eller kommandoaliaset i en terminal.

#### Filhanterarmeny (Öppna i GitPoulpi)

Under genvägarna lägger raderna för **Filhanterarmeny** till **Öppna i GitPoulpi** i högerklicksmenyn för mappar. En statusrad per filhanterare (i Linux en för varje filhanterare som hittas här och för varje som fortfarande har posten; en rad **Hittades** listar vad som hittades), sedan knapparna **Installera** och **Ta bort**. **Installera** skriver posten för varje filhanterare som hittas; **Ta bort** frågar först och tar sedan bort exakt det som Installera skrev, oavsett om filhanteraren fortfarande är installerad.

Posten kör `gitpoulpi launch --folder <mapp>` (i Windows `gitpoulpi-launch.exe --folder`, utan konsol), och det kommandot avgör vid klicket: med **Visa det öppna fönstret vid klick** på och ett GitPoulpi-fönster öppet blir en mapp i ett repository en ny flik i det senast använda fönstret, som kommer fram; annars startar terminalen som valts i **Terminal för genvägar** GitPoulpi på mappen. Att byta terminal gör därför aldrig en post föråldrad; en flyttad exe eller en ny logotypfärg gör det, och GitPoulpi skriver om sina egna poster automatiskt (utan att någonsin skapa en), som genvägarna. Posten kräver startprogrammet bredvid GitPoulpi (`gitpoulpi`, eller `gitpoulpi-launch.exe` i Windows); utan det säger raden det och knapparna är av.

| System | Vad Installera skriver |
|---|---|
| Windows | Nycklar per användare, utan administratör: `HKCU\Software\Classes\Directory\shell\GitPoulpi`, `Directory\Background\shell\GitPoulpi` och `Drive\shell\GitPoulpi`, var och en med en undernyckel `command`, så att posten visas på en mapp, på bakgrunden av en öppen mapp och på en enhet. Varje nyckel bär ett värde `X-GitPoulpi`; en nyckel utan det är **inte vår** och rörs aldrig. Den registrerar också `gitpoulpi.exe` under `HKCU\Software\Microsoft\Windows\CurrentVersion\App Paths`, som pekar på `gitpoulpi-launch.exe`. I Windows 11 finns posten bara i den klassiska menyn: **Visa fler alternativ**, Shift+F10 eller Shift+högerklick (den nya menyn på toppnivå listar bara paketerade appar). Ta bort raderar våra nycklar och sedan överordnade nycklar som Installera skapade, bara när de är tomma. |
| Linux | Bara för filhanterarna som hittas i PATH. GNOME Files och Caja: ett skript uppkallat efter posten i `~/.local/share/nautilus/scripts` eller `~/.config/caja/scripts` (i undermenyn **Skript**). Dolphin: `~/.local/share/kio/servicemenus/gitpoulpi-open.desktop`, körbar (KDE Frameworks 6 ignorerar en användarservicemeny som inte är det; KDE Frameworks 5 före 5.85 stöds inte). Nemo: två åtgärder i `~/.local/share/nemo/actions` (en markerad mapp, bakgrunden). Thunar: en åtgärd som slås ihop med `~/.config/Thunar/uca.xml`; dina egna åtgärder ligger kvar, och Ta bort ger tillbaka filen byte för byte (eller raderar den om Installera skapade den). PCManFM och PCManFM-Qt: `~/.local/share/file-manager/actions/gitpoulpi-open.desktop`. Ikonen hamnar i `~/.local/share/icons/hicolor/256x256/apps/gitpoulpi-folder.png` och försvinner med den sista posten. `XDG_DATA_HOME` och `XDG_CONFIG_HOME` följs. Posten visas på en markerad mapp, och på mappbakgrunden där filhanteraren erbjuder det. |
| macOS | En Snabbåtgärd, `~/Library/Services/Open in GitPoulpi.workflow`: högerklicka på en mapp i Finder och välj sedan **Snabbåtgärder**. Bara markerade mappar (Finder har ingen meny för mappbakgrunden). Första gången du klickar på den frågar macOS om arbetsflödestjänsten får styra din terminal (en Automation-fråga, till exempel ”WorkflowServiceRunner.xpc vill styra ...”): tillåt det. Om posten saknas, slå på den i Systeminställningar > Tangentbord > Kortkommandon > Tjänster. |

Varje fil och nyckel som GitPoulpi skriver bär markeringen `X-GitPoulpi=1` (en rad `# X-GitPoulpi=1` i ett skript), och Ta bort raderar bara markerade. De här åtgärderna ändrar ditt system, inte ett repository: Ångra täcker dem inte, **Ta bort** är vägen tillbaka. Filhanterarnas platsfält kör inga program i Linux och macOS, så där finns inget att skriva; i en terminal finns kommandoaliaset.

Paletten har **Startare: Installera menyn Öppna i GitPoulpi** och **Startare: Ta bort menyn Öppna i GitPoulpi**, och `gitpoulpi desktop folder-menu status|install|remove` gör det från ett skript.

### Synkronisering

Hur GitPoulpi håller ett repository i takt med sina remotes, och vad det gör med
dina lokala ändringar under tiden.

![Sidan Synkronisering: intervallet för automatisk fetch som ett tal och en enhet (minuter) på en rad, och under den de övriga alternativen](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-quantity.png)

| Alternativ | Vad det gör |
|---|---|
| **Intervall för automatisk fetch** | Fetchar varje remote i bakgrunden med det här intervallet, ett tal och en enhet (minuter eller timmar) på en rad. Standard 5 minuter, högst 60 minuter (1 timme), `0` stänger av det. [`general.auto_fetch_interval_minutes`](config-toml.md#general) förblir i minuter; [`general.auto_fetch_interval_unit`](config-toml.md#general) noterar bara hur det visas. Kräver omstart. |
| **Fetch när en flik öppnas** | Kör Fetch All i bakgrunden när en repositoryflik öppnas. På som standard. Ett repository som fetchats under de senaste 60 sekunderna fetchas inte igen. |
| **Auto-prune** | Fetch tar också bort remote-spårande grenar som inte längre finns på remoten. På som standard, så en gren som har tagits bort på servern (till exempel på GitLab) försvinner från avsnittet REMOTE efter nästa fetch. Går inte att ångra: en rensad gren kommer tillbaka vid nästa fetch om den dyker upp på remoten igen. |
| **Auto-prune tags** | Fetch tar också bort lokala tags som remoten har tagit bort. Bara tags som fanns på remoten berörs: en tag du aldrig har publicerat (push) behålls. Av som standard, precis som i git. Kräver git 2.41 eller senare. CLI: `gitpoulpi fetch --prune-tags`; konfigurationsnyckel [`general.auto_prune_tags`](config-toml.md#general). Se [Grenar, tags och Refs-sidofältet](log-and-history.md#grenar-tags-och-refs-sidofältet). |
| **Håll submoduler uppdaterade** | Efter en checkout eller en pull uppdateras submodulerna till de commits repositoryt registrerar. Se [Submoduler](submodules.md). |
| **Ta bort ”.orig”-filer efter merge** | När en merge är klar tas säkerhetskopiorna `*.orig` bort. Av som standard. |
| **Auto-stash av lokala ändringar som blockerar en åtgärd** | Vad som görs när lokala ändringar blockerar en operation, till exempel en checkout, pull, merge eller rebase: **fråga** (en dialog erbjuder att stasha ändringarna, köra operationen och återställa stashen), **alltid** (gör det utan att fråga) eller **aldrig** (vägra). |
| **Ta med ospårade filer i auto-stash** | Den automatiska stashen tar också ospårade filer. |

På samma sida, under **Uppdateringar**:

| Alternativ | Vad det gör |
|---|---|
| **Sök efter uppdateringar** | En rullgardinslista ([`updates.mode`](config-toml.md#updates-söka-efter-en-nyare-release)): **Meddela** (standard) söker en gång per dygn i bakgrunden och visar `vX.Y.Z tillgänglig` i titelraden; **Auto** laddar dessutom ned uppdateringen i bakgrunden när GitPoulpi installerades från ett releasearkiv (du väljer själv när det startas om); **Av** gör aldrig någon förfrågan. Gäller direkt. Se [Uppdateringar](updates.md). |
| **Uppdateringskanal** | En rullgardinslista ([`updates.channel`](config-toml.md#updates-söka-efter-en-nyare-release)): **Stabil** (standard) eller **Förhandsversion** (även release candidates). Gäller direkt. |
| **Installerat med** | Skrivskyddad. Hur GitPoulpi kom till den här datorn (ett releasearkiv, installationsprogrammet för den här användaren eller alla användare, Chocolatey, Scoop, Homebrew, apt, ett MSI-paket, en Docker-avbild, cargo eller ett utvecklingsbygge). Det avgör hur uppdateringar tillämpas, se [Uppdateringar](updates.md). |

En rad som din administratör har satt i uppdateringspolicyn för hela datorn visar **Inställt av din administratör** och kan inte ändras här.

På samma sida, under **Säkra anslutningar**:

| Alternativ | Vad det gör |
|---|---|
| **Postkvantutbyte av nycklar** | Erbjuder det hybrida postkvantutbytet av nycklar X25519MLKEM768 på GitPoulpis egna säkra anslutningar: hosting och ärendehantering, AI-leverantörer, avatarer, typsnitt och uppdateringsnedladdningar. På som standard. Stäng av om en proxy eller en gammal server nekar anslutningen. Gits egen trafik (även SSH) påverkas inte. En ändring gäller från nästa anslutning. ([`general.post_quantum_tls`](config-toml.md#general)) |

På samma sida, under **Omskrivning av historiken**, tidsgränserna för externa skript (se [Skriva om historiken](history-rewrite.md)):

| Alternativ | Vad det gör |
|---|---|
| **Tidsgräns för skriptsvar** | Hur lång tid ett externt skript får på sig att svara för en commit, ett tal och en enhet (millisekunder eller sekunder) på en rad. Standard 5 sekunder, 1 millisekund till 10 minuter ([`rewrite.script_timeout_ms`](config-toml.md#rewrite-historikomskrivning), [`rewrite.script_timeout_unit`](config-toml.md#rewrite-historikomskrivning)). Vid en timeout stoppas hela processen och omskrivningen misslyckas utan att något flyttats. |
| **Tidsgräns för skript per genomgång** | Hur lång tid en hel genomgång med ett externt skript får ta, ett tal och en enhet (sekunder, minuter eller timmar). Standard 1 timme, högst 24 timmar ([`rewrite.script_total_timeout_s`](config-toml.md#rewrite-historikomskrivning), [`rewrite.script_total_timeout_unit`](config-toml.md#rewrite-historikomskrivning)). |

### Profiler

![Sidan Profiler](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-profiles.png)

Profiler för commit-identitet: namnet och e-posten som används för commits gjorda
från GitPoulpi. Fliken **Allmänt** innehåller rullgardinslistan **Aktiv profil**;
fliken **Profiler** är en [lista](#listor) (lägg till, duplicera, ta bort, ordna om)
med fälten för den valda. Varje profil har ett **Profil-ID**, ett **Profilnamn**, ett **Författarens namn** och
en **Författarens e-post**. En profil utan e-post visar `⚠` i listan. Utan aktiv
profil, eller med en profil med tomt namn eller tom e-post, gäller repositoryts egna
`user.name` och `user.email`.

Med två eller fler profiler visar verktygsfältet en profilkombinationsruta längst
till höger. Den anger profilen bara för det aktiva repositoryt. När du har valt
erbjuder en dialog att också skriva identiteten i det repositoryts konfiguration.
Palettkommandot är **Repository: Byt profil...**.

De här profilerna är inte hostingprofilerna på sidan Integrationer, och inte
AI-profilerna på sidan AI.

### SSH & inloggning

![Sidan SSH & inloggning](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-ssh.png)

SSH använder ditt systems `ssh`, så din ssh-agent och din ssh-konfiguration
fortsätter fungera. GitPoulpi läser aldrig nyckelmaterial.

| Alternativ | Vad det gör |
|---|---|
| **Sökväg till privat nyckel** | När den är satt kör fetch, pull, push och clone git med `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`, så att ssh bara erbjuder den nyckeln. Tomt: agenten och din ssh-konfiguration gäller oförändrade. |
| **Sökväg till publik nyckel** | Används bara när sökvägen till den privata nyckeln är tom: ssh väljer den matchande nyckeln som ssh-agent håller (eller en hårdvarunyckel). |
| **Nyckeltyp** | Typen som **Generera nyckelpar** skapar: `ed25519`, `rsa` (4096 bitar) eller `ecdsa` (NIST P-256). |
| **HTTPS-uppgifter** | Hur fetch, pull, push och clone autentiserar över HTTPS: **credential_helper** (gits egen helper, standard), **prompt** (ignorera helpers; git frågar i en terminal) eller **none** (inga uppgifter, bara publika remotes). |
| **Glöm alla användarnamn och lösenord** | Tar bort varje token GitPoulpi lagrat i din credential helper. Det frågar först. |
| **Generera nyckelpar** | Skapar ett nyckelpar av **Nyckeltyp** i `~/.ssh/gitpoulpi_<type>`, utan lösenfras, och registrerar dess två sökvägar. Skriver aldrig över en fil. |

Nyckelsökvägarna gäller nästa överföring. Ett prefix `~/` betyder din hemmapp.

En inställning som gjorts någon annanstans vinner alltid över de här sökvägarna.
Ordningen, högst först:

0. En nyckel vald för ett repository på dess egen
   [SSH & inloggning](#repo-specifikt-ssh--inloggning)-sida (den repospecifika gruppen).
1. `GIT_SSH_COMMAND` eller `GIT_SSH` i miljön GitPoulpi körs i.
2. `core.sshCommand` i repositoryts git-konfiguration eller din globala
   git-konfiguration. Äldre versioners flikmenypost *SSH-nyckel...* skrev den för ett repository, och SSH & inloggning erbjuder att flytta den till GitPoulpi.
3. De två nyckelsökvägarna på den här sidan.
4. ssh:s egna standardvärden och agenten.

En nyckel kan också tillhöra ett hostingkonto; se
[Värdtjänster och ärendehantering](hosting-integration.md#ssh-nyckel-per-profil).

### Integrationer

![Sidan Integrationer: leverantörerna till vänster och knappen Anslut för GitHub](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-integrations.png)

Ansluter dina konton. Gruppen **Hosting** har GitHub, GitHub Enterprise, GitLab,
GitLab Self-Managed, Azure DevOps, Azure DevOps Server, Bitbucket, Bitbucket Data Center, Gitea, Forgejo och Gerrit. Gruppen **Ärendehantering** har Jira Cloud, Jira Data Center, Trello, Linear, YouTrack, Redmine och Local Markdown. Varje leverantör har **Anslut**, ett tokenfält, de scopes som token
behöver och en länk till värdens tokensida. Den här sidan har en egen guide:
[Värdtjänster och ärendehantering](hosting-integration.md).

Två alternativ finns ovanför leverantörerna. Tryck `Up` på första leverantören
för att nå dem.

| Alternativ | Vad det gör |
|---|---|
| **Uppdatering av pull requests och ärenden** | Hur ofta sidopanelens listor och verktygsfältets chip uppdateras, ett tal och en enhet (minuter eller timmar). Standard 5 minuter, högst 2 timmar, `0` stänger av timern ([`general.hosting_refresh_minutes`](config-toml.md#general), [`general.hosting_refresh_unit`](config-toml.md#general)). |
| **Publicera som** | Namnet som meddelanden till en värd publiceras under när repositoryts token tillhör en bot (en GitHub App-token), till exempel `my-app[bot]`; används också för att känna igen dina egna kommentarer. Tomt: efterfrågas från värden, annars inlärt från det första meddelandet som publiceras. Ett repository kan åsidosätta det i Inställningar > Repo-specifikt: SSH & inloggning > Värd ([`general.hosting_post_as`](config-toml.md#general)). |
| **Terminologi för granskningsbegäran** | Ordet som används för granskningar hos värden: **Auto (per värd)**, **Pull request** eller **Merge request**. |
| **Dölj pull request-chipet när den är stängd eller mergad** | På som standard ([`ui.hide_finished_pr_chip`](tui-toml.md#ui-i-tuitoml); på GitLab står det ”merge request”). Chipet i verktygsfältet visar den senaste begäran för den utcheckade grenen; när den är stängd eller mergad döljs chipet och det nedtonade chipet **+ PR** (starta en ny begäran) visas i stället, som om grenen inte hade någon. Av: chipet visar alltid den senaste begäran, oavsett status. Gäller direkt. |

### AI

![Sidan AI: Aktivera AI, globala instruktioner och blocken per åtgärd](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-ai.png)

På fliken **Allmänt**: strömbrytaren som slår på AI, standardprofilen, instruktionerna
som varje åtgärd får, och en profil och instruktioner för varje åtgärd. Fliken
**Profiler (anslutningar)** är en [lista](#listor) med AI-profilerna, med en inbyggd
tabell för en profils miljövariabler. Blocket *Kodgranskning* på fliken Allmänt
innehåller också standardvärdena för [granskningskontexten](ai.md#granskningskontext): **Kör agenten i repositoryt**
(*Profilinställning*, *Ja*, *Nej*), **Ta med CLAUDE.md**, **Ta med AGENTS.md** och **Extra fil** (en sökväg eller en
länk; tomt lägger inte till någon, med en knapp **Bläddra...** under som öppnar en filväljare; `Enter` på knappen är
dess tangentbordsform). Den här sidan har en egen guide: [AI-hjälp](ai.md).

Blocket **Svar på en värd** innehåller det som skriver utkast till kommentarer, svar och ärendebeskrivningar: dess profil och instruktioner,
**Grundprompten** (tomt använder den inbyggda) och en grupp **Åtkomst till repositoryt**: **Låt AI:n läsa repositoryt som standard** (av:
valet i varje textruta börjar urkryssat), **Behåll agentens session mellan svar** och **Behåll en repositorykontext i (minuter)**. Bytegränserna
**Största konversation att skicka för ett svar**, **Största repositoryfil för ett svar**, **Största repositorykarta för ett svar**,
**Flest sökträffar per term för ett svar** och **Flest sökord för ett svar** finns bland de andra indatagränserna. Se
[Skrivhjälp på en värd](ai.md#skrivhjälp-på-en-värd).

Under blocken per åtgärd gruppen **Integritet**:

| Alternativ | Vad det gör |
|---|---|
| **Maskera hemligheter före sändning** | På (standard): tokens, privata nycklar och lösenord som hittas i en begäran ersätts med `[REDACTED:<rule>]` innan den lämnar datorn. Av: en röd rad säger att hemligheter skickas som de är. |
| **Utelämna känsliga filer** | På (standard): ändringarna i `.env`-filer, privata nycklar och certifikat (`[privacy] sensitive_patterns`) ingår aldrig i en begäran. Av: en röd rad säger att de skickas när de ingår i en. |
| **Visa vad som skickas före...** | Ett reglage per åtgärd (commit-meddelande, förklara, stash-meddelande, pull request-beskrivning, commit-composer, konfliktlösning, kodgranskning, dela commit): visa begäran i dialogen **Det som skickas** innan den går iväg. Dialogens ruta *Visa inte igen* stänger av ett. Åtgärderna för historikomskrivning visar sin egen dialog. |
| **Visa alla igen** | Visas medan ett reglage är av; slår på alla igen. |

Se [AI > Integritet](ai.md#integritet).

### Agenter & MCP

Vad AI-agenter får göra i det här fönstret, om MCP-servern får köras och hur
dess HTTP-endpoint skyddas. MCP-raderna visas bara i byggen som innehåller
servern; se [MCP och agenter](mcp-and-agents.md).

| Alternativ | Vad det gör |
|---|---|
| **MCP-server** | På (standard): en agent kan starta servern (`gitpoulpi mcp serve`). Av: den vägrar starta. Sparas som [`mcp.enabled`](config-toml.md#mcp-vad-ai-agenter-får-göra). En ändring gäller nästa gång en agent startar servern; en server som redan körs behåller sina inställningar. |
| **MCP-serverns port** | Porten som `--http` lyssnar på när ingen adress anges, 1 till 65535 (standard 8808). Sparas i porten i [`mcp.bind`](config-toml.md#mcp-vad-ai-agenter-får-göra); värddelen behålls (`127.0.0.1` när den är tom). Gäller nästa gång en agent startar servern. En installation med egen MCP-bindning redigerar den. |
| **Föreslå en ledig port** | Söker en ledig port på samma värdadress och sparar den som den här installationens MCP-bindning ([`mcp.bind`](config-toml.md#mcp-vad-ai-agenter-får-göra) för den primära installationen utan egen åsidosättning). Det finns en MCP-HTTP-server per port: en andra installation på en port som redan används vägrar starta, så använd det här för att välja en annan. Finns också i paletten som *MCP: Föreslå en ledig port*. |
| **Låt AI-agenter styra vyn** | Låter agenter visa dig en commit, en fil eller ett meddelande i det här fönstret (`ui show`). Av: ingen agent når fönstret. |
| **Låt AI-agenter föreslå ändringar som jag bekräftar** | Låter agenter öppna förifyllda dialoger för reword, commit, gren eller tag som du bekräftar. Av som standard. Se [MCP och agenter](mcp-and-agents.md#behörigheter). |
| **Öppna ett fönster för agenter**, **Startkommando (custom)** *(bara terminalgränssnittet)* | Om en agent får öppna ett GitPoulpi-fönster när inget är öppet, och med vilken terminal eller multiplexer. Av som standard. |
| **HTTP-autentisering** | På (standard): MCP:s HTTP-endpoint svarar bara på en begäran som bär åtkomsttoken. Av visar en röd varning: vilket program som helst som når endpointen kan köra varje verktyg som MCP-inställningarna tillåter, och `--allow-remote` nekas. Sparas som [`mcp.http_auth`](config-toml.md#mcp-vad-ai-agenter-får-göra). |
| **Åtkomsttoken** | Token, maskerad. Det maskerade värdet är en knapp: `Enter` (eller ett klick) visar den i sin helhet på raden under och döljer den igen. **Kopiera** lägger den i urklipp utan att skriva ut den i statusraden, **Rotera** ersätter den efter en bekräftelse (klienter som har den gamla token nekas direkt, ingen omstart av servern behövs), **Skapa** gör den första. `Left` / `Right` flyttar mellan knapparna och `Enter` trycker på en. Samma token är `gitpoulpi mcp token`. |
| **TLS** | **Av** (standard), **Självsignerat** (servern skapar ett certifikat en gång och visar dess fingeravtryck) eller **Filer** (ditt certifikat och din nyckel). Servern avslutar TLS själv. Sparas som [`mcp.tls`](config-toml.md#mcp-vad-ai-agenter-får-göra); gäller nästa gång servern startar. |
| **Certifikatsökväg**, **Nyckelsökväg** | PEM-filerna som används med **Filer** ([`mcp.tls_cert`](config-toml.md#mcp-vad-ai-agenter-får-göra), [`mcp.tls_key`](config-toml.md#mcp-vad-ai-agenter-får-göra)). |
| **Certifikatets fingeravtryck** | Skrivskyddad: SHA-256-fingeravtrycket för certifikatet som endpointen presenterar, för klienter att kontrollera. |
| **Bakom en tunnel eller omvänd proxy** | Ditt påstående att en tunnel eller proxy framför endpointen krypterar trafiken, vilket låter `--allow-remote` köra utan TLS. Servern kan inte kontrollera det, så den visar en röd varning medan det är på. Sparas som [`mcp.behind_proxy`](config-toml.md#mcp-vad-ai-agenter-får-göra). Se [MCP och agenter](mcp-and-agents.md#att-nå-endpointen-från-en-annan-dator). |

### Utseende

![Sidan Utseende rullad nedåt: avatarkällor och reserv, inmatningsfärg, färgdjup, textmarkör och början av grafens färger (datumformaten följer nedanför)](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-ui.png)

![Kombinationsrutan Tema öppen på Utseende med Ljus markerad: hela inställningsskärmen målas redan om i det temat](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-appearance-theme.png)

| Alternativ | Vad det gör |
|---|---|
| **Tema** | **System (följer terminalen)**, ett inbyggt tema eller en av dina egna temafiler. Det markerade temat förhandsvisas live: `Enter` behåller det, `Esc` återställer det förra. Remsan **Färger** under raden visar färgerna som gäller. Se [Teman](themes.md). |
| **Författaravatarer** | **av** (standard, inget nätverk), **graf** (i commit-pricken), **författare** (i kolumnen Författare) eller **graf och författare** (på båda ställena). I skrivbordsfönstret är standardvärdet **graf** ([`ui.avatars`](desktop-toml.md#ui-i-desktoptoml) i `desktop.toml`). När det är på skickas en hash av varje författares e-post till Gravatar och till din hostingleverantör. |
| **Avatarkällor**, **Avatarreserv** | Var bilder slås upp, och i vilken ordning. För författare utan bild: **identicon** (ett genererat mönster) eller **initialer**. |
| **Visa avataren i författarens tooltip** | Av som standard: att hålla pekaren över en författare i Log visar namn och e-post. På: även författarens bild (avatarreserven på en terminal utan bilder). Kräver **Författaravatarer**. |
| **Inmatningsfärg**, **Egen inmatningsfärg** | Bakgrunden på textfält: **Följ temat** (standard), en fast mörk färg eller din egen `#rrggbb`. |
| **Textmarkör** *(bara terminalgränssnittet)* | [`ui.text_cursor`](tui-toml.md#ui-i-tuitoml): **terminal** (standard) placerar terminalens egen markör vid skrivpositionen i det fokuserade textfältet, som ett streck (din terminals markörinställningar gäller, och en inmatningsmetods kandidatfönster öppnas vid skrivpositionen); **drawn** ritar GitPoulpis egen markör och håller terminalmarkören dold. Gäller direkt. Paletten: `Inställningar: Textmarkör...`. |
| **Färgdjup** *(bara terminalgränssnittet)* | **auto** (standard), **truecolor**, **256** eller **16**. Se [Teman](themes.md). |
| **Färgtema för grafen** | **Följ temat** (standard: temats egna spårfärger) eller valfri spårpalett, även dina egna temafiler (efter förinställningarna). Varje palett visar några av sina färger; ett konfigurerat namn som inte längre finns markeras *hittades inte* och grafen använder temats banor. Det gäller när Inställningar stängs. Palettkommandot **App: Byt färgtema för grafen...** (`Ctrl+N Shift+T`) förhandsvisar varje palett live. |
| **Bakgrund för grafspår** | **Av** (transparent) eller **Radfärg**: ett svagt band av spårfärgen bakom grafkolumnen, med en tunn list i kanten. |
| **Styrka på radfärgning** | Hur blekt Radfärg-bandet är: **Stark**, **Medel** (standard) eller **Svag**. Kantlisten behåller sin fulla färg. |
| **Verktygsfältets position** | [`ui.toolbar_position`](tui-toml.md#ui-i-tuitoml): Var verktygsfältet sitter: Överst, Nederst (standard), Vänster eller Höger. Vänster och Höger gör det till en kolumn bredvid panelerna; i ett fönster smalare än 80 kolumner ritas det nederst. Gäller direkt. |
| **Kom ihåg dialogrutans position och storlek** | [`ui.dialog_geometry`](tui-toml.md#ui-i-tuitoml): **Under den här sessionen** (standard), **Sparat på disk** eller **Aldrig**: om en dialogruta du flyttat eller ändrat storlek på behåller sin plats. En inställning för alla dialogrutor; var och en kommer ihåg sin egen plats och storlek. Gäller direkt. |
| **Justering av verktygsfältets knappar** | [`ui.toolbar_align`](tui-toml.md#ui-i-tuitoml): Var knapparna sitter längs fältet: Början (standard), Mitten eller Slutet. Början är vänster i en rad och överst i en kolumn; slutet är höger och nederst. Gäller direkt. |
| **Fäst pull request-knappen i slutet** | [`ui.toolbar_pr_pinned`](tui-toml.md#ui-i-tuitoml): På (standard): pull request-knappen sitter längst bort i verktygsfältet (höger, i en kolumn nederst) oavsett justering. Av: den flödar med de andra knapparna och justeras med dem. Gäller direkt. |
| **Statusradens position** | [`ui.statusbar_position`](tui-toml.md#ui-i-tuitoml): Var statusraden (gren, antal, meddelanden, tangenttips) sitter: Överst, ovanför repositoryfliken, eller Nederst (standard). Fliken Hem behåller sin egen statusrad nederst. Gäller direkt. |
| **Flikradens position** | [`ui.tabs_position`](tui-toml.md#ui-i-tuitoml): Var repositorieflikarna sitter: Överst (standard), Nederst eller Vänster, en lista med en flik per rad vid fönstrets vänsterkant. I ett fönster smalare än 80 kolumner ritas de överst. Bredvid ett verktygsfält som kolumn ligger flikarna ytterst. Gäller direkt. |
| **Menyrad** *(bara skrivbordsfönstret)* | [`ui.menu_bar`](desktop-toml.md#menyrad-och-zoom) i `desktop.toml`: **Alltid synlig**, **När Alt trycks ned** (standard: dold tills du trycker `Alt` eller `F10`) eller **Aldrig** (visas aldrig: kommandopaletten når fortfarande alla kommandon). Gäller direkt. Se [GitPoulpi Desktop](desktop.md). |
| **Zoom (%)** *(bara skrivbordsfönstret)* | [`ui.zoom_percent`](desktop-toml.md#menyrad-och-zoom) i `desktop.toml`: zoomen för hela fönstret, 50 till 300 (standard 100). `Ctrl+Plus`, `Ctrl+Minus` och `Ctrl+0` ändrar den också. Gäller direkt. |
| **Typsnitt** *(bara skrivbordsfönstret)* | En familj, en storlek och en vikt för varje del av fönstret: gränssnittet, Log, sidopanelen, detaljerna och koden ([`ui.font_<area>_*`](desktop-toml.md#typsnitt) i `desktop.toml`). Gäller direkt. |
| **Språk för datum/tid** | **system** (standard): månads- och veckodagsnamn på gränssnittsspråket. **english**: alltid engelska namn. |
| **Datumformat**, **Datum-/tidsformat**, **Utförligt datumformat** | Datummönstren för datumkolumnen i Filhistorik och Blame, för kolumnen Datum i Log och för commitdetaljerna. Var och en visar en live-förhandsvisning. Se [Konfigurationsreferens](tui-toml.md#ui-i-tuitoml) för tecknen. |

![Kombinationsrutan Färgtema för grafen: Följ temat, sedan varje spårpalett med några av sina färger](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-log-graph-lanes.png)

Temat och grafens färger (temat, grafens färgtema, banornas färgläggning och bakgrund, radnyansens styrka) hör till varje installation: när flera installationer delar en inställningsmapp ändrar en ändring i en av dem aldrig de andra. Bara den primära installationen skriver också de delade `ui.*`-nycklarna, i `tui.toml`; de andra behåller sina i sin egen post i `config.toml`.
### Tangentbord & mus

![Sidan Tangentbord & mus: varje åtgärd per kontext med sina tangenter, en sökruta och filter](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-keyboard.png)

**Inställningar > Tangentbord & mus** har två flikar (klicka, eller `Alt+Left` / `Alt+Right`).
**Allmänt** innehåller tangentbordsprotokollet och musinställningarna; **Tangentbindningar**
listar varje kortkommando per kontext, med en sökruta (`/`) och filter. På en rad:

| Tangent | Åtgärd |
|---|---|
| `Enter` eller dubbelklick | Fångar upp en ny tangent. Konflikter och terminalvarningar visas medan du trycker. |
| `a` | Lägger till en alternativ tangent. |
| `u` | Tar bort bindningen för åtgärden. |
| `r` | Återställer raden till sitt standardvärde. |
| `R` | Återställer varje kortkommando, efter en bekräftelse. |
| `c` eller ett klick på radens `!` | Visar åtgärden med alla åtgärder som dess tangent krockar med; `Esc` visar alla igen. En tangent som krockar med en annan åtgärds är röd, en varning om bara tangenten (terminalen kan inte skicka den) orange. |

Använd den för att lösa krockar med tmux, AutoHotkey, herdr eller din terminal.
Samma inställningar finns i tabellen `[keybindings]` i `tui.toml`; se
[konfigurationsreferensen](tui-toml.md#keybindings) och
[Kortkommandon](keybindings.md).

![Sidan Tangentbord & mus efter c på Quit: tangenten q är röd på både Quit och Stage or Unstage the Selected Row, de två åtgärder som krockar](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-keyboard-conflicts.png)

Tre alternativ finns på fliken **Allmänt**. Alla är terminalinställningar, så
skrivbordsfönstret har inget av dem och öppnar den här sidan på fliken **Tangentbindningar**,
som sparar till tabellen [`[keybindings]`](desktop-toml.md#keybindings) i `desktop.toml`.

| Alternativ | Vad det gör |
|---|---|
| **Kitty-tangentbordsprotokoll** *(bara terminalgränssnittet)* | **auto** ber terminalen om kitty-tangentbordsprotokollet, så att `Ctrl+,`, `Ctrl+Enter` och `Ctrl+Shift+N` kommer fram. **off** ber aldrig; använd det om en terminal beter sig fel. Kräver omstart. |
| **Mus aktiverad** *(bara terminalgränssnittet)* | Av lämnar musen och textmarkeringen åt din terminal. Kräver omstart. |
| **Rader per musskroll** *(bara terminalgränssnittet)* | Hur många rader ett hjulsteg flyttar i Log. Kräver omstart. |

### Sekvenser

**Inställningar > Sekvenser** redigerar dina namngivna [sekvenser](sequences.md):
listor med palettkommandon som körs efter varandra, var och en en palettrad och
bindbar till en tangent. Det är en [listsida](#listor) med ett enda ansikte:
**+ Lägg till** erbjuder en tom sekvens och förinställningarna
(**Säkerhetskopia**, **Komponera och push**, **Worktree och agent**), raderna är
**Namn**, **Id**, en **Beskrivning**, **Omfång** (denna installation, alla
installationer på den här datorn eller bara detta repository), en
**Genväg**-knapp som öppnar inspelningspopupen från **Tangentbord & mus**,
**Redigera steg** och **Kör nu**. **Redigera steg** växlar listan till
sekvensens steg, vart och ett med en **Paus** (**Standard**, **Alltid**,
**Aldrig**) och sina alternativ; **+ Lägg till** där öppnar en filtrerbar lista
över kommandona ett steg kan vara. Varje ändring tillämpas direkt. Se
[Sekvenser](sequences.md).
### Log & graf

Hur commit-grafen ritas och hur många commits Log läser in. Grafens färger
finns på sidan **Utseende**.

| Alternativ | Vad det gör |
|---|---|
| **Grafritare** *(bara terminalgränssnittet)* | **auto** ritar en bild där terminalen stöder det, och tecken annars. **image** tvingar bilden, **text** tvingar tecken. Kräver omstart. |
| **Bildprotokoll** *(bara terminalgränssnittet)* | Hur bilder når terminalen: **auto**, **kitty**, **iterm2**, **sixel** eller **none**. Kräver omstart. |
| **Visa stashes i grafen** | En rad för varje stash i Log. Av: stashes visas bara i sidopanelen. |
| **Visa en spökgren vid commit under muspekaren** | På som standard ([`ui.graph_ghost_ref`](tui-toml.md#ui-i-tuitoml)). I kolumnen Ref visar en commit under muspekaren som saknar egen ref en blekt pill med namnet på grenen den tillhör (annars remote-grenen), härlett ur historiken, där kolumnen har plats. En gren som togs bort efter en sammanslagning visas ändå, genomstruken, under namnet i merge-commitens ämnesrad (`Merge branch 'x'`, `Merge pull request #N from owner/x`, ...); squash-merge, rebase och fast-forward lämnar inget sådant spår. Taggar visas aldrig som spöke. Pekar du på pillen visas dess typ. Ett klick gör inget särskilt; palettkommandot `Git: Skapa gren vid vald commit...` skapar en gren. |
| **Koppling mellan ref och commit** | En tunn linje från en ref-etikett till dess commit-prick. |
| **Kolumnlayout** | [`ui.log_columns_layout`](tui-toml.md#ui-i-tuitoml), gäller direkt för Log. **Anpassa efter rutan** (standard): varje kolumn ryms exakt i rutan och bara Meddelande är flexibel. **Rulla i sidled**: kolumnerna behåller sina bredder, Meddelande också, och tabellen rullar i sidled när den är bredare än rutan (`Shift+Vänster` / `Shift+Höger`, det horisontella hjulet, en stapel på nedre kanten). Samma växel finns i Logs kolumnväljare och i paletten. |
| **Kolumnstorlek** *(bara terminalgränssnittet)* | [`ui.column_resize`](tui-toml.md#ui-i-tuitoml), gäller direkt för Log, Radar och commit-kolumnen i diff-, fil- och blame-vyerna. **line** (standard): varje kolumngräns är ett mellanrum på en cell med en liten markering i rubriken, en tunn accentlinje ritas nedåt hela tabellen medan pekaren står på gränsen, och en dragning var som helst längs den ändrar storlek. **header**: ingen markering, första tecknet i rubrikcellen efter gränsen lyses upp och är det enda stället att dra från. Storlekstangenterna (`Shift+C` i Log, `C` i Radar, `Tab` i commit-kolumnen) gör detsamma i båda. Skrivbordsfönstret ändrar också storlek på dessa kolumner genom att dra, alltid med greppet **line**: bara valet av grepp finns enbart i terminalen. |
| **Visa WIP-antal i meddelandet när kolumnen Ändringar är dold** | Visar ändringsantalen (`✎ 3  + 2  − 1`) i WIP-radens meddelande. När kolumnen Ändringar visas hamnar antalen där i stället. |
| **Mappträd för grenar** | Grupperar grenar och taggar på `/` i mappar i sidopanelen. `y` i Refs-panelen växlar det. |
| **Mappar först i trädvyn** | På som standard ([`ui.tree_folders_first`](tui-toml.md#ui-i-tuitoml)). Trädvyn i filrutorna (Ändringar, detaljer, jämförelse) listar en mapps undermappar före dess filer. Av behåller den vanliga alfabetiska sökvägsordningen. Den platta listan påverkas inte. |
| **Avsnitt i sidopanelen** | Vems val de visade och dolda avsnitten i sidopanelen är: **Per repository** (standard; varje repository behåller sin egen uppsättning, den globala är utgångspunkten) eller **Global** (en uppsättning för alla repositories). Att växla fram och tillbaka behåller båda uppsättningarna. Se [Mus och gester](mouse-and-gestures.md). ([`ui.sidebar_sections_scope`](tui-toml.md#ui-i-tuitoml)) |
| **Klick på en ref visar den i grafen** | Ett enkelt klick på en ref i Refs-panelen rullar Log till dit den pekar och blinkar till på raden (commit-markeringen och högerpanelen ligger kvar). Av: ett klick markerar bara sidopanelens rad. **Visa i grafen** fungerar i båda fallen. |
| **Composer-förslag** | Om AI-commit-composern öppnas med filerna för varje förslag **expanderad** eller **hopfälld**. |
| **Första commits i grafen** | Hur många commits Log läser in när ett repository öppnas. Standard 5000, minst 500. Högre värden gör stora repositories långsammare. |
| **Lazy loading av commits i grafen** | På: fler commits läses in i bakgrunden när du rullar till den äldsta inlästa committen. Av: Log stannar vid de första commits. |
| **Commits per lazy-sida** | Hur många commits en bakgrundsinläsning hämtar. |
| **Max antal commits i grafen** | Lazy loading stannar vid det här antalet. `0` betyder ingen gräns. Varje commit använder ungefär 300 byte minne. |
| **Räkna det totala antalet commits med** | Hur statusraden får fram totalen i `inlästa / totalt` ([`log.commit_count`](config-toml.md#log-programloggen), en rullgardinslista, gäller direkt): **Systemets git** kör en enda `git rev-list --count`-process (standard, normalt snabbast); **libgit2** räknar inuti GitPoulpi och startar ingen process, för datorer där det går långsamt att starta en process; **Av** räknar aldrig och visar bara de inlästa commits. |
| **Visa författare via .mailmap** | Log, blame och filhistorik visar varje författare med de namn som repositoryts `.mailmap` anger ([`log.use_mailmap`](config-toml.md#log-programloggen), en strömbrytare, på som standard, gäller direkt). De lagrade commits ändras aldrig. Av visar namnen som de committades. Se `history-rewrite.md`, *Fliken Identiteter*. |
| **Radavstånd** *(bara skrivbordsfönstret)* | [`ui.log_row_spacing`](desktop-toml.md#loggens-utseende) i `desktop.toml`: avståndet mellan två rader i Log, **Kompakt** (standard), **Bekväm** eller **Luftig**. Gäller direkt. |
| **Storlek på grafens cirklar** *(bara skrivbordsfönstret)* | [`ui.log_node_size`](desktop-toml.md#loggens-utseende): storleken på grafens cirklar och på avatarerna i dem, **Liten**, **Normal** (standard) eller **Stor**. Gäller direkt. |
| **Utseende för merge-commits** *(bara skrivbordsfönstret)* | [`ui.log_node_style`](desktop-toml.md#loggens-utseende): hur grafen ritar en merge-commit, **Prick med ring**, **Fylld prick** (standard) eller **Avatar**. Gäller direkt. |
| **Utseende för commits** *(bara skrivbordsfönstret)* | [`ui.log_commit_style`](desktop-toml.md#loggens-utseende): hur grafen ritar en commit utan avatar, **Ring** (standard), **Fylld prick** eller **Prick med ring**. Gäller direkt. |

### Diff & redigerare

![Sidan Diff & redigerare](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-editor.png)

| Alternativ | Vad det gör |
|---|---|
| **Tabbstorlek** | Kolumner per tabbstopp, 1 till 8 (standard 4). |
| **Radslut** | Vad redigeraren skriver vid sparning: **Auto (behåll filens)**, **LF** eller **CRLF**. |
| **Syntaxmarkering** | Språkfärger i redigeraren. |
| **Radnummer** | Radnummerkolumnen i redigeraren och diffen. |
| **Följ markeringen i redigeraren** | Medan redigeraren är öppen öppnas en annan fil som markeras i högerpanelen även i redigeraren, efter att du fått frågan om osparade ändringar ska sparas. En fil som inte kan redigeras öppnas i sin vanliga vy. Gäller bara arbetskatalogens ändringar: en fil som väljs från en commit lämnar redigeraren för den commitens diff. På som standard ([`editor.follow_selection`](config-toml.md#editor)). |
| **Radbrytning** | Bryter långa diffrader. |
| **Markera ändrade ord** | I en ändrad rad målas orden som skiljer sig från den borttagna eller tillagda rad den paras med i en starkare bakgrund, i Diff-vyn (Inline och Split), granskningens diff och commitens filer. På som standard ([`ui.diff_intraline`](tui-toml.md#ui-i-tuitoml)); finns också som paletten **Diff: Växla markering av ändrade ord**. Se [Ändrade ord](interface-tour.md#ändrade-ord-i-en-diff). |
| **Standardlayout**, **Bara hunks**, **Visa ändringar som bara rör blanksteg**, **Minikarta** | Diffvyns begynnelsetillstånd. Diffvyns fält ändrar och sparar dem. |
| **Blame-annoteringar**, **Bredd på blame-annoteringar** *(bredd: bara terminalgränssnittet)* | Vilken sida av Blame-vyn som har annoteringskolumnen (avatar, författare, ålder, sammanfattning): **right** (standard) eller **left**, och dess bredd i celler (24 till 90). Att dra kolumnens kant i Blame-vyn, eller tangenterna `>` / `<`, sparar bredden här ([`ui.blame_side`](tui-toml.md#ui-i-tuitoml), [`ui.blame_width`](tui-toml.md#ui-i-tuitoml)). Se [Blame](log-and-history.md#blame). |
| **Merge-redigerare: sida vid sida från (kolumner)** *(bara terminalgränssnittet)* | Från den här bredden visar merge-redigeraren A och B sida vid sida. Standard 100, minst 40, `0` betyder alltid. Under den är A och B flikar. Se [Lösa merge-konflikter](merge-conflicts.md). |
| **Extern redigerare** | Kommandot för en fils post *Öppna i redigerare*. `{file}` är sökvägen. Tomt: VS Code om det är installerat, annars systemets standard. |
| **Externt diff-verktyg** | Kommandot för *Öppna i externt diff-verktyg*. `{local}` och `{remote}` är de två versionerna. Tomt: `git difftool`. |
| **Externt merge-verktyg** | Kommandot för *Öppna i externt merge-verktyg* på ett konfliktkort. `{base}`, `{local}`, `{remote}` och `{merged}` är filerna. Tomt: `git mergetool`. |
| **Filutforskare** | Kommandot för *Visa i mapp*. `{path}` är filen, `{dir}` är dess mapp. |

### Öppna i

![Sidan Öppna i, fliken Poster: listan med poster, posten som redigeras med sin etikett och sitt kommando, och knappen + Lägg till](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-open-in.png)

Redigerar listan för knappen **Öppna i** i titelraden. Fliken **Allmänt** innehåller
mappknapparna **Avsluta, cd hit**, **Standardpost** och **Återställ identifierade
standardvärden**. Fliken **Poster** är en [lista](#listor) (en etikett och ett
kommando vardera): **+ Lägg till ▾** erbjuder förinställningarna och **Egen**, och
standardposten är markerad med `★`. Fälten för den valda posten innehåller
**Kan öppna en worktree** (ikryssad som standard: posten erbjuds i menyn Öppna i
för en worktree-rad, se [Worktrees](worktrees.md)) och en knapp **Testa**. Se
[Öppna i](open-in.md).

Den första raden, **Följ aktiva flikens mapp** *(bara terminalgränssnittet)*, har två värden:

- **knappar** (standard): flikraden visar **Avsluta, cd hit** när den aktiva
  fliken inte är mappen GitPoulpi startades i.
- **auto**: ingen knapp. Varje avslut byter ditt skals mapp till den aktiva
  fliken, och när du öppnar en ny flik körs standardposten i Öppna i.

Se [Följa den aktiva flikens mapp](following-the-tab-folder.md).

### Bilder

Hur bildfiler visas, och vilket program **Redigera i** använder. Se
[Bilder](image-view.md). Fliken **Allmänt** innehåller visningsalternativen nedan,
**Standardpost** och **Återställ identifierade standardvärden**; fliken
**Redigerare** är listan med bildredigerare. Ett bygge utan bildförhandsvisning har
inga visningsalternativ.

| Alternativ | Vad det gör |
|---|---|
| **Förhandsvisa bilder** | Visar en bildfil som en bild i Diff-vyn och Filvyn. Av: den vanliga binärnotisen. På som standard. |
| **Utan bildprotokoll** *(bara terminalgränssnittet)* | På en terminal utan inline-bildprotokoll: **Halvblocksfärger** (standard) eller **Bara infokort**. |
| **Max förhandsvisningsstorlek** | Större bilder avkodas inte; infokortet visas i stället. Ett tal och MiB eller GiB, standard 32 MiB, högst 1 GiB ([`ui.image_view_max_mib`](tui-toml.md#bilder), [`ui.image_view_max_unit`](tui-toml.md#bilder)). |
| **Pixlad zoom från** | `1x`, `2x` (standard) eller `never`: från den här zoomen visar bilden fyrkantiga pixlar i stället för en utjämnad bild. |
| **Synka zoom och rullning före/efter** | De två rutorna i en bilddiff delar en zoom och en rullningsposition. På som standard. |

Fliken **Redigerare** är en [lista](#listor) som den under [Öppna i](open-in.md):
per redigerare en **Etikett**, ett **Kommando**,
variabelchipsen `${file}` `${dir}` `${name}` `${repo}` och **Testa med en
exempelbild**; **+ Lägg till ▾** erbjuder förinställningar och **Egen**, och
**Återställ identifierade standardvärden** återställer listan. Tills du redigerar den
innehåller listan redigerarna som är installerade på den här datorn och systemets
standardapp. Varje ändring gäller direkt.

### Git-backend

Vilken implementation som gör git-arbetet (`gitpoulpi ui show settings git-backend`;
`[git_backend]` i `config.toml`). Varje ändring gäller nästa åtgärd:
det finns ingen daemon att starta om.

| Alternativ | Vad det gör |
|---|---|
| **Huvudbackend** | **libgit2** (standard) arbetar inuti GitPoulpi och startar ingen process för de flesta läsningar; det som den inte kan göra exakt som git lämnar den fortfarande till systemets git. **Systemets git** kör programmet `git` som är installerat på din dator. **Git i WSL** (bara Windows) kör git i en Linuxdistribution i WSL (WSL 1 eller WSL 2), genom en enda `wsl.exe` för alla dess kommandon; det erbjuds så snart WSL och en distribution hittas; git i den måste vara 2.34 eller senare, vilket det första git-kommandot som körs där kontrollerar. **Återställ standard** går tillbaka till libgit2 (och rensar den äldre [`general.default_backend`](config-toml.md#general)). |
| **WSL-distribution** | Bara Windows. Distributionen som Git i WSL körs i, så som `wsl --list` namnger den; tomt: WSL:s standarddistribution ([`git_backend.wsl_distro`](config-toml.md#git_backend-vilken-implementation-som-gör-git-arbetet)). Under den visas vad den senaste kontrollen hittade (distributionen och dess git-version, eller varför Git i WSL inte kan köras: WSL inte installerat eller väntar på omstart, ingen distribution, git saknas eller är för gammalt). Kontrollen körs när den här sidan visas och listar bara distributionerna (`wsl --list`), vilket inte startar WSL: tills ett git-kommando har körts i distributionen visas dess git som inte kontrollerat än. En varning visas när åtgärder som läser indexet är fördelade mellan Git i WSL och en Windows-backend: var och en läser om alla filer som den andra har uppdaterat. Se [Git i WSL](config-toml.md#git-i-wsl) för sökvägar, radslut, inloggningsuppgifter, SSH, hooks och LFS. |
| **Totalt antal commits** | Skrivskyddad: hur statusraden räknar commits, valt på [Log & graf](#log--graf) (**Räkna det totala antalet commits med**). |
| **Åtgärder som båda backends kan** | En rad per familj: öppna och skapa repositoryn, status, log och graf, diff, blame, filinnehåll och träd, listor över grenar, taggar och remotes, konfliktlistor och -förutsägelse, stage och unstage, commit, grenar, taggar, reset, reword och amend, repositoryinställningar och remote-URL:er, ögonblicksbilder för ångra. Var och en står på **Ärv huvudbackend** (standard), **libgit2** eller **Systemets git**; att välja **Ärv huvudbackend** återställer raden. Anteckningen under en rad säger när libgit2 ändå lämnar arbetet till systemets git eftersom den skulle göra fel (ett LFS-repository, commit-hooks, att avsluta en merge, ett filfilter, stage av hunks, mixed och hard reset...): det gäller oavsett vad du väljer. På Windows erbjuder varje rad också **Git i WSL**. **Återställ alla åtgärder** sätter tillbaka varje rad på Ärv huvudbackend. |
| **Åtgärder som bara ett git-program kan** | En rad per familj, var och en en listruta: **Ärv huvudbackend** (standard), **Systemets git** eller **Git i WSL** (bara Windows); libgit2 svarar aldrig för dem. **Ärv huvudbackend** använder huvudbackenden när den är ett git-program (systemets git eller Git i WSL), annars systemets git. Familjerna: nätverk (fetch, pull, push, clone), checkout, merge, rebase, cherry-pick och revert, stash, worktrees, submoduler, historikomskrivning och uppdelning av commits, Git LFS, patchar och delvis kassering, filhistorik, likvärdighet via patch-id, lägga till/byta namn på/ta bort remotes, konfliktlösning, delvis utcheckning (sparse checkout), ignorerade filer/attribut/radslut, avbrutna åtgärder och återställning. |

Ett repository kan välja sin egen huvudbackend på sin sida
[Git & kodning](#repo-specifikt-git--kodning). `gitpoulpi config set
git_backend.main system-git` och `gitpoulpi config set
git_backend.operations.status libgit2` gör samma sak från kommandoraden (och
från en agent, via MCP-verktyget `config_set`).

### Konfliktförebyggande

Den globala delen av proaktiv konfliktdetektering (`gitpoulpi ui show settings conflict-prevention-global`); ett repositorys egen sida är
[Repo-specifikt: Konfliktförebyggande](#repo-specifikt-konfliktförebyggande). Paletten **Konflikter: Redigera listor över basgrenar...** öppnar den här sidan.

| Alternativ | Vad det gör |
|---|---|
| **Aktivera proaktiv konfliktdetektering** | På som standard ([`general.conflict_detection`](config-toml.md#general)). Varnar i Log när en merge av den aktuella grenen i grenen den startade från skulle ge konflikter, innan du försöker. Ett repository kan stänga av den för sig själv på sin egen sida **Konfliktförebyggande**. Se [Lösa merge-konflikter](merge-conflicts.md#konfliktförebyggande). Gäller när Inställningar stängs. |
| **Standardlista för basgrenar** | Under reglaget. Listan med mönster för basgrenar som repositories använder när de saknar en egen: **Inbyggd (`**`)**, alltså varje gren, eller en av dina namngivna listor ([`conflict_prevention.default_list`](config-toml.md#conflict_prevention-listor-över-basgrenar)). Den gäller öppna repositories när Inställningar stängs. **Återställ till inbyggd standard** går tillbaka till `**`. |
| **Listor över basgrenar** | Också på den här sidan: dina namngivna listor med mönster för basgrenar (`[conflict_prevention.lists.<namn>]`), ett block var med sitt **Namn** (att byta namn behåller den som standard om den var det; ett repository som följde det gamla namnet använder standardlistan tills du väljer den igen), sina **Mönster** (ett per rad, `Enter` eller ett klick öppnar redigeraren, `Ctrl+S` behåller den), **Gör till standard** och **Ta bort listan** (den frågar först, och säger att repositories som följer den använder standardlistan i stället). Skriv ett namn i **Ny lista** och tryck `Enter` för att lägga till en; den börjar med `**`. Att redigera en lista ändrar varje repository som följer den. |

![Inställningar > Konfliktförebyggande: det globala reglaget och standardlistan för basgrenar](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-conflict-prevention.png)

### Repo-specifikt: Git & kodning

![Sidan Git & kodning för det här repositoryt](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-git.png)

| Alternativ | Vad det gör |
|---|---|
| **Git-backend** | Det här repositoryts egen huvudbackend för git: **(ärvd)** (huvudbackenden från [Git-backend](#git-backend)), **libgit2**, **Systemets git** eller **Git i WSL** (bara Windows). Den vinner också över de åtgärder som valts på sidan Git-backend; det som bara ett git-program kan använder alltid systemets git eller Git i WSL, aldrig libgit2, och det som libgit2 skulle göra fel använder fortfarande systemets git. Gäller nästa åtgärd (`[preferences.git_backend]` i `repo-state.toml`). |
| **Pull-knapp** | Vad Pull-knappen gör: merge (fast-forward om möjligt), bara fast-forward, eller rebase. Global. Posterna under `▾` ändrar den inte. |
| **Push-knapp** | **direkt** pushar genast; **fråga** visar remote-menyn först. Global. |
| **Kontrollera varje remote före en push** | På som standard ([`git.push_group_preflight`](config-toml.md#git-credentials-ssh)). Innan en push av en gren med extra push-mål tittar den först på varje remote (en snabb förfrågan, plus en nedladdning från den remoten bara när den skiljer sig), så att ett problem på den tredje remoten syns innan den första pushen börjar. Av: pushar till varje remote i tur och ordning och rapporterar vad som hände. Global. |
| **Håll commit-graph-filen aktuell** | På som standard ([`git.commit_graph_maintenance`](config-toml.md#git-credentials-ssh)). GitPoulpi skriver gits commit-graph-fil (`objects/info/commit-graph`) för varje öppet repository när den saknas eller ligger efter grenarna (efter nya commits, efter en fetch): i bakgrunden, några sekunder efter att ha läst repositoryt, med låg prioritet, ett repository i taget, aldrig medan ett annat program skriver den. Grafen, det totala antalet commits och en fils historik läser då den filen i stället för varje commit, vilket märks i ett stort repository (se [Prestandabudgetar](../../developer/perf-budgets.md), ”Repository tuning”). Ett repository med `core.commitGraph = false` lämnas i fred. Av: GitPoulpi skriver aldrig filen (gits egen `gc` kan fortfarande göra det). Global. |
| **Fast-forward vid merge** | Vad en merge du startar gör när grenen helt enkelt kunde fast-forwardas: **never** (standard) gör alltid en merge-commit, **allowed** gör fast-forward när det går (gits eget standardbeteende), **only** gör fast-forward eller avvisar. Global ([`git.merge_fast_forward`](config-toml.md#git-credentials-ssh)); ett repository åsidosätter den på sin sida [Alternativ för merge](#repo-specifikt-alternativ-för-merge). |
| **Standardkodning** | Kodningen som används för att visa text som **inte är giltig UTF-8**: filinnehåll, blame, diffar och commit-meddelanden. Sidan har en global rad och en rad för det här repositoryt; repositoryraden vinner. Giltig UTF-8 avkodas aldrig om, och staging omkodar aldrig något. |
| **core.autocrlf**, **core.eol** | Det här repositoryts egna git-inställningar. Raden skriver `core.autocrlf` eller `core.eol` i repositoryts git-konfiguration. **(ärvd)** tar bort repositoryvärdet, så din globala git-konfiguration gäller. `Ctrl+Z` återställer föregående värde. CLI-motsvarigheten är `gitpoulpi repo-config`. |
| **Filsystemsövervakning (core.fsmonitor)** | Det här repositoryts egen git-inställning. På skriver `core.fsmonitor = true` i repositoryts git-konfiguration: git startar sin inbyggda filsystemsövervakning, en liten bakgrundsprocess som talar om vilka filer som har ändrats, så att git status inte går igenom hela arbetskatalogen. Av tar bort nyckeln (din globala git-konfiguration gäller igen); GitPoulpi skriver den aldrig utan det här reglaget. När GitPoulpi tar bort en worktree stoppar det först den worktreens övervakning. Kräver ett git med den inbyggda övervakningen (2.36 eller senare på Windows och macOS; Linux-byggen som innehåller den, `git version --build-options` listar `feature: fsmonitor--daemon`); med ett annat git säger raden att den inte är tillgänglig. libgit2 läser varken den här nyckeln eller cachen för ospårade filer: de snabbar upp status där systemets git kör den ([Git-backend](#git-backend), **Status**). `Ctrl+Z` återställer det föregående värdet. |
| **Cache för ospårade filer (core.untrackedCache)** | Det här repositoryts egen git-inställning. På skriver `core.untrackedCache = true`: en status kommer ihåg vilka mappar som inte innehöll några nya filer och söker inte igenom dem igen. Fungerar med eller utan övervakningen. Av tar bort nyckeln. `Ctrl+Z` återställer det föregående värdet. När repositoryt spårar 10 000 filer eller fler och en av de två är av, påpekar ett enradigt tips ovanför dem det, utom på Windows, där mätningar visade att båda gjorde en vanlig status långsammare. Motsvarigheten i CLI:t är `gitpoulpi repo-config set core.fsmonitor true` (`unset` för att ta bort). |
| **Extra push-mål för nya grenar** | Bara det här repositoryt: under den rubriken en kryssruta per remote i repositoryt. En ikryssad remote blir ett extra push-mål för varje ny gren, utöver dess upstream, i det ögonblick grenen först får en upstream (en första push som anger den, eller en gren skapad från en remote-gren). Valet kopieras till grenens egna `gitpoulpi-push-to`-nycklar, så grenar som redan finns ändras inte: redigera dem från märket **Remotes** på deras rad i Refs (eller `u` på raden). Sparas i repositoryts data (`default_push_targets` i `repo-state.toml`). |
| **Git LFS** | Visar Git LFS i gränssnittet. Se [Git LFS](lfs.md). |
| **Installera LFS-filter före pull och push** | Före en pull eller en push körs `git lfs install --local` när repositoryt använder LFS och dess filter saknas. |
| **Programmet git-lfs** | Det identifierade programmet `git-lfs` (skrivskyddat). |
| **Initiera LFS för det här repositoryt** | Kör `git lfs install --local` nu. |

### Repo-specifikt: SSH & inloggning

`gitpoulpi ui show settings ssh-credentials`. Hur *det här repositoryt* loggar in, sparat i GitPoulpis privata mapp: inget
skrivs till repositoryt eller till gits config, och det kan inte ångras (som vilken inställning som helst). Det används
bara av fetch, pull, push, submoduler och LFS i det här repositoryt. CLI-motsvarigheten är `gitpoulpi repo-auth`
(se [CLI-referensen](cli-reference.md)). Sidan nås också från kommandopaletten:
**Repository: SSH & inloggning...**. Inget skickas förrän du trycker på **Spara**; sidan frågar daemonen, så den
blockerar aldrig.

| Rad | Vad den gör |
|---|---|
| **HTTPS: Logga in med** | **System** (gits egna helpers, standard), **GitPoulpi-konto** (en integrations token; konton vars värd är en av det här repositoryts remotes kommer först, och raden under säger vad den senaste tokenkontrollen fann: saknade och extra behörigheter), **Credential helper** eller **Tokenkommando**. |
| **Git-användarnamn** | Skickas som användarnamn till HTTPS-remotes. Med **System** låter det en credential manager välja ett av flera sparade konton. |
| **Ignorera credential helpers som det här repositoryt anger** | Bara **System**. De helpers repositoryt anger själv (dess `.git/config`, filer den inkluderar) listas under raden med filen var och en kommer från; system- och globala helpers fungerar som förut. |
| **Helper**, **Kommando**, **Värdar**, **Cache (minuter)** | Ett kommando som repositoryt kör för att logga in. En *helper* är en git credential helper; ett *tokenkommando* skriver ut en token (argumentlistan delas vid mellanslag, med citattecken runt ett argument som innehåller mellanslag, och visas under **Körs som**; inget skal kör det, det körs i repositoryts mapp). **Värdar** begränsar det till de värdarna (tomt: huvudremotens värd); **Cache** är hur länge en token återanvänds (50 minuter som standard). **Använd det här repositoryts nuvarande helper** kopierar helpern som repositoryt anger till fältet. |
| **Använd för värd-API:et (ärenden, pull requests)** | Med ett tokenkommando: samma kommando ger också token för det här repositoryts ärende- och pull request-anrop, i stället för din personliga token (en installationstoken för en GitHub App, så kommentarer visas som appen). Att slå på eller av det ber om bekräftelse. Se ”Att agera som en GitHub App-bot” i guiden för [värdintegrationer](hosting-integration.md). |
| **Tilldelning** | **Tillåten** (standard) eller **Blockerad**, sparas direkt. Blockerad kan inget tilldelas i det här repositoryts ärenden och pull requests från appen, CLI:t eller en agent; befintliga tilldelade syns kvar. |
| **SSH: Logga in med** | **System** (ssh:s egen konfiguration, agenten och standardnycklarna), **Nyckelfil** eller **Kontonyckel** (en integrations nyckel). |
| **Privat nyckelfil** | Välj en av nycklarna som finns i `~/.ssh` eller skriv en sökväg. Bara den här nyckeln erbjuds, till varje SSH-remote i repositoryt, submoduler inräknade. När andra konton kan läsa nyckelfilen (en behörighetsbit för grupp eller andra på Linux och macOS, en post för Everyone, Users eller Authenticated Users på Windows) säger en varning att OpenSSH avvisar en sådan nyckel (”bad permissions”) och **Begränsa till mitt konto** åtgärdar det (`chmod 600`, eller en DACL bara för ditt konto och SYSTEM på Windows). |
| **Known hosts-fil**, **Strikt kontroll av värdnyckel** | En valfri fil med betrodda värdnycklar, och att avvisa en värd som inte finns i den. |
| **ssh-program** | Programmet som kommer att köras (skrivskyddat). |
| **Fastsatt i gits config** | Bara när det här repositoryt anger en egen `core.sshCommand` (den gamla fastsättningen ”SSH-nyckel för det här repositoryt”, som GitPoulpi brukade skriva). Kommandot visas skrivskyddat. **Flytta till GitPoulpi** sparar motsvarande val av **Nyckelfil** och tar sedan bort fastsättningen från gits config; det erbjuds när kommandot är en enkel `ssh -i <nyckel>`-fastsättning, och bara medan sidan inte har osparade ändringar och dess SSH-val fortfarande är **System**. Varje annat kommando visas i stället med en anmärkning: redigera det med `git config`. Flytten kan inte ångras, som varje inställning här, och borttagningen av fastsättningen ligger inte heller på Ångra-stacken (inget går förlorat: nyckeln finns i profilen). |
| **Remotes** | Skrivskyddat: varje remote med sitt protokoll och identiteten den kommer att använda. Inställningar som profilen åsidosätter (`core.sshCommand`, `credential.helper`) listas med sin fil, och en profil som inte kan användas säger varför. |

Knappar (en tangent för var och en: `Tab`/`Left`/`Right` mellan dem, `Enter` trycker):

- **Testa anslutning** kontrollerar varje remote med de sparade valen, fetch först och sedan push (inga data flyttas), och
  öppnar en resultatpanel: per remote ok eller misslyckades, identiteten som svarade (nyckeln servern godkände, eller kontot
  vars token godkändes), tiden det tog och en enkel förklaring av ett misslyckande. Den körs i bakgrunden, med en spinner
  efter en stund. Panelen rullar med `Up`/`Down`, `PgUp`/`PgDn`, `Home`/`End`, hjulet och sin rullningslist, och
  stängs med `Esc` eller sitt kryss. Palettmotsvarigheten är **Repository: Testa anslutning**.
- **Spara** skickar valen. **Ångra ändringar** släpper de osparade. Att stänga Inställningar med osparade val frågar först.
- **Använd standard** frågar och glömmer sedan profilen: gits helpers för HTTPS och ssh:s egen konfiguration för SSH.
  Palettmotsvarigheten är **Repository: Använd standardinloggning**, som också frågar.

Att spara en **Credential helper** eller ett **Tokenkommando** frågar först **Tillåta det här kommandot?**: kommandot visas
ord för ord (styrtecken skrivs ut, långa rader bryts), med sin SHA-256 och två svar, `1` **Spara och tillåt**
och `2` **Avbryt**. Inget svar är valt förrän du trycker på en piltangent eller en siffra, så ett oavsiktligt `Enter` gör
ingenting; `Esc`, **Avbryt** och panelens kryss avbryter alla. `PgUp`/`PgDn`/`Home`/`End` och rullningslisten rullar ett långt
kommando. Om kommandot redan är sparat och oförändrat frågar det inte igen när du sparar den andra halvan av sidan.

En profil som inte kan användas (en nyckelfil som saknas, en källa som den här versionen inte kör ännu) gör att överföringen
misslyckas med sin orsak i stället för att falla tillbaka på maskinens egen identitet.

När profilen inte är helt standard slutar menyn **Push** med en rad som säger vem push loggar in som (**Loggar in som:
github-corp (token)** eller **SSH-nyckel: work_ed25519**); den öppnar den här sidan. Samma rad läggs till i
Aktivitetsloggens poster för fetch, pull och push. Ett misslyckande som orsakats av sidans val (en credential helper som inte
kunde köras, en SSH-värdnyckel som ännu inte är känd, en avvisad inloggning, ett tokenkommando som misslyckades, en token som
inte skickades eftersom servern inte är kontots adress) visar en knapp **SSH & inloggning...** på sin post i Aktivitetsloggen
(`r` på posten), bredvid **Öppna Integrationer** när ett integrationskonto kan vara källan. Flikmenyns rad
**SSH & inloggning...** öppnar också sidan; den ersätter den gamla fastsättningsmenyn **SSH-nyckel...** och dess palettpost.

### Repo-specifikt: Delvis utcheckning

Samma kontroller som dialogen Delvis utcheckning (`Repository: Delvis utcheckning...`), som en sida bland det här
repositoryts inställningar (`gitpoulpi ui show settings sparse-checkout`).

| Alternativ | Vad det gör |
|---|---|
| **Status** | Om den här arbetskatalogen är en delvis utcheckning. |
| **Kataloger att behålla** | En katalog per rad, relativt repositoryts rot. `Enter` (eller ett klick) öppnar en redigerare med flera rader: `Ctrl+S` behåller texten, `Esc` kastar den. När delvis utcheckning är på visar fältet de aktuella katalogerna. Gits cone-läge känner bara kataloger (inga mönster, inga enskilda filer), filerna i roten är alltid utcheckade och en tom lista avvisas. |
| **Starta delvis utcheckning** | Checkar bara ut de listade katalogerna. När delvis utcheckning väl är på heter samma knapp **Tillämpa kataloglistan** och tillämpar den ändrade listan: en katalog som har tagits bort från listan tas bort ur din arbetskatalog. Gråad medan listan är tom. |
| **Stoppa delvis utcheckning** | Tillbaka till full utcheckning: alla filer kommer tillbaka (efter en bekräftelse). Gråad medan delvis utcheckning är av. |
| **Uppdatera delvis utcheckning** | Tillämpar den nuvarande listan igen (till exempel efter att ett skript eller ett annat verktyg har checkat ut filer utanför den). Den skickar de nuvarande katalogerna, inte fältets osända text. Gråad medan delvis utcheckning är av. |

Knapparna körs som vanliga bakgrundsåtgärder (sidan visar ”tillämpar delvis utcheckning...” medan en pågår). Precis som
dialogen finns de inte på Ångra-stacken: inget går förlorat, och **Stoppa** tar tillbaka alla filer.

### Repo-specifikt: LFS

LFS-läget för det här repositoryt (`gitpoulpi ui show settings lfs`; finns inte i ett bygge utan LFS).

- **Inte initierat:** ”Git LFS är inte konfigurerat i `<repository>`” och knappen **Konfigurera LFS här**, som kör
  `git lfs install --local` (det här repositoryts filter och hooks, aldrig din globala konfiguration; kräver
  `git-lfs`). När repositoryts `.gitattributes` redan skickar filer genom LFS men dess hooks saknas säger sidan det.
- **Initierat:** ”Git LFS är konfigurerat i `<repository>`”, och mönstren som spåras i `.gitattributes`
  (`filter=lfs`).

LFS räknas som **initierat** när det här repositoryt har egna LFS-hooks (hooken `pre-push` eller `post-checkout` som
`git lfs install --local` skriver). Enbart filter räcker inte: `git lfs install` på användarnivå ställer in dem för varje
repository, så varje repository skulle se initierat ut.

Verktygsfältets knapp **`LFS ▾`** följer samma läge: den visas bara i ett repository där LFS är initierat eller där
`.gitattributes` redan använder det, och är dold i ett vanligt repository (och tills den första LFS-läsningen för ett
repository har kommit in, så den kan dyka upp en kort stund efter att repositoryt öppnats). Att initiera från den här
sidan gör att den visas. Palettkommandona `LFS:` finns kvar överallt, även **LFS: Initiera för det här repositoryt**.

### Repo-specifikt: Commit

Hur en commit gjord i det här repositoryt beter sig (`gitpoulpi ui show settings commit`). Båda reglagen är **av** som
standard och sparas bara för det här repositoryt (`[preferences]` i
[`repo-state.toml`](config-reference.md)).

| Inställning | Vad den gör |
|---|---|
| **Push vid varje commit** | Efter en lyckad commit pushas den utcheckade grenen till sin upstream, som en vanlig push (en spårad överföring, med texten ”checkar in, sedan push...”). En gren utan upstream checkas in men pushas inte, och aviseringen säger det: den första pushen av en ny gren förblir **Push**-knappens, som sätter upstream. En avvisad push öppnar det vanliga kortet för avvisad push; commiten finns kvar. |
| **Kringgå git-hooks som standard för varje commit** | Kryssrutan **Hoppa över hooks** i commit-formuläret (bredvid **Amend föregående commit**; `Shift+H` i Status-rutan, eller **Commit: Växla att hoppa över hooks** i paletten) är ikryssad från början, så hookarna `pre-commit` och `commit-msg` körs inte (`git commit --no-verify`). Det förblir ett val för varje commit: efter en commit går det tillbaka till den här standarden. |

Utan standarden körs ett repositorys commit-hooks vid varje commit, oavsett vilken backend GitPoulpi använder (ett
repository med commit-hooks checkas in via systemets `git`, eftersom libgit2 inte kör några). En hook som misslyckas visar
sin utdata i sin post i aktivitetsloggen (statusraden säger att commiten misslyckades) och ingenting checkas in.

### Repo-specifikt: Alternativ för merge

Två inställningar. **Fast-forward** säger vad en merge gör när grenen helt enkelt kunde fast-forwardas:

| Val | En merge du startar... |
|---|---|
| **(ärvd)** | följer den globala inställningen **Fast-forward vid merge** på sidan Git (standard **never**). |
| **never** | gör alltid en merge-commit (`git merge --no-ff`), även när grenen bara ligger före. Commitens första förälder är den gamla spetsen, den andra den mergade grenen, och dess meddelande är gits eget (`Merge branch 'x' into y`). |
| **allowed** | gör fast-forward när det går och annars en merge-commit (gits standard). |
| **only** | gör fast-forward, och avvisar med *cannot fast-forward* när grenarna har divergerat (`git merge --ff-only`). |

Den gäller varje merge du startar: grenens meny, dra och släpp, `Merge` i paletten och `gitpoulpi merge` (vars flaggor `--ff`,
`--no-ff` och `--ff-only` åsidosätter den för en merge). Menyerna säger vad mergen kommer att göra:
*Merge x i y (merge-commit)*, *(gör fast-forward)* eller *(bara fast-forward)*, och den separata posten
*Fast-forward y till x* (och dess palettkommando) finns kvar ett handgrepp bort under varje val. En merge-commit är en
vanlig Ångra-post, som en fast-forward. Flow-åtgärderna väljer sin egen merge-strategi och ignorerar den här inställningen.

Ditt eget val går före gits: en merge som GitPoulpi startar under **never** eller **only** skickar flaggan uttryckligen, så en
[`merge.ff`](config-toml.md#git-credentials-ssh) i repositoryts git-konfiguration åsidosätts. Bara under **allowed** gäller gits `merge.ff` fortfarande, och när repositoryt
sätter den visar sidan den under raden. (Bara repositoryts egen `.git/config` läses för den raden, inte din globala git-konfiguration.)

**Squash** (av som standard). När det är på läggs ändringarna från en lokal gren (grenens meny, dra och
släpp, `Merge` i paletten) i indexet utan att göra en merge-commit (`git merge --squash`): commiten överlåts åt dig.
Commit-formuläret öppnas med gits squash-meddelande (`SQUASH_MSG`, kommentarsraderna borttagna), en gång per
squash. Efteråt pågår ingenting (ingen `MERGE_HEAD`), så **Avbryt** gäller inte: för att backa ut, förkasta de
stagade ändringarna. En squash som stoppas av konflikter lämnar dem i Status-rutan som vilken merge med konflikter som helst.
De stagade ändringarna är inte en Ångra-post (ingen ref flyttades, så det finns inget att återställa); CLI:ts
`gitpoulpi merge <gren> --squash` gör detsamma, oavsett inställning. En squash går före **Fast-forward**.

### Repo-specifikt: Meddelandemall

Ett meddelande som commit-formuläret börjar med (`gitpoulpi ui show settings commit-template`).

- **Fyll i en tom commit-panel med mallen**: ett *tomt* commit-formulär fylls i med mallen, en gång per commit
  (att tömma det för hand respekteras till nästa commit).
- **Ta bort kommentarsrader när en commit görs**: när commiten görs tas rader som börjar med `#` (eller repositoryts
  `core.commentChar`) bort ur meddelandet, som `git commit --cleanup=strip` skulle göra. GitPoulpi checkar in med
  `-m`, som git inte rensar, så det gör det själv. Med reglaget av blir en `#`-rad kvar i commiten.
- **Sammanfattning** (etiketten räknar de 72 kolumnerna som är kvar, och hur många som är över) och en **Beskrivning** med
  flera rader (`Enter` eller ett klick öppnar redigeraren, `Ctrl+S` behåller den).
- **Spara mall** skriver mallen till `commit-template.txt` i repositoryts datamapp (se
  [`session.per_repo_state_dir`](config-toml.md#repos-session)) och ställer in det här repositoryts `commit.template` på den filen, så att `git commit` på
  kommandoraden och andra verktyg också använder den. Om `commit.template` redan pekar på en annan fil visar sidan den
  filens sökväg, redigerar *den filen* och lämnar inställningen orörd.

### Repo-specifikt: Konfliktförebyggande

`gitpoulpi ui show settings conflict-prevention`. Sidan för proaktiv konfliktdetektering i det här repositoryt
(se [Lösa merge-konflikter](merge-conflicts.md#konfliktförebyggande)):

- **Aktivera proaktiv konfliktdetektering med målgren**: på som standard. Att avmarkera den stänger av detekteringen
  bara för det här repositoryt; det globala reglaget är **Aktivera proaktiv konfliktdetektering** på den globala sidan **Konfliktförebyggande**.
  Båda måste vara på.
- **Basgrenar från**: var det här repositoryts basgrenar kommer från. **Standard** följer den globala standarden
  (den inbyggda `**`, eller listan som valts under **Standardlista för basgrenar** i Inställningar > Konfliktförebyggande); **Lista: <namn>**
  följer en av dina namngivna listor, så att redigera listan ändrar även det här repositoryt; **Egen lista** är en lista för
  repositoryt självt (att välja den börjar med en kopia av mönstren som gäller). En repositoryfil som skrevs innan det här valet
  fanns och som har egna mönster läses som **Egen lista**.
- **Basgrenar** (ett mönster per rad): med **Egen lista** öppnar `Enter` eller ett klick redigeraren och `Ctrl+S` behåller
  den; med **Standard** eller **Lista** visas mönstren som gäller skrivskyddade. Mönstertabellen under fältet är
  referensen:

  | Mönster | Matchar |
  |---|---|
  | `origin/main` | bara den grenen |
  | `origin/**` | varje gren på remoten `origin` |
  | `origin/feature/**` | grenarna på `origin` som börjar med `feature/` |
  | `!origin/abc` | utesluter den grenen |

  En lokal gren är bara sitt namn (`main`), en remote-spårande har sin remote framför (`origin/main`). `*` och `?`
  stannar inom ett sökvägssegment, `**` korsar dem. Tomma rader och `#`-kommentarer ignoreras; en lista med enbart
  uteslutningar betyder ”varje gren utom dessa”. Valet lagras i `repo-state.toml` och läses in igen när Inställningar
  stängs.
- **Spara som lista...**: skriv ett namn och tryck `Enter`; mönstren som gäller blir en namngiven lista (samma som
  Inställningar > Konfliktförebyggande redigerar) och det här repositoryt följer den.
- **Återställ till standard** (frågar först): tar bort det här repositoryts val, lista och egna mönster; det följer
  standarden igen.
- **Använd arbetsflödets basgrenar** (visas när ett [grenarbetsflöde](branching-workflows.md) med basgrenar är
  inställt för repositoryt): fyller **Egen lista** med de baserna, var och en som lokal gren och som gren på valfri
  remote (`main` och `*/main`). Den kopierar dem en gång; den följer inte senare ändringar i arbetsflödet.

### Repo-specifikt: AI

![Repositoryts AI-sida: repositoryinstruktioner, med Lägg till i globala eller Ersätt globala, och en profil och instruktioner för varje åtgärd](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/sv/settings-repo-ai.png)

Det här repositoryts AI-profil och instruktioner för varje åtgärd, och
*Repositoryinstruktioner* som gäller för varje åtgärd i det här repositoryt.
Tomma fält använder de globala AI-inställningarna. Se [AI-hjälp](ai.md#instruktioner). Dess block *Kodgranskning* upprepar de
fyra raderna för granskningskontext: varje val börjar på *Använd globala (värde)*, som visar det globala värdet, och en tom
**Extra fil** visar den globala nedtonad (och har samma knapp **Bläddra...**; väljaren startar i
repositoryts rot och en fil i repositoryt lagras relativt den); omkopplaren **Ingen extra fil** stänger av den
globala extra filen för det här repositoryt, medan ett tomt fält fortsätter följa den; **Återställ till globala** (visas när repositoryt har egna värden)
sätter tillbaka alla. De lagras i det här repositoryts `repo-state.toml`.

### Repo-specifikt: Arbetsflöde

`gitpoulpi ui show settings workflow`. Grenarbetsflödet för det här repot (mall, identifiering, basgren) har en egen guide: [Grenarbetsflöden](branching-workflows.md#inställningar--arbetsflöde). Fliken **Allmänt**
innehåller det som inte är en regel (mall, identifiering, hooks, ärendeflöde, var den sparas); fliken **Regler** är en
[lista](#listor) i grupper (**Basgren**, **Grentyp**, **Slutföranderegel**); **+ Lägg till ▾** väljer slag
och objekt flyttas inom sin grupp. Till skillnad från de andra sidorna har den ett utkast (fältet finns på båda flikarna): ett fält som sitter fast
längst ned på sidan visar **● Osparat** (eller **Inga ändringar**) med **Spara i .gitpoulpi/workflow.toml (delad)**,
**Spara bara för mig** och **Förkasta ändringarna**, och att stänga Inställningar med ett osparat utkast frågar först.

## Filer, miljövariabler och CLI

- Inställningsfilerna är `config.toml` (gemensamma inställningar) och `tui.toml`
  (terminalgränssnittets gränssnittsinställningar) i operativsystemets
  konfigurationsmapp. `gitpoulpi config path` skriver ut deras platser;
  `gitpoulpi config get <key>` anger vilken fil en nyckel finns i.
- Tillstånd per repository finns i `.gitpoulpi/repo-state.toml` inuti
  repositoryt.
- `gitpoulpi config get <key>` och `gitpoulpi config set <key> <value>` läser och
  skriver varje inställning.
- Miljövariabler och kommandoradsflaggor åsidosätter filen.

[Konfigurationsreferensen](config-reference.md) ger detaljerna.
