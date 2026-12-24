[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · [한국어](../ko/config-toml.md) · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · **Türkçe** · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# `config.toml` başvurusu

`config.toml` dosyasının her anahtarı, varsayılan değeri ve ne yaptığı: GitPoulpi'yi kullanmanın her yolunda ortak olan ayarlar. Dosyanın nerede olduğu ve bir değerin nasıl seçildiği: [Yapılandırma başvurusu](config-reference.md). Terminal arayüzünün ayarları [`tui.toml`](tui-toml.md) dosyasındadır.

Tablolarda **Yeniden başlatma**, değerin başlangıçta okunduğu anlamına gelir; geri kalan
her şey hemen uygulanır (ya da bir sonraki yenilemede, bir sonraki fetch'te ya da
Ayarlar kapandığında).

## `[general]`

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `general.default_backend` | `"git2"` | Ana git arka ucunun eski yazımı: `git2` ya da `system`. `git_backend.main` ayarlı değilken hâlâ okunur (ve değişkeni ya da `--backend`, dosyadaki bir `git_backend.main` değerine yine üstün gelir). Ayarlar `git_backend.main` yazar ve bu anahtarı kaldırır. Bkz. [`[git_backend]`](#git_backend-git-işini-hangi-uygulama-yapar). |
| `general.auto_stash` | `"ask"` | Yerel değişiklikler bir checkout (yeni bir dalınki de), pull, merge, rebase, cherry-pick, revert ya da stash pop/apply işlemini engellediğinde: `ask` (TUI'de bir iletişim kutusu; CLI ve MCP başarısız olur ve `--autostash` seçeneğini belirtir), `always` (stash, çalıştır, pop) ya da `never` (reddet). Bkz. [Otomatik stash](log-and-history.md#otomatik-stash). |
| `general.include_untracked_in_autostash` | `false` | Otomatik stash izlenmeyen dosyaları da alır. |
| `general.initial_commits_in_graph` | `5000` | Log'un ilk yüklediği commit sayısı (en az 500). Daha yüksek değer, büyük depolarda bellek ve çizim süresi maliyeti getirir. |
| `general.lazy_load_commits_in_graph` | `true` | Sona yaklaşırken kaydırdıkça daha eski commit'leri yükler. Kapalı: Log ilk sayıda durur. |
| `general.commits_per_lazy_page` | `1000` | Arka plandaki sayfa başına commit (en az 50). |
| `general.max_commits_in_graph` | `100000` | Tembel yüklemenin durduğu yer (commit başına yaklaşık 300 bayt); `0` = sınır yok. |
| `general.auto_fetch_interval_minutes` | `5` | Her N dakikada bir arka planda Fetch All, 0 ila 60; `0` = kapalı. **Yeniden başlatma.** |
| `general.auto_fetch_interval_unit` | `"auto"` | Ayarlar'ın aralığı hangi birimle gösterdiği: `minutes`, `hours` veya `auto`. Yalnızca görüntüleme içindir: aralık her zaman `auto_fetch_interval_minutes` dakikadır. `auto` (ve bu anahtarı içermeyen bir yapılandırma), dakikayı tam bölen en büyük birimi seçer (60 "1 saat", 45 "45 dakika" okunur); uymayan bir birim yok sayılır. Ayarlar iki anahtarı da yazar; daha eski bir GitPoulpi birimi yok sayar ve dakikayı yine okur. |
| `general.fetch_on_tab_open` | `true` | Bir sekme açıldığında Fetch All (GitPoulpi o depoyu 60 saniyeden kısa süre önce fetch ettiyse atlanır). |
| `general.post_quantum_tls` | `true` | GitPoulpi'nin kendi güvenli bağlantılarında (barındırma ve iş takipçileri, yapay zekâ sağlayıcıları, avatarlar, yazı tipleri ve güncelleme indirmeleri) hibrit kuantum sonrası anahtar değişimi X25519MLKEM768'i önerir. Varsayılan olarak açıktır. Bir vekil sunucu ya da eski bir sunucu bağlantıyı reddediyorsa kapatın. git'in kendi trafiği (SSH dahil) etkilenmez. Değişiklik bir sonraki bağlantıdan itibaren geçerli olur. Bir güncellemenin yönetici haklarıyla çalışan adımı bu dosyayı okumaz ve hibrit grubu her zaman önerir. |
| `general.auto_prune` | `true` | Fetch'ler artık bulunmayan uzak izleme dallarını da prune eder. Geri alınamaz: prune edilen bir ref, dal yeniden ortaya çıkarsa bir sonraki fetch'te geri gelir. Onları tutmak için `false` yapın. |
| `general.auto_prune_tags` | `false` | Bir fetch, uzak deponun sildiği yerel tag'leri de siler (yalnızca onda bulunmuş tag'ler; hiç push etmediğiniz bir tag korunur). Git 2.41+. |
| `general.hosting_refresh_minutes` | `5` | Pull request / issue listelerinin ve araç çubuğu çipinin yenilenmesi, 0 ila 120; `0` = yalnızca isteğe bağlı ve olaylarda. |
| `general.hosting_refresh_unit` | `"auto"` | Ayarlar'ın yenilemeyi hangi birimle gösterdiği: `minutes`, `hours` veya `auto`; `general.auto_fetch_interval_unit` gibi okunur. Yalnızca görüntüleme içindir. |
| `general.hosting_post_as` | `""` | Deponun token'ı bir bota aitse (bir GitHub Uygulaması token'ı) barındırıcıya gönderilen mesajların hangi adla yayımlanacağı, örn. `my-app[bot]`: her yazma kutusunda gösterilir ve kendi yorumlarınızı tanımak için kullanılır. Boş: barındırıcıya sorulur, yoksa ilk gönderiden öğrenilir. Bir depo bunu geçersiz kılabilir (Ayarlar, deponun SSH ve kimlik bilgileri sayfası). |
| `general.keep_submodules_up_to_date` | `false` | Bir checkout ya da pull sonrasında, bir alt modül uyumsuzsa `git submodule update --init --recursive`. Bkz. [Alt modüller](submodules.md). |
| `general.default_branch_name` | `"main"` | Init ile oluşturulan bir deponun ilk dalı; boşsa Git karar verir. Hiçbir şeyi yeniden adlandırmaz. |
| `general.delete_orig_files_after_merge` | `false` | Tamamlanan bir merge sonrasında `*.orig` yedek dosyalarını siler. |
| `general.optimistic_display` | `false` | "Ref değişikliklerini hemen göster": bir dalı silmek, yeniden adlandırmak, oluşturmak ya da fast-forward etmek ve bir tag oluşturmak, taşımak ya da silmek, gerçek ref'ler gelene kadar beklenen sonucu hemen gösterir (hap kaybolur, taşınır ya da eklenir, bekleyen olarak italik); başarısız bir eylem geri alınır ve durum çubuğu bunu söyler. O zamana kadar bekleyen bir ref üzerindeki eylem nedeniyle birlikte reddedilir. Hemen uygulanır. |
| `general.remember_tabs` | `true` | Son oturumun sekmelerini yeniden açar. Kapalıyken bir depo içinde başlatma yalnızca o depoyu, depo dışında başlatma ise yalnızca Ana sekmeyi açar. **Yeniden başlatma.** |
| `general.radar_enabled` | `true` | [Radar](radar.md): sekmesi, palet komutları, `Alt+R` ve arka planda getirme işi. Kapalıyken bunların hepsi gizlenir ve onun için hiçbir şey getirilmez. Hemen uygulanır; `radar` özelliği olmayan bir derlemede gösterilmez. |
| `general.startup_tab_in_repo` | `"current-repo"` | Başlatma, içinde başladığı klasör bir deponun içindeyken hangi sekmede açılır: `"current-repo"` (o deponun sekmesi, gerekirse açılır), `"last"` (son çıkışta etkin olan sekme), `"home"` veya `"radar"`. `--repo` ile verilen depo her zaman kendi sekmesini açar. `"last"`, `remember_tabs` kapalıysa ya da hatırlanan bir şey yoksa Ana olur; `"radar"`, Radar kapalıysa veya derlemede yoksa Ana olur. Başlangıçta bir kez okunur; yeniden başlatma gerekir. |
| `general.startup_tab_outside_repo` | `"home"` | Başlatma, içinde başladığı klasör bir depo değilken (örneğin kullanıcı klasörü) hangi sekmede açılır: `"home"`, `"last"` veya `"radar"`. `"last"`, `remember_tabs` kapalıysa ya da hatırlanan bir şey yoksa Ana olur; `"radar"`, Radar kapalıysa veya derlemede yoksa Ana olur. Başlangıçta bir kez okunur; yeniden başlatma gerekir. |
| `general.startup_tab_launcher` | `"last"` | GitPoulpi'nin oluşturduğu masaüstü veya Başlat menüsü kısayolundan (`--launcher` iletir) başlatıldığında, klasör ne olursa olsun hangi sekmede açılır: `"home"`, `"last"` veya `"radar"`. Yukarıdaki iki ayara göre önceliklidir. `"last"`, `remember_tabs` kapalıysa ya da hatırlanan bir şey yoksa Ana olur; `"radar"`, Radar kapalıysa veya derlemede yoksa Ana olur. Başlangıçta bir kez okunur; yeniden başlatma gerekir. |
| `general.group_worktree_tabs` | `true` | Bir deponun bağlı worktree'lerinin sekmelerini o deponun sekmesinin hemen ardında tutar: bir worktree açıldığında, bir worktree sekmesi uzağa sürüklendiğinde (grubunun yanına geri oturur; depo sekmesi grubun başıdır ve worktree'leri onu izler) ve ayar açıldığında. Kapalıyken sekmeler bıraktığınız yerde kalır. |
| `general.undo_depth` | `100` | Geri Al'ın kaç işlem geriye gidebileceği; `0` = sınırsız. |
| `general.conflict_detection` | `true` | Proaktif çakışma algılama: geçerli dalı ayrıldığı dala merge etmek çakışacaksa Log'da bir rozet; arka planda hesaplanır (bellekte bir merge: dosyalarınızda, indeksinizde ve ref'lerinizde hiçbir şey değişmez). Bir depo bunu kendisi için kapatabilir (`[preferences] conflict_detection`). Karşılaştırdığı temel dalların kendi listeleri vardır: [`[conflict_prevention]`](#conflict_prevention-temel-dal-listeleri). Bkz. [Merge çakışmalarını çözmek](merge-conflicts.md#çakışma-önleme). |
| `general.dev_mode` | yok (otomatik) | GitPoulpi'yi bir checkout'tan derleyenler için; Ayarlar'da hiç görünmez. Yoksa: çalışan exe `<checkout>/target/<profile>/` içindeyken açıktır (`target`'ın yanında `Cargo.toml` ve `crates/gitpoulpi-tui`). `true` / `false` bunu zorlar. Geliştirici modu yalnızca `ui.launcher_build`'in kilidini açar. Checkout'un masaüstü çalışma alanındaki derleme de sayılır: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | Bir kabuğun veya YZ ajanının dallar, tag'ler, stash'ler ve HEAD üzerinde yaptıklarını, dışarıda yapıldı olarak işaretlenmiş geri alma geçmişi girdileri olarak kaydeder; böylece `Ctrl+Z` onları geri alabilir. Dosya düzenlemeleri hiçbir zaman yakalanmaz. `undo_enabled` gerekir. Bkz. [Geri al ve yinele](undo-redo.md#gitpoulpi-dışında-yapılan-değişiklikler). |
| `general.undo_enabled` | `true` | `false`: hiç geri alma kaydı tutulmaz (en hızlısı), geri alma geçmişi silinir, Geri Al/Yinele düğmeleri kaybolur. Bkz. [Geri al ve yinele](undo-redo.md). |
| `general.active_profile` | `""` | Commit'lerin yapıldığı `[[profiles]]` kimliğinin id'si. Boşsa ya da adı veya e-postası boş bir profilse: Git'in `user.name` / `user.email` değerleri. |
| `general.external_editor` | `""` | Bir dosyanın *Harici düzenleyicide aç* öğesinin komutu, örn. `code -r {file}`. Boşsa: kuruluysa VS Code, yoksa sistem varsayılanı. |
| `general.external_diff_tool` | `""` | *Harici diff aracında aç* komutu: `{local}` (commit'lenmiş / HEAD sürümü), `{remote}` (çalışma ağacı / indeks sürümü). Boşsa: `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | Bir çakışma kartında (ikili, LFS ya da çok büyük bir dosya) *Harici merge aracında aç* komutu: `{base}`, `{local}` (A, mevcut), `{remote}` (B, gelen) ve `{merged}` (aracın sonucu yazdığı dosya; araç başarıyla çıkarsa GitPoulpi onu stage'ler). Boşsa: `git mergetool --no-prompt`. |
| `general.file_explorer` | işletim sistemine göre | *Klasörde göster* komutu: `{path}` (dosya), `{dir}` (klasörü). Varsayılanlar: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

Üç komut şablonu önce argümanlara bölünür (`"..."` bir sözcüğü gruplar), ardından yer
tutucular doldurulur, böylece boşluk içeren yollar tek bir argüman olarak kalır. Hiçbir
kabuk devreye girmez.

```toml
[[profiles]]                # commit kimlikleri (Ayarlar > Profiller)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `config.toml` içinde `[ui]`

Hangi arayüzü kullanırsanız kullanın aynı olan az sayıdaki `[ui]` anahtarı: bu makinenin dış araçları, bu kurulumun kimliği, avatarlar için hangi ağ hizmetlerine sorulduğu ve `log --format mermaid` varsayılanları. Yalnızca `config.toml` içinden okunurlar; diğer `[ui]` anahtarları [`tui.toml`](tui-toml.md#tuitoml-içinde-ui) içindedir.

**Bir klasörü başka yerde açma**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.open_in` | *(yok)* | [Şurada aç](open-in.md) listesi, `label` ve `command` içeren `[[ui.open_in]]` tablolarından oluşan bir dizi. Yok olması "henüz yapılandırılmadı" demektir: liste eski `ui.terminal_launch*` anahtarlarından (`auto` olmayan bir değer ilk giriş olur), işletim sistemi dosya gezgininden, ortamdan algılanan çoklayıcılardan ve terminallerden (herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...) ve `PATH` üzerinde bulunan düzenleyicilerden hesaplanır. Ayarlar'dan ilk kayıt listeyi yazar. `open_in = []` boş bir listedir. `config set` ile ayarlanamaz (dosyayı düzenleyin). |
| `ui.open_in_default` | `""` | "Varsayılanda aç"ın çalıştırdığı girişin etiketi; boş ya da bilinmeyen, ilk giriş anlamına gelir. |
| `ui.terminal_launch` | `"auto"` | Eski, aşağıya ve [Şurada aç](open-in.md) sayfasına bakın. Eski *Burada terminal* işlevinin bir terminali nasıl açtığı: `auto` (`ui.launch` hazır ayarı, yoksa `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), bir hazır ayar ya da `custom`. |
| `ui.terminal_launch_command` | `""` | `custom` şablonu; `{repo}` klasördür. |

**`ui.open_in` komutları** önce argümanlara bölünür (boşluk, `'...'`, `"..."`), ardından
değişkenler her argümanın içinde yerine konur, böylece boşluk içeren bir klasör tek bir
argüman olarak kalır; komut bir kabuk başlatmadıkça kabuk devreye girmez (`sh -c '... "$GITPOULPI_CWD"'`). Değişkenler: `${cwd}` (sekmenin klasörü), `${repo}` (deponun kökü), `${name}` (klasörün temel adı), `${branch}` (detached iken boş), `${web_url}` (`origin` uzak deposunun bir GitHub ya da GitLab projesi olduğu durumdaki web sayfası, yoksa boş; onu kullanan bir giriş boşken çalışmayı reddeder), `${env:NAME}` (ayarlı değilse boş). Eski `{repo}` hâlâ `${cwd}` anlamına gelir. Başka herhangi bir `${...}` onu adlandıran bir hatadır. Örnek:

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

Eski: `ui.terminal_launch` ve `ui.terminal_launch_command` hâlâ okunur (`ui.open_in` yokken listeyi tohumlarlar: `custom`, `{repo}` değeri `${cwd}` olarak yeniden yazılmış "Terminal (custom)" olur, bir hazır ayar kimliği o hazır ayar olur) ancak yerlerini `ui.open_in` almıştır.

**Görsel düzenleyiciler**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.image_editors` | *(yok)* | "Şununla düzenle" görsel düzenleyicileri, `label` ve `command` içeren `[[ui.image_editors]]` tablolarından oluşan bir dizi. Yok olması "henüz yapılandırılmadı" demektir: liste bu makinede algılanan düzenleyicilerdir (`PATH` üzerindeki programlar, Flatpak kurulumları, Windows'ta bilinen kurulum klasörleri, macOS'ta `/Applications`), ardından işletim sisteminin varsayılan uygulaması. Ayarlar'dan ilk kayıt listeyi yazar. `image_editors = []` boş bir listedir. `config set` ile ayarlanamaz (dosyayı düzenleyin). |
| `ui.image_editor_default` | `""` | "Varsayılan olarak Şununla düzenle"nin çalıştırdığı düzenleyicinin etiketi; boş ya da bilinmeyen, ilk giriş anlamına gelir. |

**`ui.image_editors` komutları** önce argümanlara bölünür (boşluk, `'...'`, `"..."`), ardından değişkenler her argümanın içinde yerine konur, böylece boşluk içeren bir yol tek bir argüman olarak kalır; hiçbir kabuk devreye girmez. Değişkenler: `${file}` (görselin mutlak yolu), `${dir}` (klasörü), `${name}` (dosya adı), `${repo}` (deponun kökü, geçici bir kopya için boş), `${env:NAME}` (ayarlı değilse boş). Başka herhangi bir `${...}` onu adlandıran bir hatadır. Çalışma ağacı dosyası olmayan bir görsel (bir commit'in sürümü, indeks, silinmiş bir dosya) **salt okunur geçici bir kopya** olarak açılır, böylece bir düzenleyici depoya dokunamaz. Komut satırı olmayan düzenleyiciler (Microsoft Store'daki Affinity Photo, bazı Photoshop kurulumları) hazır ayarlarda yoktur: özel bir giriş yazın. Örnek:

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

**Başlatıcı ve kimlik**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.logo_color` | `""` | About penceresindeki logonun renk düzeni, bir slug (`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`); boş ya da bilinmeyen, derlemenin varsayılanı (`lavender`) anlamına gelir. Logoya tıkladığınızda ya da About içinde bir renk seçtiğinizde yazılır. |
| `ui.command_alias` | `""` | GitPoulpi'yi bir terminalden başlatan komutun adı, örneğin `gp` (Ayarlar > Başlatıcı, `gitpoulpi alias create`). Boş: yok. Yalnızca harf, rakam, `-`, `_` ve `.`. Bu yalnızca **Oluştur: komut takma adı** düğmesinin kullandığı addır; siz oluşturana kadar hiçbir şey var olmaz. |
| `ui.command_alias_add` | `""` | `gitpoulpi --add` çalıştıran ikinci komutun adı, örneğin `gpa`: geçerli klasörü zaten çalışan GitPoulpi'de yeni sekme olarak açar (Ayarlar > Başlatıcı, `gitpoulpi alias create gpa --add`). Boş: yok. Ad kuralları aynıdır; **Oluştur** düğmesi onu `ui.command_alias` ile birlikte oluşturur. |
| `ui.launcher_build` | `"current"` | Yalnızca geliştirici modunda (bkz. `general.dev_mode`; yalnızca o zaman Ayarlar > Başlatıcı'da görünür, aksi halde yok sayılır). `"current"`: kısayollar ve komut takma adı onları oluşturan derlemeyi başlatır. `"newest"`: checkout'un `target/dist` ve `target/release` derlemelerinden en son derleneni başlatırlar, her tıklamada karar verilir ve iki derlemeden birini başlatmak onları asla yeniden yazmaz. Masaüstü programı için `"newest"`, `desktop/target/dist` ile `desktop/target/release` arasından seçer, asla bir terminal derlemesini seçmez. |

**Avatar araması**

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | Arama sırası: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. Bir GitLab sunucusuna yalnızca bağlı bir profil üzerinden sorulur. |

**Mermaid varsayılanları** (`log --format mermaid`; Log'un Mermaid gitGraph olarak kopyala işlevi seçimlerini açılır pencereden hatırlar)

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Log'un Mermaid gitGraph olarak kopyala özelliğinin ayrıntı düzeyi: `structure`, `refs`, `subjects`, `full` (pencereden hatırlanır; `log --format mermaid` komutunun varsayılanı). |
| `ui.mermaid_orientation` | `lr` | O grafiğin yönü: `lr` (soldan sağa) veya `tb` (yukarıdan aşağıya). |
| `ui.mermaid_fence` | `false` | Kopyalanan Mermaid betiğini bir `mermaid` kod çiti içine alır. |
| `ui.mermaid_subject_width` | `40` | Commit başlıkları Mermaid kimliklerinde bu kadar karaktere kısaltılır (`subjects`, `full`). |

## `[editor]`

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `editor.tab_size` | `4` | Sekme durağı başına sütun, 1 ila 8 (düzenleyici ve diff'ler). |
| `editor.eol` | `"auto"` | Yerleşik düzenleyicinin yazdığı satır sonu: `auto` (dosyanınkini koru), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | Düzenleyicide dil renkleri. |
| `editor.line_numbers` | `true` | Düzenleyicide ve diff'lerde satır numaraları. |
| `editor.follow_selection` | `true` | Düzenleyici açıkken sağ panelde başka bir dosya seçmek onu düzenleyicide de açar (önce kaydetmeyi sorar); bir commit'in dosyası düzenleyiciden çıkıp kendi diff'ini gösterir. |

## `[git]`, `[credentials]`, `[ssh]`

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `git.pull_mode` | `"merge"` | Pull'un (düğme, `Ctrl+G p`, `Git: Pull`) yaptığı: `merge` (mümkünse fast-forward), `ff_only`, `rebase`. Git'e her zaman açıkça iletilir. Eski `fetch_all`, `merge` olarak okunur. |
| `git.push_behavior` | `"direct"` | `direct` varsayılan uzak depoya push eder; `ask` önce uzak depo menüsünü gösterir. |
| `git.push_group_preflight` | `true` | Bir dalı birden çok uzak depoya push etmeden önce her hedefi önce denetler (`ls-remote`, artı o uzak depodan yalnızca farklıysa bir fetch); böylece sonraki bir uzak depodaki sorun ilk push'tan önce bulunur. |
| `git.commit_graph_maintenance` | `true` | Açık her deponun git commit-graph dosyasını (`objects/info/commit-graph`, libgit2'nin de okuduğu tek dosya) güncel tutar: daemon onu eksik olduğunda ya da bir dal ucu içinde olmadığında (yeni commit'ler, bir fetch) `git commit-graph write --reachable --changed-paths` ile yazar; depo için bir istekten birkaç saniye sonra, düşük öncelikle, bir seferde bir yazma ve asla başka bir yazıcının kilidinin üzerine değil. `core.commitGraph = false` ayarına uyar. `false`: GitPoulpi onu asla yazmaz. Varsayılan olarak açıktır, çünkü git de dosyayı varsayılan olarak günceller (`gc.writeCommitGraph`) ve bu bir ayar değil, bir önbellektir: yapılandırmanızda hiçbir şey değişmez. Hemen uygulanır. |
| `git.merge_fast_forward` | `"never"` | Başlattığınız bir merge'ün (dal menüsü, sürükle bırak, palet, `gitpoulpi merge`) fast-forward yapılabilecek bir dalda yaptığı: `never` her zaman bir merge commit'i oluşturur (`--no-ff`), `allowed` mümkünse fast-forward yapar (git'in varsayılanı, `merge.ff` geçerlidir), `only` fast-forward yapar ya da reddeder. Deponun kendi seçimi (Ayarlar > Merge seçenekleri, `repo-state.toml` içindeki `merge_fast_forward`) kazanır; CLI'nin `--ff`, `--no-ff` ve `--ff-only` bayrakları ikisini de geçersiz kılar. Anında uygulanır. |
| `git.default_encoding` | `"utf-8"` | Geçerli UTF-8 **olmayan** metin için kodlama (dosya içerikleri, blame, diff'ler, `encoding` başlığı olmayan commit mesajları): herhangi bir WHATWG etiketi (`windows-1252`, `shift_jis`, ...). Yalnızca gösterim; staging asla yeniden kodlamaz. Bir depo bunu geçersiz kılabilir. |
| `git.lfs_enabled` | `true` | Git LFS'yi gösterir ve yönetir. Bir depo bunu geçersiz kılabilir. Bkz. [Git LFS](lfs.md). |
| `git.lfs_autofix_filters` | `true` | LFS kullanan bir depoyu pull ya da push etmeden önce, eksikse LFS filtrelerini / pre-push hook'unu kurar (`git lfs install --local`, yalnızca bu depo). Bkz. [Git LFS](lfs.md). |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *Kullanılmıyor*: bir deponun `core.autocrlf` / `core.eol` değerleri git'in kendi ayarlarıdır, Ayarlar > Git ve Kodlama'da (ya da `gitpoulpi repo-config` ile) düzenlenir. Aynısı `core.fsmonitor` ve `core.untrackedCache` için de geçerlidir (sayfanın anahtarları `true` yazar ya da anahtarı kaldırır). |
| `credentials.https_mode` | `"credential_helper"` | Fetch, pull, push, clone için HTTPS kimlik doğrulaması: `credential_helper` (git'in), `prompt` (yardımcıları yok sayar; git bir terminalde sorar, bu yüzden arka plan daemon'unda başarısız olur), `none` (yalnızca herkese açık uzak depolar). Eski `encrypted_file` değerleri `credential_helper` olarak okunur. |
| `ssh.key_type` | `"ed25519"` | *Anahtar çifti oluştur* ile üretilen tür: `ed25519`, `rsa` (4096 bit), `ecdsa` (NIST P-256); dosya `gitpoulpi_<type>` olur. SSH'ın kendisi her zaman ssh-agent'ınızı ve ssh yapılandırmanızı kullanır. |
| `ssh.private_key_path`, `ssh.public_key_path` | ayarsız | *Anahtar çifti oluştur* tarafından kaydedilir. `ssh.private_key_path` ayarlıysa fetch, pull, push ve clone git'i `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes` ile çalıştırır; özel yol boşken `ssh.public_key_path` aynısını yapar (ssh eşleşen ajan anahtarını seçer). Ortamdaki bir `GIT_SSH_COMMAND`/`GIT_SSH` ya da git yapılandırmasındaki bir `core.sshCommand` (depo başına sabitleme, `gitpoulpi ssh-command set --key`) kazanır. Her aktarımdan önce okunur, bu yüzden değişiklikler bir sonrakine uygulanır. |

## `[git_backend]` (git işini hangi uygulama yapar)

Ayarlar > **Git arka ucu**. Hemen uygulanır: daemon bunları her istekte okur,
böylece bir değişiklik yeniden başlatmadan bir sonraki işlemden itibaren geçerli
olur (daemon'un başlatıldığı bir `--backend` bayrağı ana arka uç için yine üstün gelir).

```toml
[git_backend]
main = "system-git"           # yoksa: general.default_backend, o da yoksa libgit2

[git_backend.operations]
status = "libgit2"            # yoksa ya da "inherit": ana arka uç
```

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `git_backend.main` | ayarsız (libgit2) | `libgit2` (süreç içinde, okumaların çoğu için süreç yok; tam olarak git gibi yapamadığı işi yine `git` programına devreder), `system-git` (kurulu `git`) veya `wsl` (bir WSL dağıtımının içindeki git, yalnızca Windows, bkz. [WSL'deki git](#wsldeki-git)). Eski `git2` ve `system` sözcükleri kabul edilir. |
| `git_backend.wsl_distro` | `""` | `wsl`'nin git'i çalıştırdığı WSL dağıtımı, `wsl --list`'in adlandırdığı biçimde; boşsa: WSL'nin varsayılan dağıtımı. Bir deponun kendi değeri üstün gelir. |
| `git_backend.operations.repository` | `"inherit"` | Depo açma ve oluşturma (henüz depo yok, bu yüzden deponun kendi seçimi geçerli değildir). |
| `git_backend.operations.status` | `"inherit"` | Durum ve rebase durumu. libgit2, bir LFS deposunda ve bir rebase sürerken yine `git` kullanır. |
| `git_backend.operations.log` | `"inherit"` | Log, commit mesajları ve istatistikleri, reflog, mailmap adları. libgit2 yola göre süzülmüş bir log için yine `git` kullanır. Toplam commit sayısını `log.commit_count` belirler. |
| `git_backend.operations.diff` | `"inherit"` | Diff'ler. libgit2, bir LFS deposunda çalışma ağacı ve indeks diff'leri için yine `git` kullanır. |
| `git_backend.operations.blame` | `"inherit"` | Blame. |
| `git_backend.operations.files` | `"inherit"` | Dosya içerikleri, ağaç listeleri, ağaçta arama, LFS işaretçi listeleri. |
| `git_backend.operations.refs` | `"inherit"` | Dal, tag, uzak depo, stash, worktree ve alt modül listeleri; revizyon arama, merge tabanları, ahead/behind. |
| `git_backend.operations.conflicts` | `"inherit"` | Çakışma listeleri ve aşamaları, çakışma tahmini. Çakışmalar oluştuğunda onları listelemek ve bir dosyanın 3 yönlü merge'ü `git` kullanır. |
| `git_backend.operations.stage` | `"inherit"` | Stage, unstage, değişiklik atma. Hunk'lar ve satırlar, ayrıca bir LFS deposundaki her şey `git` kullanır. |
| `git_backend.operations.commit` | `"inherit"` | Commit. Commit hook'ları varsa ya da bir merge, cherry-pick veya revert bitirilirken libgit2 commit'i `git`'e devreder. |
| `git_backend.operations.branches` | `"inherit"` | Oluşturma, yeniden adlandırma, silme, upstream ayarlama, fast-forward. Checkout edilmiş dalın fast-forward'ı, ayrıca bir LFS deposundaki her şey `git` kullanır. |
| `git_backend.operations.tags` | `"inherit"` | Tag oluşturma, silme, açıklama ekleme, taşıma. |
| `git_backend.operations.reset` | `"inherit"` | Reset: libgit2 yalnızca `soft` yapar; `mixed` ve `hard` her zaman `git` kullanır. |
| `git_backend.operations.reword` | `"inherit"` | Reword ve amend. |
| `git_backend.operations.config` | `"inherit"` | Deponun git yapılandırması, SSH komutu, uzak depo URL'leri (henüz URL'si olmayan bir uzak depo `git` kullanır). |
| `git_backend.operations.snapshots` | `"inherit"` | Geri alma geçmişinin anlık görüntüleri; geri alma geçmişinin kendisi, ne seçilirse seçilsin önce libgit2'yi dener. |

Yukarıdaki her `git_backend.operations.*` anahtarı `inherit`, `libgit2`, `system-git` veya `wsl` (yalnızca Windows) kabul eder.

Yalnızca bir git programının yaptığı aileler `inherit`, `system-git` veya `wsl` (yalnızca Windows) kabul eder; `libgit2` kabul edilir ama bunlar için asla yanıt vermez. `inherit`, ana arka uç bir git programıysa (`system-git` veya `wsl`) onu, değilse `system-git` kullanır.

| Anahtar | Varsayılan | Neleri kapsar |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | Fetch, pull, push, clone, uzak depo denetimleri ve uzak ref'ler. |
| `git_backend.operations.checkout` | `"inherit"` | Checkout, çıkış yapılmış bir izleme dalı, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | Merge. |
| `git_backend.operations.rebase` | `"inherit"` | Rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | Cherry-pick ve revert. |
| `git_backend.operations.stash` | `"inherit"` | Stash. |
| `git_backend.operations.worktrees` | `"inherit"` | Worktree'ler. |
| `git_backend.operations.submodules` | `"inherit"` | Alt modüller. |
| `git_backend.operations.rewrite` | `"inherit"` | Geçmişi yeniden yazma, commit bölme, mailmap düzenlemeleri. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | Yama dosyaları, `git am`, hunk atmaları. |
| `git_backend.operations.file_history` | `"inherit"` | Dosya geçmişi. |
| `git_backend.operations.patch_ids` | `"inherit"` | Patch-id denkliği (`git cherry`). libgit2'nin patch-id'si, git'in karşılaştırdığı patch-id değildir. |
| `git_backend.operations.remotes` | `"inherit"` | Uzak depo ekleme, yeniden adlandırma, kaldırma. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | Çakışma çözümü. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | Sparse checkout. |
| `git_backend.operations.file_edits` | `"inherit"` | Ignore, öznitelik ve satır sonu düzenlemeleri, dosya silme. |
| `git_backend.operations.recovery` | `"inherit"` | Yarıda kalan işlemler, indeks kilidi, kaybolan commit'ler. |

`gitpoulpi config set` Windows dışında `wsl` değerini reddeder; onu belirten bir dosya (bir Windows makinesinden eşitlenmiş) yine de yüklenir ve orada bu işi sistem git'i yapar. `--backend` seçeneği yalnızca `git2` ve `system` değerlerini bilir.

Bir depo bunları kendi `repo-state.toml` dosyasında geçersiz kılar
(`[preferences.git_backend]`, aynı yapı). En güçlüden başlayarak: deponun işlem
için seçimi, deponun `main` değeri, işlem için genel seçim, genel `main`.

### WSL'deki git

`wsl`, git'i Linux için Windows Alt Sistemi'nin bir Linux dağıtımı içinde çalıştırır. WSL, bir dağıtım ve içinde git 2.34 veya daha yenisi gerekir; aksi halde oraya gönderilen her işlem neyin eksik olduğunu söyleyen bir iletiyle başarısız olur ve Ayarlar bu seçeneği sunmaz. GitPoulpi, tüm git komutları için dağıtım başına tek bir `wsl.exe` başlatır (`wsl.exe` başlatmak çoğu git komutundan çok daha pahalıdır) ve ilk kullanımda dağıtımdaki `~/.cache/gitpoulpi/` içine kopyalanan küçük bir yardımcıyı çalıştırır. Hem WSL 1 hem WSL 2 dağıtımları çalışır: GitPoulpi yalnızca `wsl.exe` ile konuşur. Bir Windows sürücüsündeki depo için git açısından genellikle WSL 1 daha hızlıdır (sürücüyü doğrudan okur, WSL 2 ise bir dosya paylaşım katmanından geçer); dağıtımın kendi dosya sistemindeki bir depo için WSL 2 daha hızlıdır.

| Konu | Ne olur |
|---|---|
| Yollar | Windows yolları WSL yollarına ve geri dönüşür: `C:\x` `/mnt/c/x` olur, `\\wsl.localhost\<distro>\x` (veya `\\wsl$\...`) o dağıtımda `/x` olur. Başka bir dağıtımdaki veya bir ağ paylaşımındaki depoya ulaşılamaz. |
| Satır sonları | Windows için Git genellikle `core.autocrlf` değerini kendi yapılandırmasında ayarlar; WSL'deki git bunu okumaz. Bir Windows sürücüsündeki çalışma ağacı için GitPoulpi, WSL'deki git'e Windows'un `core.autocrlf` ve `core.eol` değerlerini sistem yapılandırması olarak verir, böylece ikisi de aynı dosyaları görür; WSL'deki `~/.gitconfig` dosyanız ve deponun kendi yapılandırması yine de üstün gelir. |
| Dosya kipleri | Bir Windows sürücüsünde dosyalar Linux'a çalıştırılabilir görünür; Windows için Git'in oluşturduğu depolarda `core.filemode = false` vardır ve WSL'deki git buna uyar. Bir Windows sürücüsünde WSL'deki git'in oluşturduğu depo, aynı yanıtı git'in kendisinden alır. |
| Depo başına tek taraf | Windows için Git ile WSL'deki git indekse farklı dosya ayrıntıları kaydeder; biri indeksi tazeleyince diğeri her dosyayı yeniden okur. Bir depoyu tek tarafta tutun: bir deponun indeks işlemleri ikisi arasında bölündüğünde Ayarlar ve günlük uyarır. |
| Uzak depolar ve yapılandırma | Deponun yapılandırmasına yazılan değerler yazımını korur, böylece Windows araçları onları kullanmaya devam edebilir: `C:\x\repo.git` olarak eklenen bir uzak depo öyle kalır ve WSL'deki git ona, GitPoulpi'nin her ağ komutu için verdiği bir URL yeniden yazımıyla ulaşır (Git LFS'nin `file:///C:/...` biçimi de). Windows yolları içeren diğer yapılandırma değerleri (bir kimlik bilgisi yardımcısı veya hook komutu, bir imza anahtarı, bir `lfs.url`) çevrilmez. |
| İndeks tazeleme | İndeksin dosya ayrıntılarına denetlemeden güvenen komutlardan (`reset`, `read-tree`, `sparse-checkout`) önce GitPoulpi indeksi WSL'deki git için tazeler; böylece Windows için Git'in kaydettiği ayrıntılar bir dosyayı değiştirilmiş diye reddetmesine yol açmaz. |
| Worktree'ler | WSL'deki git'in oluşturduğu bir worktree, `.git` dosyasına Linux yollarını kaydeder; Windows araçları bunları izleyemez (ve tersi). |
| Reftable | Reftable biçimini kullanan bir depo, dağıtımda git 2.45 veya daha yenisini gerektirir. |
| Kimlik bilgileri | WSL'deki git, kendi yapılandırmasındaki kimlik bilgisi yardımcısını kullanır. Windows için Git'in Kimlik Bilgisi Yöneticisi'ni paylaşmak için WSL'de `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"` ayarlayın. GitPoulpi'de ayarlanan bir deponun kendi girişi yine geçerlidir, program yolları çevrilir. |
| SSH | Dağıtımın kendi `ssh`, anahtarları ve ajanı. Bir Windows sürücüsündeki anahtar dosyası orada genellikle ssh tarafından reddedilir (izinleri fazla açık görünür). |
| Hook'lar, LFS, imzalama | Hook'lar Linux'ta çalışır (Linux araçlarıyla); Git LFS için dağıtıma kurulu `git-lfs` gerekir; imzalama dağıtımın `gpg` veya ssh programını kullanır. |

## `[[integrations]]` (barındırma ve issue takipçileri)

Ayarlar > Entegrasyonlar ya da `gitpoulpi hosting integrations add` tarafından yazılır.
Her türün bir istemcisi vardır (yalnızca kişisel token'lar, OAuth yok).

```toml
[[integrations]]
id = "corp"                         # --id'nin aldığı değer; token integration:corp altında saklanır
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # API kökü bundan türetilir
token_ref = "integration:corp"      # bir başvuru, asla token'ın kendisi değil
name = "Corp GitLab"                # isteğe bağlı görünen ad
account = "me@example.com"          # isteğe bağlı, aşağıya bakın
enabled = true                      # false: sunucu eşleştirmede yok sayılır
```

Kendi barındırdığınız bir sunucu düz http olabilir: `url = "http://localhost:3000"`
yazıldığı gibi korunur (şema ve port her isteğe ulaşır ve o sunucudaki bir uzak depo
profille eşleşir). Düz http üzerinden gönderilen token şifrelenmeden iletilir, bu
yüzden http'yi yalnızca yerel veya güvenilir bir ağda kullanın.

`kind` ayrıca `azure_devops`, `azure_devops_server`, `bitbucket`,
`bitbucket_data_center`, `jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine` ve `gerrit` değerlerini
kabul eder (Gitea ve Forgejo tek bir istemci paylaşır; bir Forgejo profilinin varsayılanı `https://codeberg.org` olur). Jira,
Trello, Linear, YouTrack ve Redmine yalnızca issue takipçileridir; Gerrit yalnızca incelemedir (değişiklikleri pull
request'lerdir, issue'su yoktur). Bitbucket Cloud'un issue takipçisi yoktur.

`account`, token'ın yanındaki gizli olmayan kimliktir; çoğu tür için boştur ve
yazılmaz: `jira_cloud` ve `bitbucket` için Atlassian hesabı e-postası (boş bir Bitbucket
hesabı, Bearer olarak gönderilen bir çalışma alanı ya da depo erişim token'ı anlamına
gelir), `trello` için API anahtarı, `gerrit` için kullanıcı adı (token onun HTTP parolasıdır, HTTP basic olarak
gönderilir). Token'ın kendisi tek gizli bilgi olarak kalır.
`azure_devops` için `url`, `https://dev.azure.com/<organization>` biçimindedir;
`https://<organization>.visualstudio.com` biçimindeki bir URL aynı kuruluş olarak okunur.
`azure_devops_server` için bu, `https://tfs.example.com/tfs/DefaultCollection` gibi
koleksiyon köküdür.

`user` (bağlı hesap) ve `ssh` (profilin anahtar seçimi) sizin için yazılır. Token,
`GITPOULPI_TOKEN_<ID>` değişkeninden (id büyük harfle, alfasayısal olmayanlar `_` olarak),
yoksa saklanan token'dan, yoksa yalnızca tek bir profil o sunucuyu kullanıyorsa o sunucu
için kimlik bilgisi yardımcınızdan gelir (yalnızca GitHub ve GitLab profilleri: diğer
türler kimlik bilgisi yardımcısını asla okumaz). Ayrıntılar: [Barındırma hizmetleri ve issue takipçileri](hosting-integration.md). Eski `[[hosting]]` tablosu *kullanılmıyor*.

`local_markdown` için (issue kaynağı olarak bir Markdown notları klasörü) `url`, her depoya göre veya mutlak olan
klasördür ve token yoktur. İsteğe bağlı `[integrations.local]` tablosu `statuses` (panonun sütun sırası,
varsayılan `todo`, `doing`, `done`), `done_status` (varsayılan `done`), `reference_prefix` (`LOC`, `LOC-12`
gösterir) ve `me` ("bana atanan" ifadesinin kim olduğu) ayarlar. Bkz. [Yerel issue'lar ve Obsidian](local-issues.md).

### `git_https` (HTTPS üzerinden git için bu hesabı kullan)

Bir kod barındırıcısı profilinin isteğe bağlı anahtarı; varsayılan olarak `false` (ve yazılmaz):

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # gitlab.example.com üzerindeki https:// uzak depolarının fetch, pull ve push işlemleri bu token ile oturum açar
```

Açıkken, profilin barındırıcısında `https://` uzak deposu olan her depo, git için sistemin kimlik bilgisi
yardımcısı yerine profilin token'ını kullanır (Git Credential Manager penceresi çıkmaz). Öncelik, yüksekten
düşüğe: deponun kendi `repo-auth` HTTPS ayarı, sonra bu varsayılan, sonra sistem yardımcıları.
`gitpoulpi repo-auth show` etkin kaynağı söyler (`https_source`: `repository`, `integration_default` veya
`system` ve `https_source_text`, örneğin `integration default: gitlab`). Açık bir
`repo-auth set --https integration:<id>` ile aynı retler geçerlidir: token yalnızca profilin kendi
barındırıcısına ve yalnızca `https` üzerinden gönderilir; devre dışı, güvenilmeyen veya token'sız bir profil,
makinenin kimlik bilgilerine geri dönmek yerine aktarımı reddeder. Uzak depoları ssh olan, başka bir
barındırıcıda bulunan veya düz `http` kullanan bir depo etkilenmez. Barındırıcı başına yalnızca bir profilde
açık olabilir: ikincisi için açmak reddedilir (elle düzenlenmiş ve ikisi de açık olan bir dosya, dosya
sırasındaki ilki olarak okunur ve `repo-auth show` uyarır). `gitpoulpi hosting integrations git-https <id>
--enabled on|off` ile veya Ayarlar > Entegrasyonlar'da (bağlı bir profilin onay kutusu) ayarlayın. Başka bir
barındırıcıda da uzak deposu olan bir depo, açık bir `repo-auth` ayarını korumalıdır: varsayılan altında o
diğer barındırıcı bu profilden hiçbir kimlik bilgisi almaz ve istem de çıkmaz.

### `[integrations.radar]` (hesap geneli listeler)

Bir kod barındırıcısı profilinin isteğe bağlı tablosu (GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; Bitbucket Cloud değil). Yokluğu,
her anahtarın kapalı olduğu anlamına gelir. `gitpoulpi hosting integrations radar` tarafından yazılır;
`gitpoulpi hosting radar` ve Radar tarafından okunur ve Ayarlar > Entegrasyonlar'da düzenlenir (bağlı bir profilin Radar bloğu).

```toml
[integrations.radar]
review_requests = true    # incelememi bekleyen request'ler, her depo
open_requests = false     # ad alanlarımın her açık request'i
include_drafts = false    # bu listelerde taslak request'leri tut
assigned_issues = true    # bana atanan açık issue'lar, her depo
namespaces = ["acme", "orbit/products"]  # Ayarlar'da satır başına bir giriş; boş = sınır yok
namespaces_regex = false  # true: her giriş, tam depo yolu üzerinde bir düzenli ifadedir
review_mode = "ask"       # ask | clone | api
```

| Anahtar | Varsayılan | Anlamı |
|---|---|---|
| `review_requests` | `false` | İncelemenizi isteyen açık request'ler; depo klonlanmış olsun olmasın |
| `open_requests` | `false` | Kendi ad alanınızın ve üye olduğunuz her org veya grubun (ya da `namespaces` değerinin) her açık request'i; asla "token'ın gördüğü her şey" değil |
| `include_drafts` | `false` | Bu açılmadıkça taslak request'ler bu listelerin dışında bırakılır |
| `assigned_issues` | `false` | Size atanan açık issue'lar, her depo |
| `namespaces` | `[]` | Her listenin hangi depoları tuttuğu (incelenecek request'ler, atanan issue'lar, açık request'ler); boş, sınır yok demektir ve `open_requests` o zaman kendi ad alanınızı artı her üyeliğinizi arar (GitHub: en fazla 12 aranır, GitLab: 10 grup ve 10 sahip olunan proje, Gitea, Forgejo ve Gerrit: 10). Bir giriş, deponun tam yoluyla (`group/sub/project`, Azure DevOps `Project/repo`, Bitbucket Data Center `KEY/repo`) eşitse veya `/` ile biten bir yol öneğiyse eşleşir: `orbit`, `orbit/products/x`'i tutar, `orbitx/y`'yi değil; büyük/küçük harf yok sayılır. Ayarlar satır başına bir giriş gösterir; eski bir dosya virgülle ayrılmış tek bir dize (`"orbit, formation"`) tutabilir, o yine yüklenir ve liste olarak geri kaydedilir |
| `namespaces_regex` | `false` | Her `namespaces` girdisini, tam depo yoluna yazdığınız haliyle uygulanan bir düzenli ifade olarak okur (yani `^orbit/(products\|infra)/` başa sabitlenir; `^` veya `$` olmadan yolun herhangi bir yerinde eşleşir; büyük/küçük harfi yok saymak için `(?i)` ekleyin). `open_requests` o zaman üyeliklerinizi arar ve ifadeler satırları süzer. Geçersiz bir ifade Ayarlar'da alanın altında gösterilir ve kaydedilmez; elle düzenlenen bir dosyada listeleri bir notla boş bırakır |
| `review_mode` | `"ask"` | Deposu klonlanmamış bir request'i incelemenin ne yapacağı: `ask`, `clone` (klonla, sonra incele) veya `api` (barındırıcının API'si üzerinden incele) |

Yanıtlar profil başına, `config.toml`'un yanındaki `radar-account.json` içinde beş dakika önbelleğe alınır;
dosya bir önbellektir, silinmesi güvenlidir.

### Güven deposu (`config.toml` içinde değil)

Her entegrasyonun ve API anahtarlı YZ profilinin ne için güvenildiği (adresi, hesap kimliği,
sabitlenmiş bir sertifika anahtarı, düz http'ye izin verilip verilmediği) yalnızca kullanıcıya ait
özel veri klasöründeki `trust.toml` dosyasında durur (`<data>/private/trust.toml`: Windows'ta
`%APPDATA%\GitPoulpi\private\`, Linux'ta `~/.local/share/gitpoulpi/private/`). Bilerek
`config.toml` dosyasının parçası değildir: yapılandırmayı düzenleyebilen kişi, onu düzenleyerek
güveni genişletememelidir. Onu `gitpoulpi hosting integrations trust` ve `gitpoulpi ai trust` ile
değiştirin (bkz. [güvenlik denetimi](hosting-integration.md#güvenlik-denetimi)); dosyayı elle değil,
GitPoulpi yeniden yazar.

## `[mcp]` (YZ ajanlarının yapabilecekleri)

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `mcp.allow_mutations` | `false` | Kapalı: bir şeyi değiştiren MCP araçları reddedilir; okumalar, `ui_*` ve öneriler çalışmaya devam eder. `true` ajanların depoyu değiştirmesine izin verir. |
| `mcp.mutation_allowlist` | `[]` | Boş değilse: yalnızca bu araç adları bir şeyi değiştirebilir (`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: pencerenizi hareket ettiren `ui_*` araçlarını reddeder (`ui_state` / `ui_viewers` hariç). |
| `mcp.ui_control` | `"ask"` | `ask` (pencere onayladığınız bir çip gösterir), `auto` (meşgul olmadığınız sürece uygulanır), `off`. Sunucu komutundaki `--ui-control` bunu ajan başına geçersiz kılar. `gitpoulpi ui show` için de geçerlidir. |
| `mcp.allow_ui_propose` | `false` | `ui_propose_*` / `gitpoulpi ui propose` izni: kendinizin onayladığı, önceden doldurulmuş iletişim kutuları. |
| `mcp.allow_history_purge` | `false` | Yalnızca `config.toml` içinde (Ayarlar'da satırı yok). `true`, `rewrite_purge` aracını ajanlara listeler (yine de `allow_mutations` gerekir). Kapalıyken bir ajan aracı hiç görmez: temizlik, bir geçmiş yeniden yazmanın eski geçmişini, onun geri almasını ve reflog'larını kalıcı olarak siler. CLI ve TUI bundan etkilenmez. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve` (ve `gitpoulpi-mcp` takma adı) bu anahtarı adlandıran bir mesajla başlamayı reddeder. Ayarlar > Ajanlar ve MCP > *MCP sunucusu*. Bir ajan sunucuyu başlattığında okunur. |
| `mcp.bind` | `"127.0.0.1:8808"` | Hiçbiri verilmediğinde `--http` ile dinlenen adres (`--http ADDR` / `--bind` kazanır). `--allow-remote` olmadıkça yalnızca loopback. Boş ya da eski `"stdio"` varsayılan anlamına gelir. Ayarlar > Ajanlar ve MCP > *MCP sunucu portu* portu düzenler ve ana makine kısmını korur. |
| `mcp.http_auth` | `true` | `--http` yalnızca `Authorization: Bearer <token>` taşıyan bir isteğe yanıt verir (`gitpoulpi mcp token` token'ı). `false` denetimi kaldırır; sunucu bu durumda stderr'e uyarı yazar ve `--allow-remote` reddedilir. Ayarlar > Ajanlar ve MCP > *HTTP kimlik doğrulaması*. |
| `mcp.tls` | `"off"` | `off`, `self_signed` (özel veri klasörünün altında bir kez üretilen bir sertifika, başlangıçta SHA-256 parmak izi yazdırılır) veya `files` (`tls_cert` ve `tls_key`). TLS açıkken sunucu TLS'yi kendisi sonlandırır ve düz bir dinleyici yoktur. Ayarlar > Ajanlar ve MCP > *TLS*. |
| `mcp.tls_cert` | `""` | `tls = "files"` ile kullanılan PEM sertifika zinciri. |
| `mcp.tls_key` | `""` | `tls = "files"` ile kullanılan PEM özel anahtar. |
| `mcp.behind_proxy` | `false` | Uç noktanın önündeki bir tünelin veya ters vekil sunucunun şifrelemeyi taşıdığını beyan edersiniz. Bu, sunucunun içinden denetlenemez; bu yüzden TLS olmadan `--allow-remote` için ayarlı olması gerekir. Vekil ile sunucu arasındaki bağlantı o ağda düz metindir. Ayarlar > Ajanlar ve MCP > *Tünel veya ters vekil sunucunun arkasında*. |
| `mcp.allow_sensitive_staging` | `false` | Yalnızca `config.toml` içinde. Kapalıyken MCP stage araçları `allow_sensitive` sunmaz ve işaretli bir dosya ekleyecek bir stage (bkz. `[privacy]`) ajana size sormasını söyleyen bir iletiyle reddedilir. Açıkken bir ajan `allow_sensitive` geçebilir. CLI ve TUI buna bağlı değildir: onlar size sorar. |

`allow_mutations`, `mutation_allowlist` ve `allow_ui` yalnızca MCP sunucusunu kapılar;
CLI sizin kendi kabuğunuzdur ve bunlarla kapılanmaz. Bkz. [MCP ve
ajanlar](mcp-and-agents.md#i̇zinler).

## `[ai]` (yerleşik YZ, varsayılan olarak kapalı)

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `ai.enabled` | `false` | Anahtar. Kapalıyken hiçbir yerde YZ ile ilgili bir şey görünmez ve hiçbir şey gönderilmez. |
| `ai.default_profile` | `"default"` | Eylemler hiçbirini belirtmediğinde kullandıkları profilin id'si. |
| `ai.global_instructions` | `""` | Her eylemin istemine eklenen metin. `${repo}`, `${uilang}`, ... kullanabilir ([YZ > İstem değişkenleri](ai.md#i̇stem-değişkenleri) bölümüne bakın); eylem başına ve depo talimatları için de aynıdır. |
| `ai.actions.<action>.profile` | `""` | Tek bir eylem için profil; boş = varsayılan. Eylemler: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. Bir çalışma alanı (`workspaces.toml`, `[workspace.ai_instructions]` ve `[workspace.ai_overrides.<action>]`) ve bir depo bu talimatlara ekleme yapabilir veya onları değiştirebilir: bkz. [YZ](ai.md#talimatlar). |
| `ai.actions.<action>.instructions` | `""` | Yalnızca o eylem için eklenen metin. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` veya `no`: bir kod inceleme taslağının yerel ajanının o çalıştırma için depo içinde çalışıp çalışmayacağı; YZ profilinin `workdir` değerini geçersiz kılar. Bir depo kendi değerini ayarlayabilir (`gitpoulpi ai review-context --repo`). Bkz. [YZ > İnceleme bağlamı](ai.md#i̇nceleme-bağlamı). |
| `ai.review.include_claude_md` | `true` | Bir kod inceleme taslağına deponun `CLAUDE.md` dosyasını ver (kök, isteğin hedeflediği dalda okunur; 200 KB'ta kesilir). |
| `ai.review.include_agents_md` | `true` | `AGENTS.md` için aynısı. |
| `ai.review.extra_file` | `""` | Bir kod inceleme taslağı için bir dosya daha: depo köküne göre bir yol, mutlak bir yol veya bir kod barındırıcısındaki dosyaya bağlantı (eşleşen entegrasyon profili üzerinden, yoksa anonim okunur). Tüm dosyalar birlikte 200 KB'ta kesilir. |
| `ai.privacy.redact_secrets` | `true` | Tarayıcının tanıdığı her gizli bilgiyi (bir token, bir özel anahtar bloğu, bir URL içindeki parola, rastgele görünen bir `password = ...` değeri) bir istek çıkmadan önce `[REDACTED:<rule>]` ile değiştirir. Kapalıyken Ayarlar > YZ kırmızı bir uyarı gösterir. |
| `ai.privacy.exclude_sensitive_files` | `true` | `privacy.sensitive_patterns` ile eşleşen her dosyanın diff'ini gönderilenin dışında bırakır. Depo klasöründe çalışan bir yerel ajan yine de dosyaları kendisi okuyabilir: bkz. [YZ > Gizlilik](ai.md#gizlilik). |
| `ai.limits.conflict_bytes` | `40000` | "Çözüm öner" bir merge çakışmasını gönderirken çakışmanın (temel, geçerli ve gelen blokları birlikte) en çok kaç bayt olabileceği. Aşılırsa GitPoulpi hata vermez: uyarır ve *Yine de gönder* (yalnızca bu istek), *Ayarı aç* ve *İptal* sunar; bir çakışma asla kesilmez. Sınır modelin değil, GitPoulpi'nin kendi korumasıdır: modeliniz yer açıyorsa artırın. 1000 ile 50000000 arasında tutulur; Ayarlar > YZ > Sınırlar'dan ayarlanabilir. Aşağıdaki öteki sınırlar da aynı şekilde çalışır ve hepsi o gruptadır. |
| `ai.limits.diff_bytes` | `200000` | Bir commit mesajı, bir açıklama, bir stash adı, bir pull request açıklaması, bir commit planı veya bir commit bölme isteğinin taşıyabileceği diff'in ve bir kod incelemesinin tüm diff'inin en çok bayt sayısı. Aşılırsa hiçbir şey sessizce kesilmez: TUI'de *YZ sınırı aşıldı* *Tümünü gönder* (yalnızca bu istek, hiçbir şey kesilmez), *Kısaltarak gönder* (sonu dışarıda kalır, eskiden olduğu gibi), *Ayarı aç* ve *İptal* sunar; CLI ve MCP kısaltır ve bunu `truncated` içinde bildirir (`--send-all` her şeyi gönderir). 1000 ile 50000000 arasında tutulur. |
| `ai.limits.review_file_bytes` | `200000` | Bir kod incelemesinde tek bir dosyanın diff'inin en çok bayt sayısı. Aşılırsa aynı soru ve aynı iki yanıt; *Kısaltarak gönder* o dosyayı görünür bir notla kısaltır. Aynı aralık. |
| `ai.limits.review_text_bytes` | `200000` | İncelenen pull request'in açıklamasının en çok bayt sayısı. Aşılırsa *Kısaltarak gönder* açıklamayı bir `[text cut]` notuyla keser. Aynı aralık. |
| `ai.limits.review_threads_bytes` | `200000` | Zaten var olan inceleme yorumları listesinin (model onları tekrarlamasın diye verilir) en çok bayt sayısı. Aşılırsa *Kısaltarak gönder* listeyi keser. Aynı aralık. |
| `ai.limits.review_context_file_bytes` | `200000` | Bir kod incelemesine verilen tek bir proje bağlam dosyasının (`CLAUDE.md`, `AGENTS.md`, ek dosya) en çok bayt sayısı. Aşılırsa *Kısaltarak gönder* dosyayı bir notla kısaltır. Aynı aralık. |
| `ai.limits.review_context_bytes` | `200000` | Tüm bağlam dosyalarının birlikte en çok bayt sayısı. Aşılırsa *Kısaltarak gönder* sınırı geçen dosyayı kısaltır ve ondan sonrakileri dışarıda bırakır. Aynı aralık. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | Taslağı hazırlanan bir yanıtın (veya issue açıklamasının) kendi metniniz dışında aldığı her şeyin en çok bayt sayısı: öğe ve konuşması. Aşılırsa önce en eski yorumlar dışarıda bırakılır ve kesinti `truncated` içinde bildirilir. Diğer bayt sınırlarıyla aynı aralık. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | Taslağı hazırlanan bir yanıta verilen tek bir depo dosyasının en çok bayt sayısı. YZ depoyu okurken kullanılır. Aynı aralık. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | Taslağı hazırlanan bir yanıta verilen depo haritasının en çok bayt sayısı. YZ depoyu okurken kullanılır. Aynı aralık. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | Taslağı hazırlanan bir yanıtın arama terimi başına tuttuğu en çok arama sonucu. YZ depoyu okurken kullanılır. 1 ile 200 arasında tutulur. |
| `ai.limits.hosting_reply_terms` | `8` | Taslağı hazırlanan bir yanıtın aradığı en çok arama terimi. YZ depoyu okurken kullanılır. 1 ile 50 arasında tutulur. |
| `ai.limits.<limit>_enabled` | `true` | Aynı adlı sınırın uygulanıp uygulanmadığı, yukarıdaki her sınır için bir anahtar (`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`): Ayarlar > YZ > Sınırlar'da sayının hemen önündeki kutu. `false`, o girdi için sınır olmadığı anlamına gelir: soru sorulmadan bütünüyle gönderilir ve hiçbir şey kesilmiş olarak bildirilmez (CLI ve MCP dahil). Sayı dosyada kalır, bu yüzden `true` aynı sınırı geri getirir. Anahtar yoksa `true` geçerlidir. |
| `ai.hosting_reply.base_prompt` | `""` | İki yazma eyleminin (`hosting_reply`, `issue_body`) temel istemi. Boşsa yerleşik istem kullanılır; buraya yazılan metin onun yerini alır, talimat düzeyleri yine ardından gelir. Ayarlar > YZ > Sunucudaki yanıtlar'da düzenlenir. |
| `ai.hosting_reply.read_repository` | `false` | "YZ depoyu okuyabilsin" seçeneğinin işaretli başlayıp başlamayacağı. Varsayılan olarak kapalı: depo yalnızca o kullanım için siz işaretlediğinizde okunur. Bir yerel ajan veya bir API profili onu o zaman [YZ bölümünde](ai.md#depo-erişimi) anlatıldığı gibi okur. |
| `ai.hosting_reply.reuse_agent_session` | `true` | Harness'i destekliyorsa, bir yerel ajanın oturumunu iki yanıt arasında korur. YZ depoyu okuyabildiğinde etkili olur. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | Bir yanıt için depodan oluşturulan bağlamın ne kadar süre yeniden kullanılacağı. 1 ile 1440 arasında tutulur. YZ depoyu okuyabildiğinde etkili olur. |
| `ai.sent_preview.<action>` | `true` | Eylem başına bir anahtar (`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): istek çıkmadan önce "Gönderilenler"i gösterir. İletişim kutusundaki "<eylem> için bir daha gösterme" `false` yazar; Ayarlar > YZ > *Göndermeden önce gönderileni göster...* onları yeniden açar. `rewrite_script` ve `rewrite_rules` kabul edilir ama etkisi yoktur: geçmişi yeniden yazma pencereleri her zaman kendi bölmesini gösterir. `worktree_name` de kabul edilir ama etkisi yoktur: yalnızca Worktree oluştur penceresine yazdığınızı ve yerel dal adlarını gönderir. |

Bir deponun kendi `[preferences.ai_review]` tablosu (`repo-state.toml` içinde, ya da klonlanmamış bir deponun girdisi
`remote-reviews.toml` içinde) aynı anahtarları alır, hepsi isteğe bağlıdır, ayrıca `no_extra_file = true`: o depo için
`ai.review.extra_file` ne derse desin ek dosya yok. Ayarlanmamış bir anahtar, ayarlanmamış bir `extra_file` ve
eksik bir `no_extra_file` genel değeri devralır; `extra_file`'ı bir dosyaya ayarlamak anahtarı temizler, tersi de öyle.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # boş = türün varsayılanı
base_url = ""           # boş = türün varsayılanı (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # API anahtarının saklandığı yer; anahtarın kendisi asla
command = ""            # yalnızca local_agent: tam program ("claude", bir takma ad, bir sarmalayıcı, bir yol)
harness = ""            # yalnızca local_agent: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; boş = `command` değerinden çıkarılır
args = []               # yalnızca local_agent, örn. ["-p", "--model", "haiku"]
run_mode = "headless"   # yalnızca local_agent: headless (varsayılan) | terminal (ajanın etkileşimli ekranı bir sanal terminalde)
terminal_args = []      # yalnızca local_agent: terminal modunun argümanları (args başsız kümeyi korur)
workdir = "default"     # yalnızca local_agent: default | dedicated | repository (default = terminal modunda özel klasör, başsız modda GitPoulpi'nin klasörü)
timeout_secs = 0        # yalnızca local_agent: ajan durdurulmadan önceki saniye; 0 = başsızda 120, terminalde 180

[ai.profiles.env]       # yalnızca local_agent, isteğe bağlı: yalnızca o süreç için ayarlanan değişkenler
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = GitPoulpi'nin kendi değişkenlerinden biri
```

`harness`, Ayarlar > YZ'nin sunduğu önerileri (başsız argümanlar, seçenekler, model
bayrağı ve listesi, ortam değişkenleri) `command` değerinden bağımsız olarak seçer; boş
olduklarında iki anahtar da dosyadan çıkarılır. Ortam değerleri asla günlüğe yazılmaz ve
gizli bilgiye benzediklerinde Ayarlar'da gizlenir.

Ayarlar > YZ, `harness`/`command`/`args`/`env` için (yaygın ajan CLI'ları; başsız
bayrakları, model bayrağı ve yararlı ortam değişkenleriyle) ve `kind`/`base_url`/`model`
için (barındırılan ve yerel HTTP sağlayıcıları) hazır ayarlar sunar; bkz.
[YZ > Yapılandırma](ai.md#yzyi-yapılandırma).

Hiç profil yoksa *Default* adlı bir profil oluşturulur. Eski `[[ai.presets]]` /
`[ai.defaults]` dosyaları yüklemede taşınır ve `[[ai.legacy_presets]]` içinde tutulur.
Geri kalan her şey: [YZ desteği](ai.md).

## `[repos]`, `[session]`

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `repos.clone_root` | `""` | Klonla iletişim kutusunun başladığı yer; boşsa `%USERPROFILE%\source\repos` ya da `~/src`. |
| `repos.clone_start_source` | `"last"` | Klonla iletişim kutusunun hangi kaynakta açıldığı: `last` (varsayılan ya da boş) = en son kapatıldığında gösterdiği kaynak, `url` = her zaman URL ile klonla, ya da bir entegrasyon profilinin kimliği (`[[integrations]]` girdisindeki `id`). Silinmiş, devre dışı bırakılmış ya da bağlı olmayan bir profil URL ile klonla'ya döner. Son kaynağın kendisi durumdur; yapılandırma klasöründeki `clone-source.toml` içinde tutulur, burada değil. |
| `repos.browse_root` | `""` | Gözat'ın açıldığı yer; boşsa son seçilen klasör, sonra ana klasör. |
| `repos.show_hidden` | `false` | Klasör seçici gizli klasörleri gösterir (`Alt+H` bunu açıp kapatır ve kaydeder). |
| `repos.show_siblings` | `false` | Klasör seçicinin sol ağacı, açık her düzeyin diğer klasörlerini de gerçek bir hiyerarşi olarak listeler (`Alt+S` bunu açıp kapatır ve kaydeder). |
| `session.per_repo_state_dir` | `"in_git_dir"` | GitPoulpi'nin bir depo hakkında hatırladıklarını (ref filtreleri, katlama durumu, kişisel iş akışı geçersiz kılması, barındırma önbelleği) nerede tuttuğu: `in_git_dir` = `<git dir>/gitpoulpi` (tüm worktree'ler paylaşır, `git status` içinde asla görünmez), `in_worktree` = `<depo>/.gitpoulpi` (bir ekibin `workflow.toml` dosyasını commit'leyebileceği tek yer), `user_data` = `<işletim sistemi veri klasörü>/repos/<ad>-<kimlik>` (Windows'ta `%APPDATA%\GitPoulpi\data`, Linux'ta `$XDG_DATA_HOME/gitpoulpi`, macOS'ta `~/Library/Application Support/GitPoulpi`). Eski `".gitpoulpi"` değeri hâlâ `in_worktree` anlamına gelir. Değiştirmek hiçbir şeyi geri taşımaz: eski bir `<depo>/.gitpoulpi` içinde bulunan veriler, ilk gerektiğinde seçilen yere taşınır. |

## `[log]` (uygulama günlüğü)

Etkinlik Günlüğü'nün "Uygulama" sekmesinin gösterdiği ve "Tanılamayı kopyala"nın alıntıladığı şey. Ayrıntılar: [Bir şey başarısız olduğunda](troubleshooting.md#bir-şey-başarısız-olduğunda).

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `log.level` | `"info"` | Kaydedilen en ayrıntılı satır: `error`, `warn`, `info`, `debug` veya `trace`. Etkinlik Günlüğü'ndeki düzey kutusu bunu değiştirir (ve buraya kaydeder). |
| `log.retention_days` | `7` | Saklanan günlük dosyası günü, bugün dahil: 1 ile 3650 arası, yani on yıl (daha büyük ya da küçük bir değer sınırlanır). Ayarlar onu hangi birimde gösterirse göstersin her zaman bir gün sayısıdır. Daha eski dosyalar GitPoulpi başlarken silinir. Bir günün dosyası ayrıca `log.max_file_mb` ile sınırlıdır, yani en kötü durum yaklaşık `2 x max_file_mb x retention_days` olur. |
| `log.retention_unit` | `"auto"` | Ayarlar'ın `log.retention_days` değerini hangi birimle gösterdiği: `days`, `weeks`, `months`, `years` veya `auto`. Yalnızca görüntüleme içindir, dosyaların ne kadar saklandığını asla değiştirmez. Bir hafta 7 gündür, bir ay 30 gündür (takvim ayı değil, böylece ne zaman uygulanırsa uygulansın aynı gün sayısı olur) ve bir yıl 365 gündür. `auto` ve bu anahtardan önce yazılmış bir yapılandırma, günü tam bölen en büyük birimi seçer (14 gün "2 hafta", 45 gün "45 gün" okunur). Günü bölmeyen bir birim (`weeks` ile `retention_days = 10`) yok sayılır ve günler gösterilir. Ayarlar iki anahtarı da yazar; daha eski bir GitPoulpi birimi yok sayar ve günü yine okur. |
| `log.max_file_mb` | `5` | Bir günün dosyası bu boyutta tek bir `.old` yedeğine döndürülür, yani bir gün hiçbir zaman bunun iki katından fazla yer kaplamaz. |
| `log.max_file_unit` | `"auto"` | Ayarlar'ın boyutu hangi birimle gösterdiği: `mib`, `gib` (1024 MiB) veya `auto`. Yalnızca görüntüleme içindir: boyut her zaman `max_file_mb` MiB'dir, 1 ile 1024 arası. |
| `log.timings` | `true` | Etkinlik Günlüğü'nün Git işlemleri sekmesi her işlemin ne kadar sürdüğünü gösterir (`Push - 123 ms`: bir depoyu açma, yenileme, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). Süreleri pencere ölçer, isteğin gönderilmesinden daemon'un yanıtına kadar, yani IPC gidiş dönüşünü de içerir. Kapalıyken süreleri ve başarılı işlemlerin girdilerini gizler. Başarısızlıklar her zaman listelenir. |
| `log.extended` | `false` | "Genişletilmiş günlükleme": Git işlemleri sekmesi arka plan işlemlerini de (durumu yoklayan periyodik yenileme, otomatik fetch) süreleriyle listeler. Bunlar her zaman uygulama günlüğüne `debug` düzeyinde yazılır. |
| `log.git_timings` | `false` | "Git sürelerini etkinlik günlüğünde göster": pencerenin her git çağrısı, onu çalıştıran arka uçla (`git2`: libgit2, libgit2'nin yapmadığı işler için arkasında sistem git'i; `system`: sistem git'i; `wsl`: WSL içindeki git), onu çalıştıran git (`system git` veya `wsl`), argümanları ve süresiyle her git süreci, süreç içindeki süre, ait olduğu işlem ve gidiş dönüş süresiyle listelenir. Her çağrı uygulama günlüğünde bir satırdır (Etkinlik Günlüğü'nün Uygulama sekmesi); Git işlemleri sekmesi her eylem için bir giriş (çağrıları) ve bir eylemden sonraki her yenileme için bir giriş alır (eylemin yanıtından yeniden çizime kadar geçen süre, bekleme, okumalar ve çizim olarak bölünmüş, ardından her okuma). Bir sürecin süresi bir sonrakinin başlangıcına kadar sayılır, bu yüzden çıktısını okumayı da kapsar. Hemen uygulanır. |
| `log.commit_count` | `"system-git"` | Durum çubuğunun `yüklenen / toplam` gösterimindeki toplamı nasıl öğrendiği. `"system-git"`, `git rev-list --count` çalıştırır (tek süreç, normal bir makinede en hızlısı: git commit-graph dosyasını okur). `"libgit2"`, süreç içinde bir libgit2 revwalk ile sayar ve hiçbir şey başlatmaz: süreç başlatmanın yavaş olduğu yerlerde bunu seçin; 50.000 commit için arka planda yaklaşık 12 ms yerine 200 ms sürer ama süreç başlatılmaz. `"off"` hiç saymaz: çubuk yalnızca yüklenen commit'leri gösterir. Hemen uygulanır. Yola göre süzülmüş bir sayım her zaman sistem git'ini kullanır. |
| `log.use_mailmap` | `true` | Her yazarı Log'da, blame'de ve dosya geçmişinde deponun `.mailmap` dosyasının (ve `mailmap.file` değerinin) adlandırdığı gibi gösterir: daemon git'ten `%aN`/`%aE` ister (sistem backend'i) ya da aynı dosyaları kendisi uygular (libgit2 backend'i), böylece yanıt aynıdır. Saklanan commit'ler değişmez ve hiçbir şey yeniden yazılmaz. Log'da yazara göre aramak gösterilen adlarla eşleşir. Hemen uygulanır; Log 2 sn'lik yoklamasında yeniden okur. |

Dosyalar, işletim sisteminin durum klasöründe `gitpoulpi-YYYY-MM-DD.log` adıyla bulunur (Linux'ta `~/.local/state/gitpoulpi/logs`; Windows ve macOS'ta `<cache>\logs`; `GITPOULPI_CONFIG_DIR` altında `<config>/cache/logs`). Token'lar, parolalar ve `Authorization` başlıkları herhangi bir şey yazılmadan önce maskelenir.

## `[search]` (çalışma alanı araması)

`gitpoulpi search` (ve MCP aracı) neye bakar. Ayrıntılar: [CLI'da çalışma alanları ve arama](cli-reference.md#çalışma-alanları-ve-arama).

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `search.commit_limit` | `200000` | Arama dizininin depo başına bellekte tuttuğu, mesajlarına bakılan commit sayısı (en yeni önce; tüm dallar, uzak dallar ve tag'ler üzerinden), her biri yaklaşık 100 bayt artı mesajı. Daha uzun bir geçmiş burada kesilir ve yanıt `partial` der. `0` commit aramasını kapatır (dallar, tag'ler, stash'ler ve worktree'ler yine aranır). Canlı okunur: bir sonraki arama değişikliğe uyar. |

## `[rewrite]` (geçmişi yeniden yazma)

`gitpoulpi rewrite` ve geçmişi yeniden yazma ekranının neyi koruduğu. Ayrıntılar: [Geçmişi yeniden yazma](history-rewrite.md).

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | Zaten gönderilmişlerse bir yeniden yazmanın dokunmadığı dallar (adlar ya da `*` ile herhangi bir metinle eşleşen desenler); çalıştırma onları açıkça listelemedikçe (`--include-protected BRANCH`; push için `--include-all-protected`; ekranda dal başına onay kutusu). Bir deponun `workflow.toml` dosyasının `protected` işaretlediği tabanlara eklenir. Bir yeniden yazmanın push'u onları aynı şekilde atlar. Bu, GitPoulpi'nin kendi korumasıdır: force push'un kabul edilip edilmeyeceğine yine barındırıcının dal koruması karar verir. Canlı okunur: bir sonraki önizleme değişikliğe uyar. |
| `rewrite.external_scripts` | `["shell"]` | Betik kuralının hangi harici betik dillerini kullanabileceği: `"shell"` (bash veya sh; PowerShell betikleri için pwsh ya da powershell), `"python"`, `"lua"` (kurulu bir Lua; yerleşik Lua her zaman açıktır ve girdi gerektirmez) değerlerinden herhangi biri. **Harici bir betik korumalı alanda değildir: sizin yetkilerinizle çalışır.** Listelenmeyen bir dil ekranda soluk görünür ve CLI, MCP ve daemon tarafından reddedilir (`scripts_disabled`). Listelenmiş olsa bile depodan ya da paylaşılan bir kural setinden gelen harici bir betik, ona güvendikten sonra çalışır (`gitpoulpi rewrite script trust DOSYA` veya ekrandaki soru); güven betiğin içerik özetine bağlıdır, bu yüzden değişen bir betik yeniden sorar. Python'u `config.toml` dosyasını düzenleyerek açın (bir liste `config set` ile ayarlanamaz): `[rewrite]` altında `external_scripts = ["shell", "python"]`. Canlı okunur. |
| `rewrite.script_timeout_ms` | `5000` | Bir harici betiğin tek bir commit'e yanıt vermek için sahip olduğu süre. Zaman aşımında tüm süreç ağacı sonlandırılır ve yeniden yazma başarısız olur (`script_failed`, commit'i belirtir); hiçbir şey taşınmamıştır. `0` varsayılan olarak okunur. Canlı okunur. |
| `rewrite.script_timeout_unit` | `"auto"` | Ayarlar'ın süre sınırını hangi birimle gösterdiği: `milliseconds`, `seconds` veya `auto`. Yalnızca görüntüleme içindir: sınır her zaman `script_timeout_ms` milisaniyedir. Ayarlar 1 ile 600000 arasını (on dakika) kabul eder; `0` yine varsayılan olarak okunur. Canlı okunur. |
| `rewrite.script_total_timeout_s` | `3600` | Bir harici betiğin tek bir geçişinin toplamda ne kadar sürebileceği. `0` varsayılan olarak okunur. Canlı okunur. |
| `rewrite.script_total_timeout_unit` | `"auto"` | Ayarlar'ın süre sınırını hangi birimle gösterdiği: `seconds`, `minutes`, `hours` veya `auto`. Yalnızca görüntüleme içindir: sınır her zaman `script_total_timeout_s` saniyedir. Ayarlar 1 ile 86400 arasını (bir gün) kabul eder; `0` yine varsayılan olarak okunur. Canlı okunur. |

## `[updates]` (daha yeni bir sürümü arama)

Başlık çubuğundaki sürüm çipinin daha yeni sürümlerle ilgili yaptığı. Ayrıntılar: [Güncellemeler](updates.md).

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"`, günde bir kez arka planda GitHub'a daha yeni bir sürüm olup olmadığını sorar ve sürüm çipini `vX.Y.Z kullanılabilir` yapar. `"auto"`, bu derleme bir sürüm arşivinden geldiyse güncellemeyi kendiliğinden indirip hazırlar de (yeniden başlatmadan önce yine sorar); başka derlemelerde `"notify"` gibi davranır. `"off"` hiç istek yapmaz. Hemen uygulanır. |
| `updates.channel` | `"stable"` | `"stable"` yalnızca tam sürümleri dikkate alır; `"prerelease"` sürüm adaylarını (`-rc.1`) da sunar. Hemen uygulanır. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | Sürümleri denetlenen github.com `sahip/ad` değeri. Bu depo özelken, github.com için saklı bir token yoksa GitHub 404 yanıtı verir (Ayarlar > Entegrasyonlar); token yoksa denetim sessizce başarısız olur ve uygulama günlüğüne bir satır yazar. |

Bir yönetici `mode`, `channel` (`release_channel` olarak) ve `repo` değerlerini, ayrıca birkaç güncelleme seçeneğini makine genelinde bir politika dosyasında veya Windows kayıt defterinde ayarlayabilir. Politikanın ayarladığı bir anahtar `config.toml` dosyasına üstün gelir ve Ayarlarda **Yöneticiniz tarafından ayarlandı** olarak görünür. Politikadaki `mode` bir üst sınırdır: daha düşük bir değer seçebilirsiniz, asla daha yüksek bir değer değil. Bkz. [Kurumsal dağıtım](enterprise-distribution.md#politika-dosyası-ve-kayıt-defteri).

## `[privacy]` (hassas dosyalar)

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | Gitignore tarzı yol kalıpları. `/` içermeyen bir kalıp dosya adıyla her derinlikte eşleşir, `/` içeren tüm yolla eşleşir (baştaki `/` onu köke sabitler); `*` ve `?` tek bir klasörün içinde kalır, `**` klasörleri aşar; bir `!` önceki bir kalıbın eşleştirdiğini yeniden serbest bırakır ve son eşleşme kazanır; büyük/küçük harf yok sayılır. stage koruması ve `ai.privacy.exclude_sensitive_files` tarafından kullanılır. |
| `privacy.staging_guard` | `true` | Bir kalıpla eşleşen ya da içeriğinde tanınan bir gizli bilgi bulunan bir dosyayı stage'lemek önce sorar (TUI), `--allow-sensitive` verilmedikçe reddedilir (CLI) ya da `mcp.allow_sensitive_staging` ajanın `allow_sensitive` geçmesine izin vermedikçe reddedilir (MCP). Her biri 1 MiB'a ve toplam 32 MiB'a kadar metin dosyaları okunur; ikili dosyalar yalnızca adıyla eşleştirilir. Bkz. [Stage'leme ve commit](staging-and-committing.md#hassas-dosyalar).

## `[conflict_prevention]` (temel dal listeleri)

Proaktif çakışma algılamanın geçerli dalın temel dalı olarak alabileceği dallar bir desen listesidir (bkz. [Merge çakışmalarını çözmek](merge-conflicts.md#çakışma-önleme)). Listeler adlandırılıp paylaşılabilir; Ayarlar > Çakışma önleme bunları düzenler.

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `conflict_prevention.default_list` | `""` | Kendi listesi olmayan bir deponun kullandığı listenin adı. Boş ya da hiçbir listede olmayan bir ad, yerleşik `**` (her dal) anlamına gelir. Her denetimde yeniden okunur, bu yüzden bir değişiklik yeniden başlatmadan açık depolara uygulanır. |
| `conflict_prevention.lists` | yok | Adlandırılmış listeler, her biri bir tablo: `[conflict_prevention.lists.release]` ve `patterns = ["origin/release/**", "!origin/release/old"]`. Boş bir `patterns` her dala izin verir. Bir listeyi düzenlemek, onu izleyen her depoya uygulanır. |

Bir deponun hangi listeyi izlediği `repo-state.toml` dosyasındadır (aşağıda). Öncelik sırası: deponun kendi desenleri, sonra izlediği adlandırılmış liste, sonra `default_list`, sonra `**`.

## `[installation]` (bu makinedeki her GitPoulpi için bir girdi)

Birkaç kurulum tek bir `config.toml` dosyasını paylaşabilir (bir paket, bir geliştirme çalışma kopyası, bir cargo derlemesi, açılmış bir arşiv). Her biri klasörüyle (16 haneli onaltılık bir kimlik) tanımlanır ve görünümünü ile adlarını `[installation.settings.<id>]` içinde tutar; böylece bir kurulumun rengi veya takma adları diğerininkini asla değiştirmez. Siz birini seçene kadar hiç kimse birincil kurulum değildir; birincil kurulum düz `GitPoulpi` başlatıcı adlarının ve eski sürümlerin okuduğu ortak `ui.logo_color`, `ui.command_alias` ve `ui.command_alias_add` anahtarlarının sahibidir. Bunu `config set` değil, GitPoulpi'nin kendisi (ve `set_installation_in_file`) yazar.

| Anahtar | Varsayılan | Değerler ve etki |
|---|---|---|
| `installation.primary` | yok | Birincil kurulumun kimliği. Yoksa: hiçbiri. |
| `installation.settings.<id>` | yok | Kurulum başına bir tablo: `path` (klasörü, taşındığında yenilenir), `kind` (`dev`, `install`, `cargo`, `portable`, `pinned`), `channel` (bilgilendirici), `name` (başlatıcı adı, `GitPoulpi (<label>)`, ilk çalıştırmada dondurulur), `desktop_name` (masaüstü programının başlatıcı adı; boş: `GitPoulpi Desktop`, başka bir kurulumda zaten varsa `GitPoulpi Desktop 2` diye numaralanır, hesaplanır ve hiç kaydedilmez), `name_with_version` (varsayılan olarak kapalı; açıkken ada `<major>.<minor>` ekler, masaüstü programı için `GitPoulpi Desktop 1.5`), `logo_color` (terminal arayüzünün ahtapot rengi), `desktop_logo_color` (masaüstü programının ahtapot rengi, onun Hakkında penceresinde veya Ayarlarında seçilir; boş: terminal rengi ilk kez değişene kadar `logo_color` rengini taşır, sonra kendi rengini korur: bir programdaki seçim diğerini asla yeniden boyamaz), `command_alias`, `command_alias_add`, `folder_menu_submenu` (boş: klasör menüsü girdisi kökte durur), `env` (boş: kendi kimliği; aynı adı paylaşan kurulumlar daemon'ları, oturumları ve geri alma geçmişini paylaşır), `mcp_bind` (boş: `mcp.bind`). Boş bir değer, birincil kurulum için `ui.*` değerine, aksi halde türün varsayılanına döner (bir geliştirme çalışma kopyası `sun` giyer). |

## `[[sequences]]`

Adlandırılmış eylem dizileri: birbiri ardına çalıştırılan palet komutlarının listesi
(örneğin Yedekleme: her şeyi stage'le, mesajı YZ ile yaz, commit et, push et). Dizi başına bir
tablo, adımları `[[sequences.steps]]` olarak.

```toml
[[sequences]]
id = "backup"                    # kısa ad: [keybindings.sequence] içindeki anahtarı ve CLI adı
name = "Backup"                  # sizin metniniz, asla çevrilmez
description = "Stage, commit with an AI message, push"   # isteğe bağlı
scope = "installation"           # installation (varsayılan) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # kurulum kimliği; scope = "installation" ile ayarlanır

[[sequences.steps]]
run = "stage_all"                # bir palet komutu kimliği

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # bir şablon: ${branch} ${date} (yyyy-mm-dd) ${time} (hh-mm) ${n} (ilk boş numara)
open_tab = true
```

| Anahtar | Anlamı |
|---|---|
| `scope` | `installation`: yalnızca kimliği `owner` olan kurulum görür. `machine`: bu `config.toml` dosyasını paylaşan her kurulum. `repo`: depoda `.gitpoulpi/sequences.toml` içinde saklanır (aynı `[[sequences]]` biçimi), yalnızca orada görünür ve yalnızca o dosyaya güvendikten sonra, çünkü işlenmiş bir dosya başkasının komutlarıdır. |
| `steps[].run` | Bir palet komutu kimliği, `[keybindings.palette]` içinde gösterilen snake_case ad. Yalnızca sabit bir izin listesi kabul edilir: stage'leme, commit, stash push, yeni dal / tag, fetch, pull, push (ve hepsine push, hepsini pull, tag'leri push varyantları), YZ mesajı ve commit composer komutları, worktree oluşturma, bir sekme veya terminal açma ve lease ile force push. Yıkıcı komutlar (at, reset, silmeler, worktree kaldırma, stash drop, geçmiş yeniden yazma, çıkış, Ayarlar) ve diğer diziler adım olamaz. Bu sürümün bilmediği bir adım dosyada korunur ve bildirilir. |
| `steps[].pause` | `default`: adım girdi gerektirdiğinde olağan iletişim kutusunda durur. `always`: öncesinde durur ve devam etmeyi sorar. `never`: asla durmaz; adım bu durumda iletişim kutusunun soracağı seçenekleri ister (yeni bir dal veya worktree için bir `name`). Lease ile force push `never` olamaz. |
| `steps[].options` | Adım başına yanıtlar: `name` (yeni dal, tag, worktree), `branch` (seçilen daldan worktree), `open_tab` (yeni worktree'yi bir sekmede aç), `message` (commit), `label` (Şurada aç girişi), `profile` (ajan profili). |
| en çok 32 adım | Bir dizinin 1 ile 32 arasında adımı vardır. |

Bir dizideki veya adımdaki bilinmeyen anahtarlar, GitPoulpi dosyayı yeniden yazarken korunur.
Görebildiğiniz diziler arasındaki yinelenen kimlikler bildirilir. Birini
`[keybindings.sequence] <id> = "<chord>"` ile bağlayın, örneğin
`backup = "Ctrl+G b"`.
