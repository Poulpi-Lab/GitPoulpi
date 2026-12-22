[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · [한국어](../ko/desktop-toml.md) · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · **Türkçe** · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# `desktop.toml` başvurusu

`desktop.toml` dosyasının her anahtarı, varsayılan değeri ve ne yaptığı: [GitPoulpi Desktop](desktop.md) arayüzünün ayarları. Dosyanın nerede olduğu ve bir değerin nasıl seçildiği: [Yapılandırma başvurusu](config-reference.md). Ortak ayarlar [`config.toml`](config-toml.md) dosyasındadır; terminal arayüzü arayüz ayarlarının kendi kopyasını [`tui.toml`](tui-toml.md) dosyasında tutar.

Bu dosyayı yalnızca masaüstü penceresi yazar. Dosya yoksa pencere yerleşik varsayılanlarla açılır: dosya hiçbir zaman `tui.toml` dosyasından kopyalanmaz. CLI'da anahtarlar `desktop.ui.<anahtar>` biçimindedir (`gitpoulpi config set desktop.ui.theme nord`), `gitpoulpi config path` dosyayı `desktop_file` olarak gösterir ve `GITPOULPI_DESKTOP_UI_<ANAHTAR>` değişkeni bir anahtarı tek bir çalıştırma için geçersiz kılar. Dışarıdan yapılan bir değişiklik (bir metin düzenleyici, CLI) bir saniye içinde uygulanır.

Tablolarda **Yeniden başlatma**, değerin başlangıçta okunduğu anlamına gelir; geri kalan
her şey hemen uygulanır (ya da bir sonraki yenilemede, bir sonraki fetch'te ya da
Ayarlar kapandığında).

## `desktop.toml` içinde `[ui]`

Bu anahtarların adları, değerleri ve anlamları `tui.toml` dosyasındakilerle aynıdır; varsayılanları da `ui.avatars` dışında aynıdır. Her arayüz kendi değerini tutar.

**Log ve grafik**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.theme` | `"system"` | Renk teması: yerleşik bir slug (`gitpoulpi theme list` hepsini listeler), `<config>/themes/` içindeki bir dosyanın slug'ı ya da `system` (sistemin görünümüne göre GitPoulpi Dark veya Light, anında izlenir). Terminal arayüzünün **Terminal (16 colors)** teması (`terminal`) sunulmaz: onu belirten bir dosya `system` alır. Bkz. [Temalar](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Şerit paleti: `theme` (temayı izle) ya da herhangi bir şerit paleti adı. |
| `ui.graph_lane_background` | `"off"` | `off` ya da `row_tint` (grafiğin arkasında şerit renginin soluk bir bandı, ayrıca kenarında bir çubuk). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (yalnızca `row_tint` ile). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` ve `right` bir sütun çizer. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: düğmelerin araç çubuğu boyunca nerede durduğu. |
| `ui.toolbar_pr_pinned` | `true` | Pull request düğmesi araç çubuğunun en ucuna sabitlenir; `false` onu diğer düğmelerle birlikte akıtır. |
| `ui.statusbar_position` | `"bottom"` | `top` (depo sekmelerinin üstünde) ya da `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` ya da `left` (sol kenarda bir sütun). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: taşıdığınız ya da boyutunu değiştirdiğiniz bir iletişim kutusu yerini GitPoulpi kapanana kadar (varsayılan) ya da bir sonraki açılış için diskte korur, veya hiç korumaz. |
| `ui.graph_show_stashes` | `true` | Log'da her stash için bir satır. |
| `ui.ref_connector` | `true` | Bir ref etiketinden commit'ine ince bir çizgi. |
| `ui.ref_tree` | `true` | Refs kenar çubuğunda dalları ve tag'leri `/` ile klasörlere gruplar. |
| `ui.tree_folders_first` | `true` | Dosya panellerinin ağaç görünümünde bir klasör alt klasörlerini dosyalarından önce listeler; `false` düz yol sırasını korur. |
| `ui.graph_ghost_ref` | `true` | İşaretçinin altındaki commit'in kendi ref'i yoksa, Log'un Ref sütunu bu commit'in ait olduğu dalı soluk bir etiketle gösterir. |
| `ui.reveal_on_ref_click` | `true` | Refs panelindeki bir ref'e tek tıklama Log'u onun commit'ine kaydırır ve satırı yanıp söndürür; seçim yerinden oynamaz. |
| `ui.log_wip_counts_in_message` | `true` | Değişiklikler sütunu gizliyken WIP mesajında WIP değişiklik sayaçları. |
| `ui.log_columns_layout` | `"fit"` | `fit`: her görünür sütun panele sığar ve yalnızca `message` esner. `scroll`: sütunlar genişliklerini korur ve tablo panelden genişse yana kayar. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | boş | Gösterilen Log sütunları (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) ve sıraları; bir sütunu gizlediğinizde ya da sürüklediğinizde yazılır. `message` gizlenemez. Genişlikleri [`ui.column_widths_px`](#log-sütunları-ve-commit-sütunu) içindedir. |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | boş | Bir diff'in yanındaki [commit sütununun](interface-tour.md#commit-sütunu) parçaları, Log'unkilerden ayrı: ada göre gösterilen parçalar (boşsa şeritler, mesaj, yazar ve tarih) ve sıraları. `message` gizlenemez. Genişlikleri [`ui.commit_column_widths_px`](#log-sütunları-ve-commit-sütunu) içindedir. |
| `ui.sidebar_sections_hidden` | boş | Sol panelde gizlediğiniz bölümler (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). Kendi seçimi olmayan bir deponun varsayılanı. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository` (her depo kendi seçimini tutar) ya da `global` (her depo `ui.sidebar_sections_hidden` değerini gösterir). |
| `ui.language` | `"auto"` | Arayüz dili: `auto` (sistem dili, yoksa İngilizce), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Canlı.** `GITPOULPI_LANG` ve `--lang` önceliklidir. |
| `ui.translate_git_terms` | `false` | `true`: İngilizce sözcükler yerine seçilen dilin git sözcükleri. **Canlı.** |
| `ui.git_terms_english` | `false` | Yalnızca ja, ko ve zh-CN: transkripsiyonları yerine İngilizce git sözcükleri. `ui.translate_git_terms` `true` iken etkisi yoktur. **Canlı.** |

**Avatarlar** (açmak, yazar e-postalarının SHA-256 hash'ini Gravatar'a gönderir ve bağlı
GitHub/GitLab hesabınıza sorar)

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph` (grafikteki commit dairesinde; `ui.log_node_style = "avatar"` ile merge commit'lerde de), `author` (Yazar sütununda), `both` (ikisi de: commit dairesi ve Yazar sütunu), `off`. Masaüstünün varsayılanı `graph`, terminal arayüzününki `off`. Eski `ui.show_avatars` (`true`), `ui.avatars` yokken `author` olarak okunur. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (yerelde üretilir) ya da `initials`. |
| `ui.author_tooltip_avatar` | `false` | Bir Log satırındaki yazarın ipucu, ad ve adresin yanında yazarın avatarını gösterir. Kapalıyken yalnızca ad ve adres. Ayarlar > Görünüm > **Yazar ipucunda avatarı göster**. |

**Diff ve düzenleyici görünümü**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ya da `split`. |
| `ui.diff_hunks_only` | `true` | `false` tüm dosyayı değişiklikler yerindeyken gösterir. |
| `ui.diff_whitespace_glyphs` | `false` | WS: bir boşluğu `·`, bir sekme karakterini `→` ve satır sonunu `¬` olarak, soluk bir renkte çizer. Kopyalama her zaman gerçek metni verir. |
| `ui.diff_ignore_whitespace` | `false` | Boşlukları yok say (diff çubuğunun `...` menüsü, `Shift+S`): yalnızca boşlukta farklılaşan değişiklikler değişmemiş satırlar olarak gösterilir. Eski `ui.diff_show_whitespace`, değeri `false` ise bu anahtar yokken burada `true` olarak okunur; eski anahtar asla yeniden yazılmaz ve simgeleri asla açmaz. |
| `ui.diff_word_wrap` | `false` | Uzun diff satırlarını kaydır. |
| `ui.diff_intraline` | `true` | Değişen bir satırın değişen sözcüklerini daha güçlü bir arka planla boya. |
| `ui.minimap` | `false` | Diff'in ve düzenleyicinin kaydırma çubuğunun yanında bir mini harita. |
| `ui.input_color` | `"theme"` | Metin alanlarının arka planı: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` rengi, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | YZ commit composer'ı her önerinin dosyalarıyla `expanded` ya da `collapsed` olarak açılır. |
| `ui.blame_side` | `"right"` | Blame görünümünde açıklama sütununun hangi tarafta durduğu: `right` ya da `left`. |
| `ui.pr_terminology` | `"auto"` | `auto` (GitHub'da pull request, GitLab'da merge request), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Checkout edilmiş dalın en son isteği kapatıldığında ya da birleştirildiğinde araç çubuğundaki chip'ini gizler; bunun yerine soluk "+ PR" chip'i görünür. |

Bir diff içinde değiştirdiğiniz diff anahtarları burada hemen kaydedilir.

**Tarihler**: `ui.date_format` (`"YYYY-MM-DD"`, Blame / Dosya geçmişi tarih sütunu),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, Log'un Tarih sütunu) ve
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, commit ayrıntıları). Belirteçler
[`tui.toml`](tui-toml.md#tuitoml-içinde-ui) ile aynıdır. `ui.date_locale` (`"system"`,
varsayılan, ya da `"english"`) dil ne olursa olsun ay ve gün adlarını İngilizce tutar.

**Ajanlar ve pencereler**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Pencere ajanlardan `ui show` / `ui propose` kabul eder. Bkz. [MCP ve ajanlar](mcp-and-agents.md#kullanıcıya-bir-şeyler-göstermek). |
| `ui.reuse_window` | `true` | **Açık pencereyi yeniden kullan** (Ayarlar > Başlatıcı). Masaüstü sürümünün pencerelerinden biri açıkken onu yeniden başlatmak, klasörü o pencerenin bir sekmesi olarak açar ve o pencereyi öne getirir. Kapalı: her başlatma yeni bir pencere açar. `gitpoulpi-desktop --add` her zaman açık pencereyi kullanır. |

**Görseller**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.image_view` | `true` | Görsel olan bir ikili dosyayı Diff görünümünde ve Dosya görünümünde görsel olarak göster. |
| `ui.image_view_max_mib` | `32` | Bundan büyük görseller (MiB, 1 ile 1024 arası) çözülmez; yerine bir bilgi kartı görünür. |
| `ui.image_view_max_unit` | `"auto"` | Ayarlar'ın sınırı gösterdiği birim: `mib`, `gib` ya da `auto`. Yalnızca görüntüleme. |
| `ui.image_view_pixelated_from` | `"2x"` | Büyütmenin yumuşatma yerine kare pikseller göstermeye başladığı yakınlaştırma: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Önceki ve sonraki paneller aynı yakınlaştırmayı ve kaydırma konumunu paylaşır. |

**Korunur ama masaüstü penceresi okumaz**: `ui.graph_colorization` (yüklenirken kabul
edilir, onu hiçbir şey okumaz) ve `ui.tab_dir_follow` (sekmenin klasörünü izlemek
GitPoulpi'nin çevresinde bir kabuk gerektirir, masaüstü penceresinde ise bu yoktur).

## Yalnızca masaüstüne özgü anahtarlar

Bu `[ui]` anahtarları yalnızca `desktop.toml` dosyasında vardır. Boyutlar ve konumlar
mantıksal piksel cinsindendir (yakınlaştırmayla ölçeklenir). Dosyada aralık dışında
kalan bir değer okunurken aralığına çekilir; `gitpoulpi config set desktop.ui.<anahtar>`
ise onu reddeder.

### Menü çubuğu ve yakınlaştırma

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `always`: her zaman görünür. `auto`: menü çubuğu `Alt` ya da `F10` tuşuna basılana kadar gizlidir (`Alt` tuşuna kısa bir basış onu klavye üzerindeyken gösterir). `never`: hiç gösterilmez, `Alt` ve `F10` hiçbir şey yapmaz, komut paleti yine her komuta ulaşır. Ayarlar > Görünüm > **Menü çubuğu**. |
| `ui.zoom_percent` | `100` | Tüm pencerenin yakınlaştırması (arayüz ölçeği ve yazı tipi boyutu), 50 ile 300 arası. `Ctrl+Plus`, `Ctrl+Minus` ve `Ctrl+0` değiştirir. Ayarlar > Görünüm > **Yakınlaştırma (%)**. |

### Yazı tipleri

Pencerenin beş bölümünün kendi yazı tipi vardır, her birinin üç anahtarı olur:
`ui.font_<area>_family`, `ui.font_<area>_size` ve `ui.font_<area>_weight`;
`<area>` aşağıdaki sözcüklerden biridir. Ayarlar > Görünüm altında, **Yazı
tipleri** bölümündedirler ve hemen uygulanırlar. Eksik bir anahtar varsayılan
değerdir. Okunamayan bir değer (beş sözcükten biri olmayan bir kalınlık, sayı
olmayan veya aralığının dışındaki bir boyut, boş ya da birden çok satıra yayılan
bir aile) de dosyanın geri kalanına dokunmadan varsayılan değer olur;
`gitpoulpi config set` ise onu reddeder. Bu bilgisayarda yüklü olmayan bir aile
yerleşik yazı tipiyle çizilir.

| Bölüm | Neyi kapsar | Varsayılan boyut | Boyutlar |
|---|---|---|---|
| `ui` | Araç çubuğu, menüler, sekmeler, iletişim kutuları, Ayarlar ve durum satırı: pencerenin temel metni; daha küçük etiketlerin boyutu buna göre belirlenir | `16` | 12 ile 22 arası |
| `log` | Log satırları (Mesaj, Yazar, Tarih, SHA) ve sütun başlıkları | `13` | 10 ile 18 arası |
| `sidebar` | Refs paneli ve sağ panelin listeleri (temel metinleri) | `16` | 12 ile 22 arası |
| `details` | Seçili commit'in ayrıntıları ve mesajı (mesajın metni) | `13` | 10 ile 20 arası |
| `code` | Diff'ler, dosya görünümleri, düzenleyici ve birleştirme düzenleyicisi (eş aralıklı; satırlar metinle büyür) | `12` | 9 ile 24 arası |

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | Bu bilgisayarda yüklü bir yazı tipi ailesi; boş, yerleşik yazı tipidir (Adwaita Sans, `code` için JetBrains Mono). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | yukarıya bakın | %100 yakınlaştırmada mantıksal piksel cinsinden boyut (yakınlaştırma onu ölçekler). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold` veya `bold`. Bir nedenle kalın olan metin (bir başlık, etkin dal) kalın kalır. |

### Log görünümü

Ayarlar > Log ve grafik altında; hemen uygulanırlar. Okunamayan bir değer
varsayılan değerdir.

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | İki Log satırı arasındaki boşluk: `compact` (22 px satırlar), `comfortable` (4 px fazla) veya `spacious` (8 px fazla). Metin, grafiğin şeritleri ve daireleri ve ref bağlayıcıları ortada kalır. Ayarlar > Log ve grafik > **Satır aralığı**. |
| `ui.log_node_size` | `"normal"` | Grafik dairelerinin ve içlerindeki avatarların boyutu: `small`, `normal` veya `large`. Bir daire satırını asla aşmaz: büyük bir daire tam boyutuna daha geniş bir aralıkla ulaşır. Ayarlar > Log ve grafik > **Grafik dairelerinin boyutu**. |
| `ui.log_node_style` | `"dot"` | Grafiğin bir merge commit'i nasıl çizdiği: `ringed` (çevresinde halka olan küçük bir nokta), `dot` (hattının rengiyle dolu, küçük dairelerden biraz büyük bir nokta) veya `avatar` (diğer commit'ler gibi yazarın resmi, yalnızca `ui.avatars` `graph` veya `both` iken; değilse `dot`). Diğer commit'ler bu ayara uymaz: resim gösterip göstermeyeceklerine yalnızca `ui.avatars` karar verir. Önceki değerler hâlâ okunur: `dots` ve `large_dots` `dot` olarak, `avatars` `avatar` olarak. Ayarlar > Log ve grafik > **Merge Commit görünümü**. |
| `ui.log_commit_style` | `"ring"` | Grafiğin avatarı olmayan bir commit'i nasıl çizdiği; yani `ui.avatars` ne `graph` ne de `both` iken merge commit'ler dışındaki tüm commit'ler: `ring` (içi boş küçük bir halka), `dot` (hattının rengiyle dolu, halka kadar geniş küçük bir nokta) veya `ringed` (çevresinde halka olan küçük bir nokta). `ui.avatars = "graph"` veya `"both"` ile commit'ler bunun yerine yazarın resmini gösterir; merge commit'ler `ui.log_node_style` ayarına uyar. Ayarlar > Log ve grafik > **Commit görünümü**. |

### Pencere ve paneller

Pencereyi taşıdığınızda, boyutlandırdığınızda, büyüttüğünüzde ya da bir ayırıcıyı sürüklediğinizde yazılır.

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | Pencere boyutu, 900 x 560 ile 16000 x 16000 arası. **Yeniden başlatma.** |
| `ui.window_x`, `ui.window_y` | yok | Pencerenin sol üst köşesi, -32000 ile 32000 arası. Yoksa pencereyi pencere yöneticisi yerleştirir. **Yeniden başlatma.** |
| `ui.window_maximized` | `false` | Pencere büyütülmüş olarak açılır. **Yeniden başlatma.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Refs kenar çubuğunun ve sağ panelin gösterilip gösterilmediği. |
| `ui.left_pane_width` | `260` | Refs kenar çubuğunun genişliği, 180 ile 520 arası. |
| `ui.right_pane_width` | `380` | Sağ panelin genişliği, 280 ile 760 arası. |

### Log sütunları ve commit sütunu

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Log'un Ref sütunu, 64 ile 420 arası. |
| `ui.column_widths_px.graph_w` | `180` | Grafik sütunu, 48 ile 700 arası. |
| `ui.column_widths_px.author_w` | `130` | Yazar sütunu, 72 ile 400 arası. |
| `ui.column_widths_px.date_w` | `132` | Tarih sütunu, 124 ile 240 arası. |
| `ui.column_widths_px.sha_w` | `72` | SHA sütunu, 72 ile 160 arası. |
| `ui.column_widths_px.message_w` | yok | Log'un `scroll` yerleşimindeki Mesaj sütunu, 80 ile 4000 arası, orada sürüklendikten veya sığdırıldıktan sonra; yoksa diğerlerinin bıraktığı yeri alır. `fit` yerleşimi onu yok sayar. |
| `ui.commit_column` | `"auto"` | Bir diff, dosya ya da blame görünümünün yanındaki commit sütunu: `auto` (pencere yeterince genişse gösterilir), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | Hangi listeyi gösterdiği: `file` (açık dosyanın commit'leri) ya da `all` (tüm commit'ler, grafikle). |
| `ui.commit_column_widths_px` | boş | Commit sütunu parçalarının sürüklenmiş genişlikleri, ada göre (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`), 24 ile 800 arası; yazılmayan bir parça otomatiktir, bilinmeyen bir ad atılır. |

Mesaj sütunu diğerlerinin bıraktığı yeri alır; `scroll` yerleşiminde bir boyut
aldıktan sonra bu geçerli değildir. `ui.column_widths_px`, kendi genişlikleri
olmayan bir deponun genişliklerini tutar (aşağıya bakın).

## `[repos."<path>"]`

Pencerenin her depo için deponun yolu altında hatırladıkları: `column_widths_px`
([`ui.column_widths_px`](#log-sütunları-ve-commit-sütunu) ile aynı beş anahtar, aynı
sınırlarla), yani deponun kendi Log sütun genişlikleri. Bunlar yoksa depo
`ui.column_widths_px` değerini kullanır. `gitpoulpi config get|set` ile erişilemez.

## `[keybindings]`

Masaüstü penceresinin kendi kısayolları; Ayarlar > Klavye ve fare (**Tuş atamaları**
sekmesi) bunları düzenler. Sözdizimi ve kurallar `tui.toml` ile aynıdır:
`[keybindings.<context>] <action> = "<chord>"`, alternatifler için bir liste, atamayı
kaldırmak için `[]`; bir satırı silmek varsayılanları geri getirir.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

Bağlamlar, eylem kimlikleri, varsayılanlar ve çakışmalar: [Klavye kısayolları](keybindings.md#yeniden-atama).
