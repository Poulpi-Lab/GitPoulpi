[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · [한국어](../ko/config-reference.md) · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · **Türkçe** · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# Yapılandırma başvurusu

Hangi yapılandırma dosyasının neyi tuttuğu, dosyaların nerede olduğu ve bir değerin nasıl seçildiği. Her anahtar, varsayılan değeri ve ne yaptığı kendi dosyasının sayfasındadır: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md) ve [`desktop.toml`](desktop-toml.md). Bir dosyayı elle
düzenlemeniz nadiren gerekir: [Ayarlar ekranı](settings.md) (`Ctrl+,`) siz bir şeyleri
değiştirdikçe onları yazar, `gitpoulpi config set` de öyle.

## İki dosya: `config.toml` ve `tui.toml`

Ayarlar aynı klasördeki iki dosyada durur.

| Dosya | İçeriği |
|---|---|
| `config.toml` | GitPoulpi'yi kullanmanın her yolunda ortak olan her şey: depolar, hesaplar ve entegrasyonlar, git davranışı, YZ, MCP, güncellemeler, kurulumlar, dış araçlar ve [`config.toml` içinde `[ui]`](config-toml.md#configtoml-içinde-ui) altında listelenen az sayıdaki `[ui]` anahtarı. |
| `tui.toml` | Terminal arayüzünün arayüz ayarları: `[ui]` anahtarlarının çoğu (tema, yerleşim, sütunlar, diff ve resim görünümü, dil, fare ve terminal seçenekleri, ...), tüm `[keybindings]` tablosu ve `merge.side_by_side_min_width`. [`tui.toml` içinde `[ui]`](tui-toml.md#tuitoml-içinde-ui), [`[keybindings]`](tui-toml.md#keybindings) ve [`[merge]`](tui-toml.md#merge) altında listelenirler. |

[GitPoulpi Desktop](desktop.md) aynı klasörde üçüncü bir dosyaya, [`desktop.toml`](desktop-toml.md) dosyasına sahiptir:
her arayüze özgü `[ui]` anahtarlarının ve `[keybindings]` tablosunun kendi kopyası, artı kendine ait birkaç
anahtar (pencere boyutu, yakınlaştırma, menü çubuğu). `tui.toml` dosyasını asla okumaz ve yazmaz. Bkz.
[Ayarlar: bir ortak dosya, her arayüz için bir dosya](desktop.md#ayarlar-bir-ortak-dosya-her-arayüz-için-bir-dosya).

- **`tui.toml` nasıl ortaya çıkar.** GitPoulpi onu kendiliğinden, `config.toml` içinde
  bulunan arayüz ayarlarının bir kopyası olarak oluşturur: terminal arayüzü başladığında ve
  `config.toml` varsa ya da bir arayüz ayarının ilk değişikliğinde.
  `config.toml` bundan asla değiştirilmez.
- **Var olduktan sonra, sahip olduğu anahtarlar için tek kaynaktır.** Onun anmadığı bir
  anahtar, eski bir `config.toml` dosyasının hâlâ taşıyor olabileceği değeri değil,
  varsayılanını alır. Böyle bir anahtarı sıfırlamak için onu `tui.toml` içinden kaldırın.
- **Daha eski bir GitPoulpi** bunun yanına kuruluysa kendi tam `config.toml` dosyasını
  okumayı sürdürür. Eski sürümde sonradan değiştirilen bir ayar yenisi tarafından
  alınmaz, tersi de öyle.
- **Bir anahtarın hangi dosyada olduğu.** `gitpoulpi config get <key>` dosyayı JSON
  alanı `file` içinde yazdırır (`--json` ile), `gitpoulpi config set <key> <value>` ona
  yazar ve `gitpoulpi config path` `path` (`config.toml`) ile `tui_file` (`tui.toml`)
  değerlerini yazdırır. `gitpoulpi config get`, `set` ve `GITPOULPI_UI_*` değişkenleri
  anahtarı hangi dosya tutarsa tutsun aynı anahtar adlarını (`ui.theme`) korur; bir
  değişken yine de iki dosyaya da baskın gelir.
- **Kurulumlar.** Birincil olmayan bir kurulumun görünümü, `config.toml` içindeki
  kendi `[installation.settings.<id>]` girdisinde kalır (bkz.
  [`[installation]`](config-toml.md#installation-bu-makinedeki-her-gitpoulpi-için-bir-girdi)).

## Nerede bulunur ve bir değer nasıl seçilir

| | |
|---|---|
| Dosya | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS) ve yanındaki `tui.toml` ile `desktop.toml`. `gitpoulpi config path` bunları yazdırır. |
| Başka bir klasör | `GITPOULPI_CONFIG_DIR=<dir>` tüm yapılandırma klasörünü (dosyaları, `sessions/` klasörünü, daemon port dosyalarını) taşır: taşınabilir bir kurulum, bir test ya da kendi ayarlarınızdan uzak tutulan bir ajan için. |
| Öncelik | yerleşik varsayılan, sonra `config.toml` (sahip olduğu anahtarlar için `tui.toml`), sonra `GITPOULPI_*` değişkeni, sonra bir komut satırı bayrağı. En yüksek olan kazanır. Yanlış bir değer (dosyada yanlış yazılmış bir seçenek, hatalı bir değişken) bir hatadır, asla sessizce yok sayılmaz. |
| Değişkenler | Anahtarı büyük harfe çevirin ve noktaları alt çizgiye dönüştürün: `general.auto_prune` anahtarı `GITPOULPI_GENERAL_AUTO_PRUNE` olur. Yalnızca GitPoulpi'nin gerçekten okuduğu anahtarlar için ([`config.toml`](config-toml.md) ve [`tui.toml`](tui-toml.md) sayfalarında *kullanılmıyor* olarak işaretlenenler ve `ui.log_columns_hidden` gibi listeler için değil). |
| Bayraklar | `--backend git2\|system`, o komutun başlattığı bir daemon'ın ana git arka ucunu (`git_backend.main`) dosyalar ne derse desin belirler. |
| Token'lar ve anahtarlar | Asla bu dosyada değil. Barındırma token'ları ve YZ API anahtarları sisteminizin kimlik bilgisi yardımcısına (Git Credential Manager, libsecret / `pass`, Keychain) gider; dosya yalnızca bir başvuru (`token_ref`) tutar. Yardımcı yoksa bir token'ı kaydetmek bir mesajla başarısız olur ve token yalnızca oturum boyunca kalır. |

```
gitpoulpi config path                          # dosya ve henüz var olup olmadığı
gitpoulpi config get general.auto_stash        # değer, geldiği katman (default/file/env/flag) ve onu bir şeyin okuyup okumadığı
gitpoulpi --json config get ui                 # bütün bir bölüm
gitpoulpi config set general.auto_stash always # şemaya karşı denetlenir, sonra yazılır
```

`config set` dosyayı seyrek tutar (yalnızca birinin ayarladığı anahtarlar) ve söz
edilmeyen anahtarları korur, ancak yorumları siler. Listeleri ve tüm tabloları reddeder,
`keybindings.*` hariç (boşlukla ayrılmış birden çok tuş dizisi; boş değer atamayı kaldırır).
`[[profiles]]`, `[[integrations]]` ve `[[ai.profiles]]` tablolarını Ayarlar'da ya da elle
düzenleyin.

## Depo başına ayarlar: `.gitpoulpi/repo-state.toml`

Deponun içinde tutulur; klasör kendini yok sayar (`*` içeren bir `.gitignore`), bu yüzden
asla bir değişiklik olarak görünmez. TUI ve CLI tarafından yazılır; nadiren düzenlersiniz.

| Anahtar | Nedir | Nasıl ayarlanır |
|---|---|---|
| `[preferences] encoding` | Burada `git.default_encoding` değerini geçersiz kılar | Ayarlar > Git ve Kodlama |
| `[preferences] lfs_enabled` | Burada `git.lfs_enabled` değerini geçersiz kılar | Ayarlar > Git ve Kodlama |
| `[preferences.git_backend]` | `main` ve `[preferences.git_backend.operations]`: bu deponun kendi git arka ucu seçimleri, [`[git_backend]`](config-toml.md#git_backend-git-işini-hangi-uygulama-yapar) yapısında; genel olanlara üstün gelir | Ayarlar > Git ve Kodlama (**Git arka ucu**, ana olan) |
| `[preferences] profile` | Burada commit'leri imzalayan `[[profiles]]` id'si; yoksa `general.active_profile` | araç çubuğunun profil açılır listesi, **Depo: Profili Değiştir...** |
| `[preferences] autocrlf`, `eol` | *Henüz kullanılmıyor* | Ayarlar > Git ve Kodlama |
| `[preferences] push_after_commit` | Her commit sonrasında dalı upstream'ine push eder (yokken kapalı) | Ayarlar > Depoya özel ayarlar > Commit |
| `[preferences] skip_hooks_by_default` | Commit formundaki Hook'ları atla işaretli başlar (yokken kapalı) | Ayarlar > Depoya özel ayarlar > Commit |
| `[preferences] squash_merge` | Yerel bir dal merge'ü squash yapar: stage'ler, merge commit'i yok (yokken kapalı) | Ayarlar > Depoya özel ayarlar > Merge seçenekleri |
| `[preferences] template_apply`, `template_strip_comments` | Boş bir commit formunu şablonla önceden doldur; commit sırasında `#` yorum satırlarını kaldır (ikisi de yokken kapalı) | Ayarlar > Depoya özel ayarlar > Mesaj şablonu |
| `[preferences] conflict_detection` | Bu depo için proaktif çakışma algılama; yokken `general.conflict_detection` izlenir | Ayarlar > Depoya özel ayarlar > Çakışma önleme |
| `[preferences] conflict_base_branches` | Deponun kendi Temel dallar desenleri, satır başına bir tane (hâlâ **Kendi listesi** olarak kullanılır) | Ayarlar > Depoya özel ayarlar > Çakışma önleme |
| `[preferences] conflict_base_source` | Temel dalların nereden geldiği: `default` (genel varsayılan liste), `list` (`conflict_base_list`) veya `own` (`conflict_base_branches`). Yokken: varsa kendi desenleri, yoksa varsayılan | Ayarlar > Depoya özel ayarlar > Çakışma önleme |
| `[preferences] conflict_base_list` | Kaynak `list` olduğunda bu deponun izlediği `[conflict_prevention.lists.<ad>]`; silinmiş bir liste varsayılana döner | Ayarlar > Depoya özel ayarlar > Çakışma önleme |
| `commit-template.txt` (`repo-state.toml` dosyasının yanında bir dosya) | Commit şablonu; git'in `commit.template` ayarı ona işaret eder | Ayarlar > Depoya özel ayarlar > Mesaj şablonu |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: bu deponun YZ talimatları | Ayarlar > Depoya özel ayarlar > YZ |
| `[preferences.ai_overrides.<action>]` | Burada tek bir eylem için `profile`, `instructions` | Ayarlar > Depoya özel ayarlar > YZ |
| `default_remote` | Tek tıklamalı Push/Pull/Fetch'in kullandığı uzak depo | uzak depo menüsü, `gitpoulpi remote default <name>` |
| `hosting_integration` | Buraya sabitlenen `[[integrations]]` profili | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | PR / issue listelerinin okuduğu sağlayıcı projesi, `{ integration, project, filter }` olarak. `filter` isteğe bağlıdır: liste sorgusuna AND ile eklenen, sağlayıcıya özgü ek bir koşul (bir Jira JQL parçası, bir Azure WIQL koşulu, Trello liste adları); GitHub ve GitLab bunu yok sayar. | kenar çubuğu bölümleri, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | Burada `git.merge_fast_forward` değerini geçersiz kılar: `never`, `allowed` ya da `only` | Ayarlar > Depoya özel ayarlar > Merge seçenekleri |
| `[preferences] default_push_targets` | Yeni bir dalın da push ettiği uzak depolar; dal ilk kez bir upstream edindiğinde dala kopyalanır | Ayarlar > Depoya özel ayarlar > Git ve kodlama; bkz. [Birden çok uzak depo](multiple-remotes.md) |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | `[ai.review]` ve `[ai.hosting_reply]` anahtarlarının bu depoya özgü değerleri; olmayan anahtarlar genel değerleri devralır | Ayarlar > Depoya özel ayarlar > YZ |
| `hosting_post_as`, `hosting_identity` | Bu depoda barındırıcıya gönderdiğiniz mesajların altında yayımlandığı ad (`general.hosting_post_as` değerini geçersiz kılar) ve hiçbiri ayarlı değilken GitPoulpi'nin bir bot token'ıyla gönderilen ilk mesajdan öğrendiği oturum adı | Ayarlar > Depoya özel ayarlar > SSH ve kimlik bilgileri; bkz. [Konuşmalar](conversations.md#şu-adla-gönderme) |
| `assignment_blocked` | Bu deponun issue'larında ve pull request'lerinde GitPoulpi'den hiçbir atama yapılamaz | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | İş akışı olmayan bir barındırıcıda issue panosunun sütunları olan etiketler, pano sırasıyla | panonun **Sütunlar** düğmesi |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | Her konuşmada en son okuduğunuz yer (gerisi okunmamıştır), sistem olaylarının gösterilip gösterilmediği ve bu kurulumun gönderdiği yorumlar (bir botun düzenleyebileceği ya da silebileceği olanlar) | konuşma görünümü yazar |
| `reviews` | Uygulama içi incelemenin istek başına yerel durumu: bekleyen yorumlar, görüldü işaretli dosyalar | inceleme görünümü yazar |
| `ref_visibility` | Gizlenen / solo edilen ref'ler | Refs kenar çubuğu, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | Grafikten bütünüyle gizlenen uzak depolar (tüm dallar, sonradan fetch edilenler de) | uzak deponun ⊙ işareti ve menüsü, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | Daraltılmış kenar çubuğu bölümleri ile dal ve tag klasörleri. `[folds]` ayrıca `status_folders` (Unstaged / Staged dosya ağaçlarının daraltılmış klasörleri) ve `commit_folders` (bir commit'in değişen dosyalar ağacının daraltılmış klasörleri, her commit için aynı) tutar; her biri 500 yolla sınırlıdır, en eskisi önce atılır | kenar çubuğu, dosya ağaçları |
| `pending_auto_stash` | GitPoulpi'nin yaptığı ve henüz geri koymadığı bir stash | daemon tarafından yazılır; bkz. [Otomatik stash](log-and-history.md#otomatik-stash) |

## Diğer ortam değişkenleri

| Değişken | Etki |
|---|---|
| `GITPOULPI_CONFIG_DIR` | Yapılandırma klasörü (yukarıya bakın). |
| `GITPOULPI_TOKEN_<ID>` | `<ID>` profili için bir barındırma token'ı, saklanan token'ın üzerinde (CI, tek seferlik kullanım). |
| `GITPOULPI_GIT` | Çalıştırılacak `git` çalıştırılabilir dosyası (varsayılan: `PATH` üzerindeki `git`; Windows'ta Git for Windows'un `cmd\git.exe` kısayolunun ardındaki gerçek `mingw64\bin\git.exe`, bu çağrı başına bir işlem tasarruf ettirir). |
| `GITPOULPI_LANG=fr` | Arayüz dili, `ui.language` değerinin üzerinde (herhangi bir `ui.language` değeri; `qps` çevirmenler için sahte bir yerel ayardır). Bilinmeyen ya da boş bir değer yok sayılır. |
| `GITPOULPI_TERMINAL_IMAGE=off` | Yapılandırma ne derse desin hiç resim yok. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | Resim çözünürlüğü ipuçları (piksel cinsinden hücre boyutu; aşırı örnekleme, varsayılan 2, `1` CPU tasarrufu sağlar). |
| `GITPOULPI_NO_BROWSER=1` | Hiçbir zaman bir web tarayıcısı başlatma (URL yine gösterilir). |
| `GITPOULPI_TIMING=1` | İstek sürelerini geçici klasördeki `gitpoulpi-timing.log` dosyasına yazar (performans raporları). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | TUI bir hatayla çıktıktan sonra Enter'ı bekleme. |
