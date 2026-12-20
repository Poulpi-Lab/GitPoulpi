[English](../installation.md) · [Čeština](../cs/installation.md) · [Deutsch](../de/installation.md) · [Español](../es/installation.md) · [Français](../fr/installation.md) · [Italiano](../it/installation.md) · [日本語](../ja/installation.md) · [한국어](../ko/installation.md) · [Nederlands](../nl/installation.md) · [Polski](../pl/installation.md) · [Português (Brasil)](../pt-BR/installation.md) · [Português (Portugal)](../pt-PT/installation.md) · **Русский** · [Svenska](../sv/installation.md) · [Türkçe](../tr/installation.md) · [Українська](../uk/installation.md) · [简体中文](../zh-CN/installation.md)

# Установка

GitPoulpi - это одна программа, `gitpoulpi`. Без подкоманды она открывает терминальный интерфейс; с подкомандой это интерфейс командной строки (`--json` для скриптов); `gitpoulpi mcp serve` - MCP-сервер для ИИ-агентов (см. [MCP и агенты](mcp-and-agents.md)). Рядом с ней в архиве лежит `gitpoulpi-updater`, отдельная небольшая программа, которая обновляет установку (см. [Обновления](updates.md)).

Для совместимости в архиве есть ещё три небольшие прокладки, которые лишь запускают `gitpoulpi`: `gitpoulpi-tui` (открывает интерфейс; в одном из следующих выпусков будет удалена), `gitpoulpi-mcp` (запускает MCP-сервер; остаётся на всю линейку 1.x, поэтому существующие настройки агентов продолжают работать) и `gitpoulpi-launch` (её запускают ярлыки, чтобы показать уже открытое окно GitPoulpi, `gitpoulpi launch`; в Windows у неё нет окна консоли, поэтому щелчок никогда не вызывает его мигания). Всё устанавливается, обновляется и удаляется вместе.

[GitPoulpi Desktop](desktop.md) - это тот же GitPoulpi в собственном нативном
окне, для тех, кто предпочитает графическую среду рабочего стола. Он выходит в
тех же выпусках, с той же версией и по тем же каналам: см.
[GitPoulpi Desktop](#gitpoulpi-desktop) ниже.

## Что вам нужно

- **Системный `git`** в вашем `PATH`. GitPoulpi использует libgit2 для большинства
  операций, а ваш `git` для остальных.
  Нужна версия **2.34 или новее**. В macOS подходит `git` из Apple Command Line Tools, а также из Homebrew.
- **Терминал** с поддержкой мыши. kitty, Ghostty, WezTerm, Rio и iTerm2 (а также Windows Terminal, foot и Tabby через sixel) рисуют граф
  commit'ов как изображения. Другие терминалы (консоль Windows, zellij, screen и
  большинство остальных) показывают символьный граф. См.
  [Выбор терминала](terminals.md) и [Мультиплексоры](multiplexers.md).
- Шрифт **Nerd Font** или шрифт с эмодзи для значков на панели инструментов и в
  боковой панели.
- По желанию: **`git-lfs`** 3.0 или новее для репозиториев Git LFS. Без него
  файлы LFS показываются как небольшие файлы-указатели, и GitPoulpi объясняет
  почему. Как его установить, см. в [Git LFS](lfs.md).
- По желанию: **credential helper** (Git Credential Manager, libsecret, `pass`,
  Keychain) для хранения токенов хостингов и ключей API ИИ. См.
  [Хостинги и трекеры задач](hosting-integration.md).

## Из архива релиза

Архив релиза называется `gitpoulpi-<version>-<target>.zip` (Windows) или
`.tar.gz` (Linux, macOS), рядом с ним лежит файл `.sha256`. Сверьте архив с
файлом `.sha256`, распакуйте его и поместите исполняемые файлы
(`gitpoulpi`, `gitpoulpi-updater` и прокладки `gitpoulpi-tui`, `gitpoulpi-mcp` и `gitpoulpi-launch`) в папку из
вашего `PATH` (оставьте `gitpoulpi-updater` и маркер `.gitpoulpi-dist` рядом с
ними: маркер гласит `channel=archive`, так что сборка может обновлять себя, см.
[Обновления](updates.md)). `INSTALL.txt` в архиве описывает те же шаги.

### Проверка скачанного файла

Каждый файл выпуска подписан ключом проекта [minisign](https://jedisct1.github.io/minisign/), и GitPoulpi сам проверяет эту подпись перед установкой обновления. Для файла, скачанного вручную, подпись лежит рядом в файле `.minisig`. Открытый ключ (идентификатор ключа `B461FFCBF6F6A4F2`) закоммичен в репозитории как `packaging/minisign.pub`:

```
untrusted comment: minisign public key B461FFCBF6F6A4F2
RWTypPb2y/9htNMSQTZUXq/V/RpK04Y9Ca5ub3SgALrpMbywtSM1UAoL
```

```
minisign -Vm gitpoulpi-<version>-<target>.tar.gz -P RWTypPb2y/9htNMSQTZUXq/V/RpK04Y9Ca5ub3SgALrpMbywtSM1UAoL
```

Прочтите доверенный комментарий, который выводит команда: он должен быть `file:<имя файла> version:<ожидаемая вами версия>`. Подпись, которая верна, но называет другой файл или другую версию, не является подписью вашего файла.

Если выпуск собран с аттестациями происхождения сборки (переменная репозитория `ATTESTATIONS`), GitHub CLI проверяет, где файл был собран:

```
gh attestation verify gitpoulpi-<version>-<target>.tar.gz --repo <owner>/gitpoulpi
```

Файл `.sha256` лишь выявляет повреждённую загрузку. Подпись - это то, что показывает, что файл принадлежит проекту.

## С установщиком

К каждому выпуску прилагается установщик для каждой ОС. Оба делают одни и те же
выборы (ярлыки, PATH, псевдоним команды вроде `gp`), вызывая сам установленный
`gitpoulpi` - тот же код, что стоит за Настройки > Лаунчер, поэтому то,
что настроил установщик, и то, что показывают Настройки, всегда совпадает.

### Windows: `gitpoulpi-<version>-x86_64-pc-windows-msvc-setup.exe`

Первый диалог спрашивает, для кого установка:

| Выбор | Куда | Права администратора | Что это значит для обновлений |
|---|---|---|---|
| **Только для меня** (по умолчанию) | `%LOCALAPPDATA%\Programs\GitPoulpi` | не нужны | GitPoulpi заменяет собственные файлы: **Обновить и перезапустить** в [панели обновлений](updates.md), без запроса. |
| **Для всех пользователей** | `Program Files\GitPoulpi` | один запрос при установке | Каждое обновление просит подтверждение администратора (запрос Windows), а сеансы GitPoulpi других пользователей на компьютере сначала закрываются. |

Тот же выбор работает и без диалога: `gitpoulpi-<version>-...-setup.exe /CURRENTUSER` или `/ALLUSERS`.

Флажки: ярлык в меню «Пуск», ярлык на рабочем столе, добавление в PATH. На отдельной странице спрашивается **псевдоним команды**: по умолчанию `gp`, можно любое имя, пусто - без псевдонима (`/ALIAS=name` или `/ALIAS=` в командной строке). В PowerShell `gp` уже занят командой `Get-ItemProperty`, поэтому там выберите другое имя или пользуйтесь `gitpoulpi`.

Установщик копирует исполняемые файлы (включая `gitpoulpi-updater`, небольшую программу, которая подменяет файлы во время обновления) и маркер `.gitpoulpi-dist`. Маркер записывает, как был установлен GitPoulpi (`inno-user` или `inno-machine`), и именно это панель обновлений показывает как **Установлено через**. Повторный запуск установщика сохраняет ваш выбор (область, ярлыки, псевдоним).

Удаляйте через Параметры Windows > Приложения: запускается `gitpoulpi uninstall` (псевдоним, записи PATH, ярлыки), затем файлы удаляются, включая остатки `.old` от обновления. Ваши настройки и репозитории остаются.

### Linux и macOS: `install.sh`

```
curl -fsSL https://github.com/Poulpi-Lab/GitPoulpi/releases/latest/download/install.sh | sh
```

Скрипт выбирает архив для вашей ОС и процессора, сверяет его `.sha256`, ставит (канал `archive`: GitPoulpi обновляет себя на месте) в
`~/.local/opt/gitpoulpi` и связывает `gitpoulpi` (без подкоманды он открывает терминальный интерфейс) и `gitpoulpi-mcp` (прокладку) ссылками в
`~/.local/bin`. Root не нужен, за пределами домашней папки ничего не
затрагивается. Без `--yes` он спрашивает про псевдоним (по умолчанию `gp`), PATH
и ярлыки.

| Флаг | Действие |
|---|---|
| `--prefix DIR` | Поставить файлы программы в `DIR` (абсолютный путь). |
| `--version X.Y.Z` | Поставить этот выпуск вместо последнего. |
| `--archive FILE` | Взять локальный архив; рядом должен лежать `FILE.sha256` (`--no-verify` это пропускает). Сеть не используется. |
| `--alias NAME` / `--no-alias` | Сделать так, чтобы `NAME` запускал GitPoulpi (`gitpoulpi alias create`), либо без псевдонима. |
| `--no-path` | Не добавлять GitPoulpi в PATH новых оболочек (иначе выполняется `gitpoulpi path add`). |
| `--desktop` | Создать также ярлыки в меню приложений и на рабочем столе. |
| `--yes` | Ничего не спрашивать: действуют флаги и значения по умолчанию (псевдоним `gp`, PATH да, ярлыки нет). |
| `--uninstall` | Выполнить `gitpoulpi uninstall`, затем удалить ссылки и папку. |

Для поиска последнего выпуска репозиторий должен быть открытым; для закрытого
скачайте архив в браузере и используйте `--archive`.

## Через менеджер пакетов

Каждый канал ниже записывает рядом с программами один и тот же маркер `.gitpoulpi-dist` со своим именем канала. GitPoulpi читает его, чтобы знать, кто владеет обновлениями: ими владеет менеджер пакетов, поэтому GitPoulpi никогда не подменяет файлы у него за спиной. Панель обновлений (щёлкните по версии в строке заголовка) тогда выполняет собственную команду менеджера пакетов или показывает её, чтобы вы могли скопировать. См. [Обновления](updates.md).

| Канал | Установка | Примечания |
|---|---|---|
| **Chocolatey** (Windows) | `choco install gitpoulpi` | Устанавливает для всех пользователей, поэтому обновления просят подтверждение администратора. |
| **Scoop** (Windows) | `scoop bucket add gitpoulpi https://github.com/Poulpi-Lab/scoop-gitpoulpi`, затем `scoop install gitpoulpi` | Для пользователя, права администратора не нужны. |
| **Homebrew** (macOS, Linux) | `brew install Poulpi-Lab/gitpoulpi/gitpoulpi` | Tap называется `Poulpi-Lab/homebrew-gitpoulpi`. |
| **apt** (Debian, Ubuntu) | см. [репозиторий apt](#apt-debian-и-ubuntu) | Подписанный репозиторий; `.deb` также прилагается к каждому выпуску. |
| **MSI** (Windows, управляемая) | `msiexec /i gitpoulpi-<version>-x86_64-pc-windows-msvc.msi /qn` | Для администраторов: для всех пользователей, без обновлений из приложения. См. [Корпоративное распространение](enterprise-distribution.md#msi-с-intune-или-групповой-политикой). |
| **cargo** | `cargo binstall gitpoulpi-cli` | Скачивает архив выпуска вместо компиляции. |
| **cargo, из crates.io** | `cargo install --locked gitpoulpi-cli` | Компилирует; нужен набор инструментов Rust. Устанавливает `gitpoulpi`, который без подкоманды открывает терминальный интерфейс, а также служит MCP-сервером (`gitpoulpi mcp`). |
| **cargo, из исходников** | `cargo install --locked --git https://github.com/Poulpi-Lab/GitPoulpi --tag releases/v<version> gitpoulpi-cli` | Компилирует; нужен набор инструментов Rust. |
| **Docker** | `docker pull poulpilab/gitpoulpi` | См. [Запуск в Docker](docker.md). |

Названия выше - те, в которые публикует процесс выпуска (см. [Выпуск версий](../../developer/releasing.md)): канал, который ещё не заработал, отвечает «не найдено», а архив выпуска или установщик работают всегда.

Действует собственная обработка PATH менеджера пакетов: Chocolatey, Scoop и Homebrew сами добавляют программы в PATH, и ни один из них не создаёт псевдоним `gp` (выполните `gitpoulpi alias create gp` или Настройки > Лаунчер).

### apt (Debian и Ubuntu)

```
sudo install -d /etc/apt/keyrings
curl -fsSL https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi-archive-keyring.gpg | sudo tee /etc/apt/keyrings/gitpoulpi.gpg >/dev/null
sudo curl -fsSL -o /etc/apt/sources.list.d/gitpoulpi.sources https://poulpi-lab.github.io/apt-gitpoulpi/gitpoulpi.sources
sudo apt update && sudo apt install gitpoulpi
```

Репозиторий поддерживает `amd64` и `arm64` и подписан ключом, принадлежащим проекту. Программы устанавливаются в `/usr/lib/gitpoulpi` со ссылками в `/usr/bin`. Пакет зависит от `git` и рекомендует `git-lfs`. Без репозитория установите `.deb` выпуска командой `sudo apt install ./gitpoulpi_<version>_<arch>.deb`: тогда GitPoulpi скажет вам самому скачать следующий `.deb`, потому что команды `apt` он предлагает, только если находит репозиторий в `/etc/apt/sources.list.d/gitpoulpi.*`.

## GitPoulpi Desktop

Каждый выпуск также содержит GitPoulpi Desktop, нативное окно, в виде отдельного пакета с именем
`gitpoulpi-desktop`. Он собирается для Windows x86_64, Linux x86_64 и macOS (Apple silicon и Intel);
сборки для Linux arm64 нет. Его архив и каждый пакет содержат окно (`gitpoulpi-desktop`) и копию
каждой программы терминального продукта (`gitpoulpi` и остальные), которую окно использует для своего
фонового процесса, своих лаунчеров и своих обновлений. Два продукта устанавливаются рядом: у каждого
своя папка, своя запись для удаления и свои обновления, а настольные пакеты никогда не добавляют свой
`gitpoulpi` в PATH, поэтому ваша оболочка по-прежнему запускает `gitpoulpi` терминальной установки.
Нужно [то же](#что-вам-нужно), кроме терминала и Nerd Font.

| Канал | Установка | Примечания |
|---|---|---|
| **Архив выпуска** | `gitpoulpi-desktop-<version>-<target>.zip` (Windows) или `.tar.gz`, с его `.sha256` и `.minisig` | Linux: программы в корне, пункт меню и значки в `share/`. macOS: пакет приложения `GitPoulpi Desktop.app`. Шаги описаны в `INSTALL.txt`. |
| **Установщик Windows** | `gitpoulpi-desktop-<version>-x86_64-pc-windows-msvc-setup.exe` | Те же варианты, что у терминального установщика (только для меня или для всех пользователей, `/CURRENTUSER`, `/ALLUSERS`), ярлык в меню «Пуск» по умолчанию, по желанию ярлык на рабочем столе и запись в PATH, без псевдонима. Устанавливает в папку `GitPoulpi Desktop` внутри `%LOCALAPPDATA%\Programs` или `Program Files`. |
| **MSI** (Windows, управляемая) | `msiexec /i gitpoulpi-desktop-<version>-x86_64-pc-windows-msvc.msi /qn` | Для всех пользователей, пункт меню «Пуск» для всех пользователей, `ADDTOPATH=1` добавляет папку в PATH (по умолчанию выключено), те же свойства политики обновлений, что у терминального MSI. |
| **`install.sh`** (Linux, macOS) | `curl -fsSL https://github.com/Poulpi-Lab/GitPoulpi/releases/latest/download/install.sh \| sh -s -- --product desktop` | Linux: `~/.local/opt/gitpoulpi-desktop`, ссылка `~/.local/bin/gitpoulpi-desktop` и, если вы не откажетесь, пункт в меню приложений. macOS: `~/Applications/GitPoulpi Desktop.app`. `--product desktop --uninstall` удаляет его. |
| **Chocolatey** | `choco install gitpoulpi-desktop` | Запускает настольный установщик для всех пользователей. |
| **winget** | `winget install GitPoulpi.GitPoulpiDesktop` | Запускает настольный установщик. |
| **Scoop** | `scoop install gitpoulpi/gitpoulpi-desktop` (после `scoop bucket add gitpoulpi ...`, как выше) | Ярлык в меню «Пуск»; shim получает только `gitpoulpi-desktop`. |
| **Homebrew** (macOS) | `brew install --cask Poulpi-Lab/gitpoulpi/gitpoulpi-desktop` | Cask в том же tap. Приложение не подписано сертификатом Developer ID: cask сам снимает с него флаг карантина. |
| **apt** (Debian, Ubuntu, amd64) | `sudo apt install gitpoulpi-desktop` из [репозитория apt](#apt-debian-и-ubuntu) | Программы в `/usr/lib/gitpoulpi-desktop`, ссылка `/usr/bin/gitpoulpi-desktop`, пункт меню и значки. `.deb` также прилагается к каждому выпуску. |
| **AUR** (Arch) | `yay -S gitpoulpi-desktop-bin` | Из архива выпуска; та же структура, что у `.deb`. |
| **cargo, из crates.io** | `cargo install --locked gitpoulpi-desktop` | Компилирует; нужен набор инструментов Rust. Устанавливает только `gitpoulpi-desktop`, в папку `bin` Cargo; `cargo install --locked gitpoulpi-cli` добавляет терминальные программы. См. [GitPoulpi Desktop](desktop.md#из-cratesio). |

Образа Docker для настольной версии нет: в контейнере нет дисплея, на котором можно нарисовать окно, а
[образ](docker.md) терминального продукта уже покрывает там CLI и MCP-сервер.

В macOS архив выпуска, распакованный вручную, попадает в карантин, как любая загрузка: в первый раз
щёлкните по приложению правой кнопкой мыши и выберите **Открыть** или выполните
`xattr -dr com.apple.quarantine "/Applications/GitPoulpi Desktop.app"`.

Маркер настольной версии записывает `product=desktop` рядом со своим каналом, поэтому обновление скачивает
настольный архив (или запускает менеджер пакетов для `gitpoulpi-desktop`), но никогда не терминальный;
см. [Обновления](updates.md).

## Из исходников

Нужен свежий стабильный набор инструментов Rust (<https://rustup.rs>).

```
git clone https://github.com/Poulpi-Lab/GitPoulpi.git
cd GitPoulpi
cargo build --release
```

Исполняемые файлы окажутся в `target/release/`. Профиль `release` собирается
быстро. Для самых маленьких и быстрых исполняемых файлов используйте профиль
`dist`. Он собирается дольше:

```
cargo build --profile dist
```

Скрипты `build-opti` в корне репозитория запускают эту сборку и выводят размеры
исполняемых файлов:

```
./build-opti.sh                  # Linux, macOS
build-opti                       # Windows (cmd или PowerShell)
```

Чтобы собрать только нужные вам языки и функции, см.
[Пользовательские сборки](custom-builds.md).

## Собрать архив релиза самостоятельно

```
cargo run -p xtask -- dist
```

Это собирает профиль `dist` и записывает
`target/dist/gitpoulpi-<version>-<target>.zip` (Windows) или `.tar.gz` (другие
системы). В архиве исполняемые файлы, `INSTALL.txt`, `README.md`, `LICENSE`
и `CHANGELOG.md`. Рядом записывается файл `.sha256`.

Затем собирается GitPoulpi Desktop (рабочее пространство Cargo в `desktop/`, тот же профиль; первая сборка
длится долго) и записывается `target/dist/gitpoulpi-desktop-<version>-<target>.zip` или `.tar.gz` со своим
файлом `.sha256`. `--only terminal` или `--only desktop` собирает только один из двух продуктов. В Linux
окну нужны файлы разработки xcb и xkbcommon (Debian и Ubuntu: `libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev`).

## Обновления

Строка заголовка показывает запущенную версию (`v1.0.0`) между названием приложения и путём к репозиторию. Когда известен более новый выпуск (или идёт обновление), щелчок по ней открывает панель обновлений с версией, способом установки GitPoulpi и тем, что делать с новым выпуском; в остальных случаях щелчок открывает вкладку «Заметки о выпуске». `Ctrl+N`, затем `u`, или **Обновления: показать обновление** в палитре команд (`Ctrl+P`) всегда открывает панель обновлений, а **Справка: заметки о выпуске** всегда открывает список изменений.

Раз в сутки в фоне GitPoulpi проверяет место, где публикуются его выпуски (по умолчанию GitHub), на наличие нового (`updates.mode`, [Настройки > Синхронизация](settings.md#синхронизация)). Если он есть, чип показывает `доступна v0.2.0` акцентным цветом.

Что делает панель, зависит от способа установки GitPoulpi: архив выпуска или установщик Windows заменяют собственные файлы, менеджер пакетов выполняет свою команду, управляемая установка или контейнер сообщают, как до них доходят обновления. Сборка, выполненная через `cargo build`, никогда не обновляется. Полное описание, с возвратом, `auto` против `notify` и тем, что может заблокировать администратор, находится в [Обновлениях](updates.md).

## Проверка работоспособности

```
gitpoulpi --version
cd path/to/a/git/repository
gitpoulpi
```

`--version` выводит версию и commit, из которого сделана сборка. Затем
следуйте разделу [Начало работы](getting-started.md).

## Несколько установок рядом

Пакет, dev-сборка из исходников, сборка через cargo и распакованный архив могут стоять одновременно. Каждая из них - отдельная установка: у неё своё имя лаунчера (`GitPoulpi (Chocolatey)`, `GitPoulpi (dev)`, ...), цвет осьминога, псевдонимы команд, пункт «Открыть в» и свои демоны, поэтому две версии работают параллельно и не перехватывают окна друг друга. Настройки, репозитории и токены общие. Обычное имя лаунчера `GitPoulpi` не принадлежит никому, пока вы не выберете установку кнопкой **Сделать основной** в Настройки > Лаунчер. [Настройки](settings.md#лаунчер) показывают другие установки и дают кнопку **Забыть** для той, которой больше нет.

## Удаление

`gitpoulpi uninstall` удаляет псевдонимы команд (в Windows вместе с их ключами
App Paths), записи PATH, ярлыки и записи меню файлового менеджера **только этой
установки**: чужие остаются, а `PATH` сохраняет их папки и общую папку
псевдонимов, пока там есть чей-то псевдоним. Закрепления на панели задач и в Dock
остаются (Windows не умеет открепять снаружи), а в настройках остаётся запись
этой установки, поэтому после переустановки в ту же папку её оформление
вернётся. Затем удаляются файлы программы при установке из выпуска; эта часть
отказывается работать в сборке без маркера `.gitpoulpi-dist` (сборка через
cargo). С `--keep-files` файлы программы остаются, и команда работает в любой
сборке, включая dev. Агентам MCP она недоступна.

| Как вы устанавливали | Что удаляет лаунчеры и псевдонимы |
|---|---|
| Установщик Windows (для пользователя или для всех), winget | Деинсталлятор запускает `gitpoulpi uninstall --keep-files`, затем удаляет файлы. |
| Chocolatey | Его автоматическая деинсталляция запускает деинсталлятор установщика. |
| Scoop | `scoop uninstall gitpoulpi` сначала запускает `gitpoulpi uninstall --keep-files`. |
| MSI | При удалении команда запускается от имени установившего пользователя. Если удалил другой аккаунт, лаунчеры пользователя остаются и отображаются как осиротевшие в настройках других установок (**Забыть**). |
| apt, AUR, Homebrew, cargo, dev-сборка | Ничего не запускается за вас: выполните `gitpoulpi uninstall --keep-files` до удаления пакета. |
| Архив, `install.sh --uninstall` | Выполните `gitpoulpi uninstall` или `install.sh --uninstall`, затем удалите папку. |
| GitPoulpi Desktop | Так же, как у терминального продукта, для каждого канала. Его установщик и `install.sh --product desktop --uninstall` также удаляют собственные ярлыки окна (`gitpoulpi-desktop --shortcut remove`). |

GitPoulpi также хранит
следующие файлы:

| Что | Где |
|---|---|
| Настройки (`config.toml`, `tui.toml` и, для [GitPoulpi Desktop](desktop.md), `desktop.toml`) и сессии | Папка конфигурации вашей ОС. `GITPOULPI_CONFIG_DIR` меняет её. |
| Состояние каждого репозитория | По умолчанию `gitpoulpi/` внутри каталога `.git` репозитория (`session.per_repo_state_dir` может перенести его в `.gitpoulpi/` в рабочем дереве или в папку данных пользователя). |
| Кэши (аватары) | Папка кэша вашей ОС. |
| Токены и ключи API | Ваш credential helper. **Настройки > SSH и учётные данные > Забыть все имена пользователей и пароли** удаляет их. |

Точные пути см. в [Справочнике по конфигурации](config-reference.md).
