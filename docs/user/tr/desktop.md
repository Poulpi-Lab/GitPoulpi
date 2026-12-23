[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · [한국어](../ko/desktop.md) · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · **Türkçe** · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop, kendi yerel penceresinde çalışan GitPoulpi'dir. Ayrı bir
ürün değildir: terminal arayüzüyle aynı özelliklere, aynı adlara, aynı komut
paletine ve aynı kısayollara sahiptir ve oturumun aynı arka plan süreciyle
konuşur; bu yüzden masaüstü penceresinden, terminal arayüzünden, CLI'dan veya
bir yapay zekâ ajanından (MCP) yapılan bir değişiklik diğerlerinde hemen
görünür.

Bu belgelerin geri kalanı masaüstü penceresi için de geçerlidir. Bu sayfa
yalnızca ona özgü olanları listeler: nasıl edinileceği, ayarlarının nerede
durduğu, eklediği masaüstü alışkanlıkları ve dışarıda bıraktığı birkaç terminal
özelliği. Bir hareketin veya bir ekranın gerçekten farklı olduğu yerlerde,
diğer sayfalarda buraya bağlantı veren kısa bir **Masaüstü** notu bulunur.

## Terminal arayüzüne ne ekler

![Bir depo açıkken masaüstü penceresi: Refs kenar çubuğu, commit grafiği ve commit formuyla birlikte çalışma değişiklikleri](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/tr/desktop-main.png)

Pencere terminal arayüzünün düzenini (sekmeler, araç çubuğu, Refs kenar çubuğu,
Log, sağ panel, durum çubuğu) ve her komutu korur, bir masaüstü uygulamasının
alışkanlıklarını da ekler:

- **Bir menü çubuğu**: Dosya, Düzenle, Görünüm, Depo, Dal, Git, Barındırma,
  Araçlar ve Yardım. Her öğe, kısayolu sağda gösterilen bir palet komutudur; bir
  grubun komutları yanında açılan bir alt menüdedir. Şu anda çalıştırılamayan
  bir öğe soluk görünür; işaretçiyi üzerinde bekletince nedenini söyler.
  Varsayılan olarak çubuk, `Alt` veya `F10` tuşuna basana kadar gizlidir; `Alt`
  + altı çizili harf bir menüyü doğrudan açar. **Ayarlar > Görünüm > Menü
  çubuğu** onu her zaman görünür tutar ya da hiç göstermez. Kısayol sütununda
  yalnızca tuş birleşimleri gösterilir: yalnızca tek bir yerden ulaşılan bir
  komut (yönetim sekmesinin bir tuşu, çift tık) orada hiçbir şey göstermez;
  işaretçiyi üzerinde bekletince nerede olduğunu söyler.
- **Yakınlaştırma**: `Ctrl+Plus`, `Ctrl+Minus` ve `Ctrl+0` (sayısal tuş
  takımında da) tüm pencerenin metnini ölçekler; Görünüm menüsünde ve palette
  aynı satırlar vardır. **Ayarlar > Görünüm > Yakınlaştırma (%)** değeri 50 ile
  300 arasında ayarlar.
- **Her yerde fare**, sistemin imleç şekilleriyle: denetimlerin üzerinde el,
  sürüklemenin metin seçtiği her yerde metin imleci, ayırıcılarda ve sütun
  kenarlarında boyutlandırma şekilleri. Hiçbir şey bir terminalin desteğine
  bağlı değildir.
- **Sürükle ve bırak**: ref'leri ref'lerin üzerine, dosyaları Unstaged ve Staged
  kutuları arasında, rebase planının ve Ayarlar listelerinin satırlarını, pano
  kartlarını sütunlar arasında. Sürüklediğiniz şey, işaretçiyi kendisinin soluk
  bir kopyası olarak izler: aynı ref hapı, satır, sekme ya da sütun başlığı.
- **Taşınabilir ve boyutlandırılabilir iletişim kutuları**: bir iletişim
  kutusunu başlık çubuğundan sürükleyin, büyük olanları dört kenarından ve dört
  köşesinden herhangi biriyle boyutlandırın; başlık çubuğuna çift tıklamak
  iletişim kutusunu kendi boyutuna ve yerine geri getirir. Klavye karşılığı
  terminal arayüzündekiyle aynıdır (`Ctrl+N`, ardından `m`). Bkz.
  [Pencereleri taşımak ve boyutlandırmak](mouse-and-gestures.md#pencereleri-taşımak-ve-boyutlandırmak).
- Diff'te, commit ayrıntılarındaki commit mesajında ve düzenleyicide fareyle
  **metin seçimi**; `Ctrl+C` ile (diff'te `y` ile de) sistem panosuna
  kopyalanır.
- **Başlık çubuğundaki pencere düğmeleri**: küçült, büyüt ve kapat, ayrıca Genel
  arama'nın hemen solunda komut paletini açan bir **Palet** düğmesi (`Ctrl+P`);
  sekme satırı `…` sekme listesini korur ama `⌘` düğmesi yoktur.
- **Kendi yazı tipleri**: arayüz ve eş aralıklı yazı tipleri programın içine
  gömülüdür, bu yüzden simgeler için Nerd Font veya emoji yazı tipi gerekmez.
  Pencerenin beş bölümü (arayüz, Log, kenar çubuğu, ayrıntılar, kod) her biri
  kendi ailesine, boyutuna ve kalınlığına sahip olabilir.
- **Pencerenin çizdiği görseller**: commit grafiği, yazar avatarları ve görsel
  görünümü hiçbir terminal grafik protokolüne ihtiyaç duymaz.

![F10 ile gösterilen menü çubuğu, Git menüsü açık: her öğe kısayoluyla birlikte, şu anda çalıştırılamayan öğeler soluk](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/tr/desktop-menu-bar.png)

Aynı klavye öncelikli tasarım korunur: `?` her tuşu listeler, `Ctrl+P` her
komutu bulur, `Ctrl+,` Ayarlar'ı açar.

!["stage" ile süzülmüş komut paleti](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/tr/desktop-palette.png)

## Nasıl edinilir

Her sürüm, terminal ürününün yanında aynı sürüm numarasıyla GitPoulpi
Desktop'ı da getirir: her sistem için bir sürüm arşivi (Windows x86_64, Linux
x86_64, Apple silicon ve Intel üzerinde macOS), bir Windows yükleyicisi ve bir
MSI, Linux ve macOS için `install.sh --product desktop`, ayrıca Chocolatey,
Scoop, apt ve Homebrew (bir cask) için `gitpoulpi-desktop` paketi, winget için
`GitPoulpi.GitPoulpiDesktop` ve AUR'da `gitpoulpi-desktop-bin`. Tablo ve
adımlar [Kurulum](installation.md#gitpoulpi-desktop) sayfasındadır. Bunların
her biri pencereyi kendi `gitpoulpi` programı kopyasıyla, bir terminal
kurulumunun yanına (asla üzerine değil) kurar ve terminal ürünü gibi kendi
kanalından güncellenir (bkz. [Güncellemeler](updates.md)).

Terminal ve Nerd Font dışında terminal arayüzünün ihtiyaç duyduğu her şeye
(2.34 veya daha yeni bir sistem `git`'i, bkz.
[Nelere ihtiyacınız var](installation.md#nelere-ihtiyacınız-var)) ihtiyacınız
vardır.

### crates.io'dan

Güncel, kararlı bir Rust araç zinciriyle:

```
cargo install --locked gitpoulpi-desktop
```

Bu komut `gitpoulpi-desktop` programını Cargo'nun `bin` klasörüne derler.
Yanında başka bir şeye ihtiyacı yoktur: pencere kendi arka plan sürecini kendisi
başlatır. Ayarlar'daki terminal arayüzü başlatıcıları `gitpoulpi` programını
aynı klasörde arar; `cargo install --locked gitpoulpi-cli` onu oraya koyar.
Linux'ta derleme, xcb ve xkbcommon geliştirme dosyalarına ihtiyaç duyar (Debian
ve Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
libvulkan-dev libfontconfig-dev`). Güncellemek için aynı komutu yeniden
çalıştırın; yeni bir sürüm çıktığında güncelleme paneli bu komutu gösterir.

### Kaynaktan derleme

Ayrıca güncel, kararlı bir Rust araç zincirine ihtiyacınız vardır. Ardından
deponun bir klonunda:

```
cd desktop
cargo build --release
```

Program `desktop/target/release/gitpoulpi-desktop` dosyasıdır (Windows'ta
`.exe`). Klonun kökünden `./build-desktop.sh` (Windows: `build-desktop`) aynı
işi yapar ve boyutunu yazdırır; `build-desktop-opti` ve `build-desktop-custom`
optimize ve özel derlemeleri üretir (bkz.
[Özel derlemeler](custom-builds.md#masaüstü-penceresi)).
İlk derleme grafik arayüz araç setini derler ve birkaç dakika sürer. Masaüstü
kodunun `desktop/` içinde kendi Cargo çalışma alanı vardır, bu yüzden kök
klasörün derlemesine dahil değildir. Kaynaktan derlenen bir program kendini
güncellemez (bkz. [Güncellemeler](updates.md)).

## İlk başlatma

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO` (veya terminal arayüzündeki yazımıyla `--repo PATH`) bir depo veya bir
  deponun içindeki bir klasördür; verilmezse geçerli klasör kullanılır. Hangi
  sekmenin açılacağı terminal arayüzündeki kurallara uyar
  ([Ayarlar > Genel](settings.md#genel) sayfasındaki **Başlangıç sekmesi**
  ayarları).
- Tek pencere: masaüstü sürümünün pencerelerinden biri açıkken onu yeniden
  başlatmak (bir terminalden, bir komut takma adından veya bir kısayoldan)
  klasörü o pencerede bir sekme olarak açar, klasör zaten açıksa sekmesini
  gösterir, pencereyi öne getirir ve sonlanır. Bir kısayoldan veya hiçbir
  deponun içinde olmayan bir klasörden yapılan başlatma yalnızca pencereyi öne
  getirir. **Açık pencereyi yeniden kullan** (Ayarlar > Başlatıcı,
  [`ui.reuse_window`](desktop-toml.md#desktoptoml-içinde-ui), varsayılan olarak
  açık) bunu kapatır: o zaman her başlatma kendi penceresini açar.
- `-a`, `--add [PATH]`, **Açık pencereyi yeniden kullan** kapalı olsa bile
  PATH'i (varsayılan: geçerli klasör) açık pencerede bir sekme olarak açar; açık
  pencere yoksa o klasörle yeni bir pencere başlatır. `--no-raise` pencereyi
  olduğu yerde bırakır, `--new-window` bir kereliğine ayrı bir pencere açar.
- `-s`, `--session NAME`, CLI'daki `--session` gibi başka bir adlandırılmış
  oturuma katılır (bkz. [CLI başvurusu](cli-reference.md)); yukarıdaki
  seçeneklerden biriyle yalnızca o oturumun penceresi kullanılır.
- `--theme`, `--lane-theme` ve `--lang`, temayı, grafiğin renk paletini ve dili
  yalnızca bu çalıştırma için geçersiz kılar. `-h` seçenekleri, `-V` sürümü
  yazdırır; bilinmeyen bir seçenek listeyle birlikte reddedilir.
- `--shortcut install|remove [launcher|desktop|startmenu]`, pencerenin
  kısayolunu tam olarak **Ayarlar > Başlatıcı** gibi oluşturur veya kaldırır ve
  pencere açmadan sona erer. Yükleyiciler bunu kullanır; `launcher` (varsayılan)
  uygulama menüsü, Başlat menüsü veya Uygulamalar'dır.
- macOS'ta `GitPoulpi Desktop.app` paketini Finder'dan veya Dock'tan açmak bir
  kısayoldan başlatma sayılır (`--launcher`).

Windows'ta pencere öne gelir. Linux'ta pencere, masaüstü ortamından kendisini
öne getirmesini ister; ortama bağlı olarak öne gelir ya da yalnızca dikkat
istiyor diye işaretlenir. Yalnızca masaüstü sürümünün pencereleri kullanılır:
açık bir terminal arayüzü sekmeyi asla almaz.

Masaüstü penceresinin başka bir GitPoulpi programına ihtiyacı yoktur: çalışan
bir arka plan süreci yoksa oturumun sürecini kendisi başlatır. Masaüstü sürümü
ve terminal arayüzü, her birinin kendi arka plan süreçleri olan iki ayrı
programdır; ikisi aynı kurulumdan veya aynı kaynak kodu kopyasından gelse bile
hiçbiri diğerini bulmaz, öne getirmez veya durdurmaz. Masaüstü penceresinden
başlatılan bir `gitpoulpi` CLI'ı veya yapay zekâ ajanı (pencerenin açtığı bir
terminal veya ajan) masaüstü sürümünün oturumuna katılır, böylece ajanın
yaptıkları pencerede görünür; başka bir yerden başlatılanlar terminal
arayüzünün oturumlarıyla çalışır.

## Başlatıcı girdisi

**Ayarlar > Başlatıcı** terminal arayüzündeki gibi çalışır (bkz.
[Ayarlar](settings.md#başlatıcı)), tek bir farkla: masaüstü penceresinden
oluşturulan kısayollar masaüstü penceresini başlatır. **Başlatıcı: Kısayol
Oluştur** ve **Başlatıcı: Masaüstü Kısayolu Oluştur**, masaüstü programının
`GitPoulpi Desktop` adlı kendi girdisini (kaynak klonundan derlenen bir program
için `GitPoulpi Desktop (dev)`, başka bir kurulum bu adı zaten taşıyorsa sonuna
bir numara eklenir; **Ayarlar > Başlatıcı** içindeki **Başlatıcı adı** satırı
adını değiştirir) uygulama başlatıcısına veya Başlat menüsüne ve Masaüstü'ne
yazar. Girdi `gitpoulpi-desktop --launcher` komutunu terminal olmadan doğrudan
çalıştırır, bu yüzden **Başlatıcıdan başlangıç sekmesi** ona uygulanır.
Dosyalarının kendi adları vardır, bu yüzden terminal arayüzünün kısayollarına
hiç dokunulmaz. Linux'ta girdi pencerenin sınıfını (`gitpoulpi-desktop`) taşır,
böylece bir dock pencereyi onun altında gruplar. Terminal arayüzününki gibi
girdi de her başlatmada taşınan bir programı veya ahtapotun yeni rengini
kendiliğinden izler. Masaüstü programının kendi ahtapot rengi vardır: onu
Ayarlar'ındaki **Ahtapot rengi** satırı ve GitPoulpi Hakkında penceresi belirler
(`desktop_logo_color`); terminal arayüzünün rengi ile masaüstünün rengi birbirini
asla değiştirmez.

Komut takma adları, PATH girdisi ve dosya yöneticisinin **GitPoulpi'de aç**
menüsü kurulumun kendisine aittir ve terminal arayüzünün Ayarlar'ından olduğu
gibi terminal arayüzünü başlatır.

## Ayarlar: bir ortak dosya, her arayüz için bir dosya

Masaüstü penceresi terminal arayüzüyle aynı Ayarlar ekranını açar (aynı
sayfalar, adlar, arama ve palet satırları) ve aynı yapılandırma klasöründeki üç
dosyaya yazar:

| Dosya | İçerdiği | Yazan |
|---|---|---|
| `config.toml` | Ortak olan her şey: depolar, hesaplar ve entegrasyonlar, git davranışı, YZ, MCP, güncellemeler, kurulumlar, harici araçlar. | İki arayüz de, CLI. |
| `tui.toml` | Terminal arayüzünün arayüz ayarları ve `[keybindings]` tablosu. | Yalnızca terminal arayüzü. |
| [`desktop.toml`](desktop-toml.md) | Masaüstü penceresinin arayüz ayarları ve `[keybindings]` tablosu. | Yalnızca masaüstü penceresi. |

Bu yüzden bir arayüz ayarının (dil, tema, grafik renkleri, düzen, sütunlar,
diff ve görsel gösterimi, tarihler, tuş atamaları...) **her arayüz için bir
değeri** vardır: masaüstü penceresinde temayı değiştirmek terminal arayüzünün
temasını değiştirmez, tersi de geçerlidir. Her anahtarın sınıflandırması
`crates/gitpoulpi-config/src/split.rs` içindeki `KEY_HOME`'dur.

- **İlk başlatma yerleşik varsayılanları kullanır.** `desktop.toml`,
  `tui.toml` dosyasından kopyalanmaz: dosya yoksa pencere **Otomatik** dil ve
  **Sistem** temasıyla açılır (`crates/gitpoulpi-config/src/schema/desktop_ui.rs`
  içindeki `DesktopUiConfig::default()`; her ortak varsayılanı
  `crates/gitpoulpi-config/src/schema/ui.rs` içindeki `UiConfig::default()`
  değerinden alır). Bir varsayılan terminal arayüzününkinden farklıdır: **Yazar
  avatarları** ([`ui.avatars`](desktop-toml.md#desktoptoml-içinde-ui)) **graph**
  değerindedir (terminal arayüzünde kapalıdır). Dosyadaki açık bir değer her
  zaman kazanır.
- **Terminal (16 colors) terminal arayüzünde kalır.** Bu tema (`terminal`)
  yalnızca terminalin kendi 16 rengini kullanır ve bir pencerede okunmaz: bu
  yüzden masaüstü penceresi onu listelemez ve
  `gitpoulpi config set desktop.ui.theme terminal` onu reddeder. Onu hâlâ
  belirten bir `desktop.toml` ya da `--theme` varsayılan **Sistem** temasını
  alır; dosya olduğu gibi bırakılır.
- **Başka yerde yapılan düzenlemeler bir saniye içinde uygulanır**: bir metin
  düzenleyici, CLI veya başka bir pencere.
- **CLI'dan** masaüstü anahtarları `desktop.ui.<anahtar>` biçimindedir:
  `gitpoulpi config set desktop.ui.theme nord` `desktop.toml` dosyasına yazar ve
  `gitpoulpi config path` onun yolunu `desktop_file` olarak gösterir.
  `GITPOULPI_DESKTOP_UI_<ANAHTAR>` değişkeni, terminal arayüzü için
  `GITPOULPI_UI_<ANAHTAR>` gibi, bir anahtarı tek bir çalıştırma için geçersiz
  kılar.
- **Tuş atamaları**: **Ayarlar > Klavye ve fare**, `desktop.toml` dosyasının
  [`[keybindings]`](desktop-toml.md#keybindings) tablosunu terminal
  arayüzündekiyle aynı sözdizimi ve kurallarla düzenler (bkz.
  [Klavye kısayolları](keybindings.md#yeniden-atama)).
- `GITPOULPI_CONFIG_DIR`, her GitPoulpi programında olduğu gibi pencereyi başka
  bir yapılandırma klasörüne yönlendirir.

### Yalnızca masaüstü penceresinde olan ayarlar

- **Menü çubuğu** (Ayarlar > Görünüm): Her zaman görünür, Alt'a basınca
  (varsayılan: `Alt` veya `F10` tuşuna kadar gizli) ya da Asla (komut paleti
  yine her komuta ulaşır). Anahtar:
  [`ui.menu_bar`](desktop-toml.md#menü-çubuğu-ve-yakınlaştırma).
- **Yakınlaştırma (%)** (Ayarlar > Görünüm): tüm pencerenin yakınlaştırması, 50
  ile 300 arası. Anahtar:
  [`ui.zoom_percent`](desktop-toml.md#menü-çubuğu-ve-yakınlaştırma).
- **Yazı tipleri** (Ayarlar > Görünüm): arayüz, Log, kenar çubuğu, ayrıntılar ve
  kod bölümlerinin her biri için bir aile, bir boyut ve bir kalınlık.
  Anahtarlar: [`ui.font_<area>_*`](desktop-toml.md#yazı-tipleri).
- **Çince, Japonca ve Korece metin**: bu üç dilde pencere, karakterleri ve
  noktalama işaretlerini doğru bölgeye ait tek bir yazı tipiyle çizer: sistemin
  alışılmış yazı tiplerinden yüklü olan ilki (Çince için örneğin Microsoft
  YaHei, PingFang SC veya Noto Sans CJK SC). **Yazı tipleri** altında
  seçtiğiniz yazı tipi her zaman önce gelir. GitPoulpi bu dillerin her biri
  için, dili iyi gösterdiği bilinen bir yazı tipi de önerir:
  `raw.githubusercontent.com` adresinden Noto Sans SC (8 MB), Noto Sans JP (5
  MB) veya Noto Sans KR (5 MB) (Noto CJK projesi, SIL Open Font License).
  İsteğe bağlıdır. Log'un üzerindeki bir şerit bunu bir kez, uygun bir yazı
  tipi yüklü değilse tavsiye olarak önerir; tıklamanız olmadan hiçbir şey
  indirilmez ve **Hayır, teşekkürler** yanıtı hatırlanır. **Ayrıntılar...** tam
  açıklamayı Ayarlar'da açar. İndirildikten sonra sistemin yazı tiplerinden
  önce gelir. Yalnızca GitPoulpi kullanır: sisteme yüklenmez. Windows ve
  macOS'ta arayüzün Latin harflerini de çizer, kod ise sistemin yazı tiplerini
  kullanmayı sürdürür. **Ayarlar > Görünüm > Yazı tipleri** ve komut paletinin
  `Yazı Tipleri:` satırları yazı tipini daha sonra indirmeyi veya kaldırmayı
  sağlar. Dosya kullanılmadan önce doğrulanır ve lisansıyla birlikte
  `~/.local/share/gitpoulpi/fonts` (Linux), `%APPDATA%\GitPoulpi\data\fonts`
  (Windows) veya `~/Library/Application Support/GitPoulpi/fonts` (macOS)
  klasöründe tutulur. Ağı olmayan bir bilgisayarda, [Noto CJK 2.004
  sürümündeki](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF)
  aynı dosyayı kendi adıyla (`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf`
  veya `NotoSansKR-Regular.otf`) oraya koyun ve pencereyi yeniden başlatın.
- **Satır aralığı** ve **Grafik dairelerinin boyutu** (Ayarlar > Log ve
  grafik): iki Log satırı arasındaki boşluk ve grafik dairelerinin boyutu.
  Anahtarlar:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#log-görünümü).
- **Merge Commit görünümü** (Ayarlar > Log ve grafik): grafiğin bir merge
  commit'i nasıl çizdiği: Halkalı nokta (çevresinde halka olan küçük bir
  nokta), Dolu nokta (varsayılan, hattının rengiyle dolu, küçük dairelerden
  biraz büyük bir nokta) veya Avatar (diğer commit'ler gibi yazarın resmi,
  yalnızca **Yazar avatarları** graph veya grafik ve yazar olarak ayarlıysa; değilse dolu nokta).
  Diğer commit'ler bu ayara uymaz: yazar resmini gösterip göstermeyeceklerine
  yalnızca **Yazar avatarları** karar verir. Anahtar:
  [`ui.log_node_style`](desktop-toml.md#log-görünümü).
- **Commit görünümü** (Ayarlar > Log ve grafik): grafiğin avatarı olmayan bir
  commit'i nasıl çizdiği; yani **Yazar avatarları** ne graph ne de grafik ve
  yazar olarak ayarlıyken merge commit'ler dışındaki tüm commit'ler: Halka
  (varsayılan, içi boş küçük bir halka), Dolu nokta (hattının rengiyle dolu,
  halka kadar geniş küçük bir nokta) veya Halkalı nokta (çevresinde halka olan
  küçük bir nokta). **Yazar avatarları** graph veya grafik ve yazar olarak
  ayarlıysa commit'ler bunun yerine yazarın resmini gösterir; merge commit'ler
  **Merge Commit görünümü** ayarına uyar. Anahtar:
  [`ui.log_commit_style`](desktop-toml.md#log-görünümü).

![Masaüstü penceresinde Ayarlar > Görünüm, Menü çubuğu ve Yakınlaştırma (%) satırlarıyla](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/tr/desktop-settings.png)

Pencere, sürükleyerek ayarladıklarınızı da `desktop.toml` dosyasının `[ui]`
tablosunda hatırlar: [pencere boyutu ve konumu, ekranı kaplayıp kaplamadığı,
Refs kenar çubuğunun ve sağ panelin gösterilip gösterilmediği ve
genişlikleri](desktop-toml.md#pencere-ve-paneller),
[Log sütun genişlikleri ve bir diff'in yanındaki commit sütunu](desktop-toml.md#log-sütunları-ve-commit-sütunu).
Log sütun genişlikleri [depo başına](desktop-toml.md#repospath) da tutulabilir.
Dosyadaki aralık dışı bir değer aralığına geri çekilir. Her anahtar,
varsayılanı ve aralığı: [`desktop.toml` başvurusu](desktop-toml.md).

### Masaüstü penceresinin göstermediği ayarlar

Bu ayarlar yalnızca terminalin doğası gereği vardır, bu yüzden masaüstü
Ayarlar'ı onları dışarıda bırakır (`crates/gitpoulpi-app/src/settings/rows.rs`
içindeki `offered_to()`; `crates/gitpoulpi-app/src/surface.rs` içindeki
`TERMINAL_ONLY_SETTINGS` ile `KEY_HOME`'un yalnızca `tui.toml`'a ait
anahtarlarından). [Ayarlar](settings.md) her birini *(yalnızca terminal
arayüzü)* olarak işaretler.

| Sayfa | Ayarlar |
|---|---|
| Başlatıcı | Kısayollar için terminal, Çift tıklamada bu terminalde yeniden aç |
| Ajanlar ve MCP | Ajanlar için pencere aç, Başlatma komutu (custom) |
| Görünüm | Metin imleci, Renk derinliği |
| Log ve grafik | Grafik çizici, Görüntü protokolü, Sütun yeniden boyutlandırma |
| Diff ve düzenleyici | Blame açıklama genişliği, Merge düzenleyici: yan yana (sütun) |
| Şurada aç | Etkin sekmenin klasörünü izle |
| Görseller | Görsel protokolü yokken |
| Klavye ve fare | Kitty klavye protokolü, Fare açık, Tekerlek başına satır |

**Sütun yeniden boyutlandırma** yalnızca bir sütun sınırının nasıl tutulacağını
seçer. Masaüstü penceresi de Log, Radar ve commit sütununun sütunlarını
sürükleyerek yeniden boyutlandırır, her zaman **Çizgi** tutamacıyla.

**Klavye ve fare** sayfasının **Genel** sekmesindeki her satır bir terminal
ayarı olduğundan, masaüstü penceresi bu sekmeyi listelemez: sayfa doğrudan
**Tuş atamaları** ile açılır. Hiç satırı olmayan her Ayarlar sekmesi için de
aynısı geçerlidir.

## Terminal arayüzünde kalanlar

Birkaç komut yalnızca bir terminalde anlamlıdır ve masaüstü penceresinde,
menülerinde ve paletinde yoktur:

- **Bir paneli yana kaydırmak** (Refs kenar çubuğunda, commit ayrıntılarında,
  değişen dosyalarda ve çalışma değişikliklerinde `Alt+Left` / `Alt+Right` ile
  **Görünüm: Paneli Sola/Sağa Kaydır**): masaüstü panelleri uzun adları üç
  noktayla kısaltır ve bunun yerine ayırıcıları sürüklenerek boyutlandırılır.
- **Sekme: Çık ve cd Yap** ve **Etkin sekmenin klasörünü izle**: GitPoulpi
  kapandığında kabuğunuzu deponun klasöründe bırakırlar, oysa bir masaüstü
  penceresinin etrafında kabuk yoktur. Bkz.
  [Etkin sekmenin klasörünü izlemek](following-the-tab-folder.md).
- Yukarıda listelenen terminal ayarları (renk derinliği, klavye protokolü, fare
  raporlama, görsel protokolleri ve görseller için metin yedeği, metin imleci
  şekli, başlatıcının açtığı terminal).

Tek tek satırları stage'lemekten geçmişi yeniden yazma ekranına, merge
düzenleyiciye, incelemelere, Radar'a ve YZ yardımına kadar geri kalan her şey
ikisinde de vardır.

Bunun yerine eylem öneren bir ret ([Ret yerine önerilen
eylemler](log-and-history.md#ret-yerine-önerilen-eylemler) bölümüne bakın),
menüsünü terminal arayüzünde olduğu gibi **Push** düğmesinde açar. *Burada bir
dal oluştur...* ve *Başka bir ad seç...* adı küçük bir iletişim kutusunda sorar.

![Stage edilmemiş bir dosyanın diff'i, Hunk'ı Stage'le ve Hunk'ı At düğmeleriyle](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/tr/desktop-diff.png)

## Farklı olan hareketler

[Fare ve hareketler](mouse-and-gestures.md) sayfasındaki fare kuralları şu
farklarla geçerlidir:

- **Ayarlar'daki açılır listeler tek tıklamayla seçer**: bir girdiye tıklamak
  onu seçer ve listeyi kapatır; arama alanı olan açılır listelerde de böyledir.
- **İmleç her zaman şekil değiştirir**: terminal desteği gerekmez (terminal
  arayüzünün imleç şekilleri terminale bağlıdır, bkz.
  [Fare imleci şekli](mouse-and-gestures.md#fare-imleci-şekli)).
- **Kopyalama doğrudan sistem panosuna gider**; terminalin pano dizisi (OSC 52)
  ve onun SSH üzerindeki sınırları geçerli değildir.
- **Uzun adlar kaydırılmaz, kısaltılır**: terminal arayüzünün bir paneli yana
  kaydırdığı yerde daha fazlasını görmek için panelin ayırıcısını sürükleyin.
- **Yazma, sistemin metin girişinden geçer**, bu yüzden ölü tuşlar ve giriş
  yöntemi bileşimi düzenleyicide çalışır.
- **`Alt` ve `F10`** gizliyken menü çubuğunu gösterir. `Alt` tuşuna kısa bir
  basış klavyeyi çubuğa verir: oklar üzerinde gezinir, `Down` veya `Enter` bir
  menü açar, `Esc` ya da başka bir yere tıklamak onu yeniden gizler. Menü çubuğu
  Asla olarak ayarlıysa hiçbir şey yapmazlar.

## Geliştiriciler

Masaüstü penceresinin nasıl derlendiği, çalıştırıldığı ve test edildiği
[`desktop/README.md`](../../../desktop/README.md) dosyasındadır; tasarım kararı
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md)'dir.
