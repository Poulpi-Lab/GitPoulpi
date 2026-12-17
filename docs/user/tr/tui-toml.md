[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · [한국어](../ko/tui-toml.md) · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · **Türkçe** · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# `tui.toml` başvurusu

`tui.toml` dosyasının her anahtarı, varsayılan değeri ve ne yaptığı: terminal arayüzünün ayarları. Dosyanın nerede olduğu, nasıl oluştuğu ve bir değerin nasıl seçildiği: [Yapılandırma başvurusu](config-reference.md). Ortak ayarlar [`config.toml`](config-toml.md) dosyasındadır.

Tablolarda **Yeniden başlatma**, değerin başlangıçta okunduğu anlamına gelir; geri kalan
her şey hemen uygulanır (ya da bir sonraki yenilemede, bir sonraki fetch'te ya da
Ayarlar kapandığında).

## `tui.toml` içinde `[ui]`

**Log ve grafik**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto` (terminalin çizebildiği yerde bir resim, başka yerde karakterler), `image`, `text`. **Yeniden başlatma.** |
| `ui.image_protocol` | `"auto"` | Resimlerin (grafik, avatarlar) terminale nasıl ulaştığı: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = kitty, Ghostty, iTerm2 3.7.7 veya daha yenisi ve `kitty_graphics = true` olan bir herdr'de Kitty protokolü; WezTerm ve Rio'da (saydamlık harmanlanır), daha eski iTerm2'de ve mintty'de (opak arka plan) iTerm2 protokolü; Windows Terminal, foot, Tabby, Konsole, mlterm'de, arkasındaki terminal sixel kabul ediyorsa tmux'ta ve başlangıç yanıtları sixel'i bildiren her terminalde (`-ti vt340` ile başlatılan bir xterm, görselleri açık bir VS Code terminali) sixel (grafik sütunu ve avatarlar); zellij, screen ve bilinmeyen terminallerde karakterler. tmux'ta kitty resimleri için burada `kitty` ve `allow-passthrough on` gerekir ([Çoklayıcılar](multiplexers.md)). Terminalin sözde konsolunun resimleri düşürdüğü veya yanlış yere koyduğu yerlerde (Windows'ta WezTerm 20240203, Rio ve mintty) `ui.graph_renderer = "text"` kullanın ([Terminal seçmek](terminals.md#windows)). **Yeniden başlatma.** |
| `ui.theme` | `"system"` | Renk teması: yerleşik bir slug (`gitpoulpi theme list` hepsini listeler), `<config>/themes/` içindeki bir dosyanın slug'ı ya da `system` (terminalin açık ya da koyu arka planını izler, başlangıçta algılanır; eski `default` değeri aynı anlama gelir). `config set` bilinmeyen adları reddeder. Bkz. [Temalar](themes.md). |
| `ui.graph_color_theme` | `"theme"` | Şerit paleti: `theme` (temayı izle) ya da herhangi bir şerit paleti adı: `gitpoulpi`, `light`, `material`, `serie` ve diğer temaların paletleri. |
| `ui.graph_lane_background` | `"off"` | `off` ya da `row_tint` (grafiğin arkasında şerit renginin soluk bir bandı, ayrıca kenarında bir çubuk). **Uygulama: Grafik Satır Tonunu Aç/Kapat** (`Ctrl+N Shift+Y`) bunu çevirir; **Uygulama: Grafik Renk Temasını Değiştir...** (`Ctrl+N Shift+T`) `ui.graph_color_theme` değerini seçer. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle` (yalnızca `row_tint` ile). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left` ve `right` bir sütun çizer; 80 sütundan dar bir pencere `bottom`'a döner. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: taşıdığınız ya da yeniden boyutlandırdığınız bir pencerenin (başlık çubuğunu veya kenarlarını sürükleyin, ya da `Ctrl+N m`) yerini koruyup korumayacağı. Tüm pencereler için tek ayar (her pencere bunun altında kendi konumunu ve boyutunu korur): GitPoulpi kapanana kadar (varsayılan), sonraki açılış için diskte (her pencere veri klasöründeki tek `dialog_geometry.txt` dosyasında) ya da hiç (her pencere varsayılan yerinde ve boyutunda açılır). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: düğmelerin araç çubuğu boyunca yeri (satırda sol, orta, sağ; sütunda üst, orta, alt). |
| `ui.toolbar_pr_pinned` | `true` | Pull request düğmesi araç çubuğunun en ucuna sabitlenir; `false` onu diğer düğmelerle birlikte akıtır. |
| `ui.statusbar_position` | `"bottom"` | `top` (depo sekmelerinin üstü) veya `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` (pencerenin son satırı, durum çubuğunun altı) veya `left` (sol kenarda bir sütun; 80 sütunun altında üstte kalır). |
| `ui.graph_show_stashes` | `true` | Log'da her stash için bir satır. |
| `ui.ref_connector` | `true` | Bir ref hapından commit'ine ince bir çizgi. |
| `ui.column_resize` | `"line"` | Log'da, Radar'da ve diff, dosya ve blame görünümlerinin commit sütununda bir sütun sınırının nasıl tutulduğu. `line`: her sınır bir hücrelik boşluktur ve başlıkta küçük bir işaret taşır; imleç sınırın üzerindeyken (başlıkta ya da tablonun herhangi bir yerinde) tüm yükseklik boyunca ince bir vurgu çizgisi çizilir ve boyunca herhangi bir yerden sürüklemek yeniden boyutlandırır. `header`: boşluk ve işaret yok; sınırdan sonraki başlık hücresinin ilk karakteri aydınlanır ve oradan sürüklemek yeniden boyutlandırır (yalnızca başlık). Klavye boyutlandırma tuşları ve palet satırları iki kipte de aynıdır. |
| `ui.ref_tree` | `true` | Refs kenar çubuğunda dalları ve tag'leri `/` ile klasörlere gruplar (`y` açıp kapatır). |
| `ui.tree_folders_first` | `true` | Dosya bölmelerinin ağaç görünümünde (Değişiklikler, ayrıntılar, karşılaştırma) bir klasör önce alt klasörlerini, sonra dosyalarını listeler; `false` düz yol sırasını korur. Düz liste değişmez (Ayarlar > Log ve grafik). |
| `ui.graph_ghost_ref` | `true` | Log'un Ref sütunu, kendi ref'i olmayan ve üzerine gelinen bir commit için, sütunda yer varsa, ait olduğu dalın (yoksa uzak dalın) adını taşıyan soluk bir hap gösterir; asla bir tag değil. Silinmiş bir dal, onu merge eden merge commit'inin konusundan çıkarılır ve üstü çizili olarak çizilir. Hapın üzerine gelmek türünü gösterir. |
| `ui.reveal_on_ref_click` | `true` | Refs panelinde bir ref'e (dal, tag, uzak dal, stash) tek tıklamak Log'u commit'ine kaydırır ve satırı vurgular; commit seçimi yerinden oynamaz. |
| `ui.log_wip_counts_in_message` | `true` | Değişiklikler sütunu gizliyken WIP mesajında WIP değişiklik sayıları. |
| `ui.log_columns_layout` | `"fit"` | Log'un sütunlarını nasıl yerleştirdiği. `fit`: görünen her sütun bölmeye tam sığar ve yalnızca `message` esner; bölme darsa bütün sütunlar yer açar. `scroll`: sütunlar genişliğini korur (`message` de), hiçbiri çekilmez ve tablo bölmeden genişse yana kayar. |
| `ui.log_column_widths_scroll` | boş | Eski: Log'un sütun genişlikleri artık depoya özeldir, deponun `repo-state.toml` dosyasındadır (`[log_columns]`, `fit` ve `scroll` eşlemeleri, ad -> hücre; `scroll` `message` içerebilir, `fit` asla içermez). Kayıtlı hiçbir şeyi olmayan bir depo, varsa eski `ui.log_column_widths` / `ui.log_column_widths_scroll` değerlerini kullanır, yoksa ilk açılışta içeriğine göre sığdırılır. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | boş | Gösterilen Log sütunları (`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`) ve sıraları; bir sütunu gizlediğinizde veya sürüklediğinizde yazılır; tüm depolar için ortaktır. `message` gizlenemez. `ui.log_column_widths` eskidir (yukarıya bakın). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | boş | Bir diff'in yanındaki [commit sütununun](interface-tour.md#commit-sütunu) bölümleri, Log'unkilerden ayrı olarak: gösterilen bölümler adlarıyla (`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`; boş, şeritler, mesaj, yazar ve tarih demektir), soldan sağa sıraları aynı adlarla (boş, az önce sayılan sıra demektir; listede olmayan ad o sırayla sona eklenir) ve bölüm başına sürüklenen genişlikler hücre olarak (listede olmayan bölüm otomatiktir); bölümleri seçtiğinizde, taşıdığınızda ya da boyutlandırdığınızda yazılır. `message` gizlenemez. Bu anahtarlardan önce yazılmış bir oturum dosyası bir kez onlara okunur. |
| `ui.sidebar_sections_hidden` | boş | Gizlediğiniz sol panel bölümleri (`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`); panelin sağ tık menüsünden ya da paletten yazılır. Var olan bölümlerden en az biri her zaman görünür kalır. Bu varsayılandır: her depo kendi bölümlerini gizleyebilir (deponun durum dosyasında tutulur) ve bu anahtar kendi seçimi olmayan depo için geçerlidir; onu *Tüm depolar için kullan* yazar. |
| `ui.sidebar_sections_scope` | `"repository"` | Sol panel bölümlerinin kimin seçimi olduğu: `repository` (her depo kendisininkini tutar, `ui.sidebar_sections_hidden` varsayılandır) veya `global` (her depo `ui.sidebar_sections_hidden` değerini gösterir ve yapılan değişiklik oraya yazılır). Seçeneği değiştirmek iki kümeden hiçbirini kaybettirmez: `global` açıkken depo başına seçimler durum dosyalarında durur. Ayarlar: *Sol paneldeki bölümler*. |
| `ui.language` | `"auto"` | Arayüz dili: `auto` (sistem yerel ayarı, yoksa İngilizce), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **Canlı.** `GITPOULPI_LANG` bunu geçersiz kılar. Bu derlemede bulunmayan bir dil İngilizce gösterir. **Uygulama: Dili Değiştir...** (`Ctrl+N l`) de bunu canlı önizlemeyle ayarlar. CLI ve MCP çıktısı İngilizce kalır. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... her dilde İngilizce kalır. `true`: seçili dilin Git kelime dağarcığı (Fransızca "remiser", "étiquette", "valider"...). **Canlı.** |
| `ui.git_terms_english` | `false` | Yalnızca ja, ko ve zh-CN: transkripsiyon yerine İngilizce Git sözcüklerini (stage, unstage, staged, unstaged...) gösterir. `ui.translate_git_terms` `true` iken etkisizdir. **Canlı.** |
| `ui.mouse_enabled` | `true` | `false` fareyi (ve metin seçimini) terminale bırakır. **Yeniden başlatma.** |
| `ui.mouse_scroll_lines` | `3` | Tekerlek adımı başına Log satırı, 1 ila 20. **Yeniden başlatma.** |
| `ui.kitty_keyboard` | `"auto"` | `auto` terminalden kitty klavye protokolünü ister (böylece `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N` ulaşır; yalnızca Unix, tmux asla yanıt vermez: bkz. [Çoklayıcılar](multiplexers.md#tmux)); `off` hiç istemez. **Yeniden başlatma.** |

**Avatarlar** (varsayılan olarak kapalı; açmak yazar e-postalarının SHA-256 özetini
Gravatar'a gönderir ve bağlı GitHub/GitLab hesabınıza sorar)

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.avatars` | `"off"` | `graph` (resimli grafiğin commit dairesinde), `author` (Yazar sütununda), `both` (ikisi de: commit dairesi ve Yazar sütunu), `off`. Eski `ui.show_avatars` (`true`), `ui.avatars` yokken hâlâ `author` olarak okunur. |
| `ui.avatar_fallback` | `"identicon"` | `identicon` (yerelde üretilir) ya da `initials`. Resim protokolü olmayan bir terminalde her zaman baş harf rozeti kullanılır. |
| `ui.author_tooltip_avatar` | `false` | `true`, yazarın avatarını Log'daki Yazar hücresinin (ve grafikteki resmin) ipucunda, adın ve e-postanın yanında gösterir; terminalin resim çizemediği yerde bunun yerine avatar yedeği gösterilir. `ui.avatars` `off` olduğu sürece etkisi yoktur. |

**Diff ve düzenleyici görünümü**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` ya da `split` (bir diff içinde `m`). |
| `ui.diff_hunks_only` | `true` | `false` tüm dosyayı değişiklikler yerinde olarak gösterir (`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS (`s`): diff ve Dosya görünümü satırlarında bir boşluğu `·`, bir sekme karakterini `→` ve satır sonunu `¬` olarak, soluk bir renkte çizer. Kopyalama her zaman gerçek metni verir. |
| `ui.diff_ignore_whitespace` | `false` | Boşlukları yok say (diff çubuğunun `⋯` menüsü, `Shift+S`): silinen bir satır ile dönüştüğü eklenen satır, boşlukları çıkarıldığında aynıysa tek bir değişmemiş satır olarak gösterilir ve başka değişikliği olmayan bir hunk kaybolur. Kapalıyken yalnızca boşluk değişiklikleri görünür. |
| `ui.diff_word_wrap` | `false` | Uzun diff satırlarını kaydırır (`w`; Ayarlar > Diff ve düzenleyici). |
| `ui.diff_intraline` | `true` | Değişen bir satırın değişen sözcüklerini daha güçlü bir arka planla boyar (palet `Fark: Değişen Sözcük Vurgusunu Aç/Kapat`; Ayarlar > Diff ve düzenleyici). |
| `ui.minimap` | `false` | Diff'in ve düzenleyicinin kaydırma çubuğunun yanında bir minimap (`M`). |
| `ui.text_cursor` | `"terminal"` | Odaktaki bir metin alanının imlecinin nerede gösterileceği: `terminal` terminalin kendi imlecini oraya koyar (yanıp sönen bir çubuk; böylece terminalin imleç ayarları ve bir giriş yönteminin aday penceresi onu izler; hiçbir alan klavyeyi almadığında gizlenir ve çıkışta kendi imleç biçiminize geri yüklenir), `drawn` GitPoulpi'nin kendi imleç simgesini çizer ve terminal imlecini gizli tutar. Canlı. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256` ya da `16`: kaç renkle çizileceği. `auto`, Apple Terminal (256), Linux konsolu (16) ve `COLORTERM` olmayan `*-256color` terminaller (256) dışında truecolor'dur. Canlı. Bkz. [Temalar](themes.md). |
| `ui.input_color` | `"theme"` | Metin alanı arka planı: `theme` (temanın kendisi), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` rengi, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | YZ commit composer'ı her önerinin dosyalarıyla `expanded` ya da `collapsed` olarak açılır. |
| `ui.blame_side` | `"right"` | Blame görünümünün hangi tarafında ek açıklama sütununun (avatar, yazar, yaş, özet) olduğu: `right` (varsayılan) ya da `left`. |
| `ui.blame_width` | `46` | Blame ek açıklama sütununun hücre cinsinden genişliği (24 ile 90 arası). Kenarını sürükleyin ya da görünümde `<` / `>` tuşlarına basın; yeni genişlik buraya kaydedilir. |
| `ui.pr_terminology` | `"auto"` | `auto` (GitHub'da Pull Request, GitLab'da Merge Request), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | Checkout edilmiş dalın en son pull veya merge request'i kapatıldığında ya da birleştirildiğinde araç çubuğundaki chip'ini gizler; bunun yerine soluk "+ PR" chip'i (yenisini başlat) görünür, sanki dalın hiç isteği yokmuş gibi. `false`: chip, durumu ne olursa olsun her zaman en son isteği gösterir. |

Bir diff içinde değiştirdiğiniz diff düğmeleri buraya hemen kaydedilir ve sonradan açılan
her diff tarafından kullanılır.

**Tarihler**: `ui.date_format` (`"YYYY-MM-DD"`, Blame / Dosya Geçmişi tarih sütunu),
`ui.date_time_format` (`"YYYY-MM-DD HH:mm"`, Log'un Tarih sütunu) ve
`ui.date_verbose_format` (`"D MMMM YYYY HH:mm"`, commit ayrıntıları, Tarih ipucu ve
*Kopyala > Tarih*). Kalıp parçaları: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd` (hafta günü, tam / kısaltılmış) `HH` `mm` `ss`; başka her şey olduğu gibi
kopyalanır. Ay ve hafta günü adları `ui.language` değerini izler ve bir gün numarasından
sonra yazılan ay, dilin bir tane varsa tamlayan (genitif) biçimidir (Rusça, Ukraynaca,
Lehçe, Çekçe). Bir `D MMMM YYYY` dizisi Japonca, Çince ve Korecede yıl başta yazılır
(`2024年3月5日`). `ui.date_locale` (`"system"`, varsayılan, ya da `"english"`) adları dil
ne olursa olsun İngilizce tutar.

**Ajanlar, terminaller ve sekme klasörü**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | Pencerenin ajanlardan gelen `ui show` / `ui propose` isteklerini kabul edip etmediği (Ayarlar > Ajanlar ve MCP > *YZ ajanlarının görünümü yönetmesine izin ver*). Kapalıyken hiçbir ajan ona ulaşamaz. Bkz. [MCP ve ajanlar](mcp-and-agents.md#kullanıcıya-bir-şeyler-göstermek). |
| `ui.launch` | `"off"` | Hiçbir pencere açık değilken bir ajanın bir GitPoulpi penceresi açıp açamayacağı: `off`, bir hazır ayar (`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) ya da `custom`. |
| `ui.launch_command` | `""` | `custom` şablonu: `{repo}`, `{session}`, `{gitpoulpi}`. Argümanlara bölünür, kabuk yok. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons` (sekme satırı *Çık ve cd yap* düğmesini sunar) ya da `auto` (her çıkış kabuğun klasörünü değiştirir ve yeni bir sekme varsayılan *Şurada aç* girişini çalıştırır). Bkz. [Etkin sekmenin klasörünü izlemek](following-the-tab-folder.md). |
| `ui.launch_terminal` | `"auto"` | Masaüstü kısayollarının (Ayarlar > Başlatıcı) ve Windows'taki yeniden başlatmanın GitPoulpi'yi açtığı terminal. `auto` kurulu olanlardan seçer (Windows: Windows Terminal, yoksa WezTerm, Alacritty, düz konsol; Linux: `xdg-terminal-exec`, yoksa bulunan ilk terminal; macOS: kuruluysa iTerm2, Ghostty, WezTerm veya kitty, yoksa Terminal), `default` işletim sisteminin kendi terminalidir; ya da `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal` gibi bir terminal kimliği. |
| `ui.relaunch_in_terminal` | `true` | Yalnızca Windows: exe çift tıklamayla kendi konsolunda başlatıldığında GitPoulpi kendini `ui.launch_terminal` içinde yeniden açar ve çıkar. Exe'yi doğrudan çalıştıran bir terminal (`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`) de kendi konsoludur ama klasik bir konsol penceresi değildir: asla yeniden başlatılmaz. Kapalı: o konsolda kalır. |
| `ui.reuse_window` | `true` | Bir GitPoulpi kısayoluna tıklamak (`gitpoulpi launch`), yenisini başlatmak yerine zaten açık olan GitPoulpi'nin penceresini gösterir. Kapalı: her tıklama yeni bir pencere başlatır. |

### Görseller

| Anahtar | Varsayılan | Anlam |
|---|---|---|
| `ui.image_view` | `true` | Görsel olan (PNG, JPEG, GIF, WebP, BMP, ...) bir ikili dosyayı Diff Görünümü'nde ve Dosya Görünümü'nde resim olarak gösterir. Kapalı: düz ikili dosya bildirimi. |
| `ui.image_view_max_mib` | `32` | Bundan büyük görseller (MiB) çözülmez; bunun yerine bir bilgi kartı görünür. |
| `ui.image_view_max_unit` | `"auto"` | Ayarlar'ın sınırı hangi birimle gösterdiği: `mib`, `gib` (1024 MiB) veya `auto`. Yalnızca görüntüleme içindir: sınır her zaman `image_view_max_mib` MiB'dir, 1 ile 1024 arası. |
| `ui.image_view_text_fallback` | `"halfblock"` | Görsel protokolü olmayan bir terminalde: `halfblock` (renkli yarım blok karakterler) ya da `card` (yalnızca bilgi kartı). |
| `ui.image_view_pixelated_from` | `"2x"` | Büyütmenin yumuşatma yerine kare pikseller gösterdiği yakınlaştırma: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | Önce ve sonra panelleri tek bir yakınlaştırmayı ve kaydırma konumunu paylaşır. |

**Henüz kullanılmıyor** (kabul edilir, kaydedilir, ancak hiçbir şey onları okumaz):
`ui.graph_colorization` (o da Ayarlar'dan kaldırıldı;
yüklemede hâlâ kabul edilir), `ui.date_word_format` (Ayarlar'dan kaldırıldı; yüklemede
hâlâ kabul edilir). Eski `ui.diff_view_mode`
bir kez `diff_layout` / `diff_hunks_only` olarak okunur.
Eski `ui.diff_show_whitespace` ("yalnızca boşluk değişikliklerini göster"
anlamına geliyordu), değeri `false` olduğunda ve dosya `diff_ignore_whitespace`
anahtarını kendisi ayarlamadığında `diff_ignore_whitespace = true` olarak okunur;
simgeleri asla açmaz ve asla yeniden yazılmaz. Ortam değişkeni
`GITPOULPI_UI_DIFF_SHOW_WHITESPACE` de aynı şekilde okunur.

## `[merge]`

Dosya: `tui.toml`.

Merge çakışma düzenleyicisi ([Merge çakışmalarını çözmek](merge-conflicts.md)). Ayarlar > Diff ve düzenleyici bunu gösterir.

| Anahtar | Varsayılan | Anlam |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | A ve B'nin yan yana gösterildiği, düzenleyici alanının sütun cinsinden genişliği (uzun satırlar yana kayar: Shift+tekerlek, Shift+oklar). Daha darsa, sekmelerin ardında her seferinde bir tarafı gösterir. `40` en düşük değerdir, `0` her zaman yan yana demektir (40 sütunun altındaki bildirim kalır). Düzenleyici açıkken Refs ve Durum panellerini gizler, bu yüzden alanı genellikle tüm penceredir. |

## `[keybindings]`

Dosya: `tui.toml`.

TUI'nin kısayollarını yeniden atar; Ayarlar > Klavye ve fare bunu düzenler.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # varsayılan Ctrl+G
nav_prefix = "Alt+n"             # varsayılan Ctrl+N
settings   = ["Ctrl+,", "F2"]    # liste = alternatifler
tab_menu   = []                  # atanmamış

[keybindings.git_prefix]         # Git önekinden sonra basılan tuş
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`; bir değer o eylemin varsayılanlarının
yerini alır, satırı kaldırmak onları geri getirir. Tuş dizileri: `Ctrl+Shift+N`, `Alt+n`,
`F2`, `PageDown`, `Space`, `,`, `P` (= `Shift+p`). Hatalı bir girdi hiçbir şeyi engellemez:
TUI onu yok sayar, varsayılanı korur ve durum çubuğunda bunu söyler.
`[keybindings.sequence]`, [`[[sequences]]`](config-toml.md#sequences) dizilerinizi kimliğe göre bağlar.
Bağlamlar, eylem kimlikleri, varsayılanlar ve çakışma kuralları: [Klavye kısayolları](keybindings.md).
