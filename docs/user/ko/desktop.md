[English](../desktop.md) · [Čeština](../cs/desktop.md) · [Deutsch](../de/desktop.md) · [Español](../es/desktop.md) · [Français](../fr/desktop.md) · [Italiano](../it/desktop.md) · [日本語](../ja/desktop.md) · **한국어** · [Nederlands](../nl/desktop.md) · [Polski](../pl/desktop.md) · [Português (Brasil)](../pt-BR/desktop.md) · [Português (Portugal)](../pt-PT/desktop.md) · [Русский](../ru/desktop.md) · [Svenska](../sv/desktop.md) · [Türkçe](../tr/desktop.md) · [Українська](../uk/desktop.md) · [简体中文](../zh-CN/desktop.md)

# GitPoulpi Desktop

GitPoulpi Desktop은 자체 네이티브 창에서 실행되는 GitPoulpi입니다. 별개의
제품이 아닙니다. 터미널 UI와 같은 기능, 같은 이름, 같은 명령 팔레트, 같은
단축키를 갖추고 있으며, 세션마다 하나인 같은 백그라운드 프로세스와 통신합니다.
그래서 데스크톱 창, 터미널 UI, CLI, AI 에이전트(MCP) 중 어디에서 바꾼 내용이든
나머지에 바로 나타납니다.

이 문서의 다른 내용은 모두 데스크톱 창에도 그대로 적용됩니다. 이 페이지에서는
데스크톱 창에만 해당하는 내용만 다룹니다. 구하는 방법, 설정이 저장되는 곳, 추가되는
데스크톱 관례, 그리고 빠져 있는 몇 가지 터미널 기능입니다. 동작이나 화면이 실제로
다른 곳에서는 다른 페이지에 이곳으로 연결되는 짧은 **Desktop** 참고가 있습니다.

## 터미널 UI에 더해지는 것

![저장소를 연 데스크톱 창: Refs 사이드바, commit 그래프, commit 양식이 있는 작업 중인 변경](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ko/desktop-main.png)

창은 터미널 UI의 레이아웃(탭, 도구 모음, Refs 사이드바, Log, 오른쪽 창, 상태
표시줄)과 모든 명령을 그대로 유지하면서 데스크톱 애플리케이션의 관례를 더합니다.

- **메뉴 표시줄**: 파일, 편집, 보기, 저장소, 브랜치, Git, 호스팅, 도구, 도움말. 각 항목은 팔레트의 명령이며 단축키가 오른쪽에
  표시되고, 한 그룹의 명령은 옆에 열리는 하위 메뉴에 모여 있습니다. 지금 실행할 수 없는 항목은 흐리게 표시되며, 포인터를 올려 두면
  이유를 알려 줍니다. 기본적으로 표시줄은 `Alt`나 `F10`을 누를 때까지 숨겨져 있으며, `Alt` + 밑줄 친 글자로 메뉴를 바로
  엽니다. **설정 > 모양 > 메뉴 막대**로 항상 보이게 하거나 전혀 표시하지 않을 수 있습니다. 단축키 열에는 키 조합만 표시됩니다. 한
  곳에서만 쓸 수 있는 명령(관리 탭의 키, 더블 클릭)은 그 열에 아무것도 표시하지 않으며, 포인터를 올려 두면 어디서 쓰는지 알려 줍니다.
- **확대/축소**: `Ctrl+Plus`, `Ctrl+Minus`, `Ctrl+0`(숫자 키패드에서도 가능)으로
  창 전체의 글자 크기를 조절합니다. 보기 메뉴와 팔레트에도 같은 항목이 있습니다.
  **설정 > 모양 > 확대/축소 (%)**에서 50에서 300 사이로 설정합니다.
- **어디서나 마우스**를 시스템 포인터 모양과 함께 쓸 수 있습니다. 컨트롤 위에서는
  손 모양, 드래그로 텍스트를 선택할 수 있는 곳에서는 I자 모양, 구분선과 열
  경계에서는 크기 조절 모양이 됩니다. 터미널 지원에 좌우되지 않습니다.
- **끌어서 놓기**: ref를 ref 위로, 파일을 스테이징 안 된 파일과 스테이징된 파일 목록 사이로, rebase
  계획과 설정 목록의 행을, 보드 카드를 열 사이로 옮길 수 있습니다. 끌고 있는 것은 반투명한 자기 복사본으로 포인터를 따라옵니다(같은
  ref 필, 행, 탭, 열 머리글).
- **옮기고 크기를 바꿀 수 있는 대화상자**: 대화상자는 제목 표시줄을 끌어 옮기고,
  큰 대화상자는 네 가장자리와 네 모서리 어디에서든 크기를 조절합니다. 제목
  표시줄을 두 번 클릭하면 대화상자가 원래 크기와 위치로 돌아갑니다. 키보드 대응
  방법은 터미널 UI와 같습니다(`Ctrl+N` 다음 `m`).
  [대화상자 이동과 크기 조절](mouse-and-gestures.md#대화상자-이동과-크기-조절)을
  보세요.
- **텍스트 선택**: diff, commit 세부 정보의 commit 메시지, 편집기에서 마우스로
  선택하고 `Ctrl+C`(diff에서는 `y`)로 시스템 클립보드에 복사합니다.
- **제목 표시줄의 창 버튼**: 최소화, 최대화, 닫기와, 전체 검색 바로 왼쪽에서
  명령 팔레트를 여는 **팔레트** 버튼(`Ctrl+P`)이 있습니다. 탭 표시줄에는 `…` 탭
  목록은 남아 있지만 `⌘` 버튼은 없습니다.
- **자체 글꼴**: 인터페이스 글꼴과 고정폭 글꼴이 프로그램에 내장되어 있어
  아이콘을 위해 Nerd Font나 이모지 글꼴이 필요 없습니다. 창의 다섯 부분
  (인터페이스, Log, 사이드바, 세부 정보, 코드)은 각각 자체 글꼴 패밀리, 크기,
  굵기를 가질 수 있습니다.
- **창이 직접 그리는 그림**: commit 그래프, 작성자 아바타, 이미지 보기에 터미널
  그래픽 프로토콜이 필요 없습니다.

![F10으로 표시한 메뉴 표시줄과 열린 Git 메뉴: 각 항목과 그 단축키, 지금 실행할 수 없는 항목은 흐리게 표시](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ko/desktop-menu-bar.png)

키보드 중심 설계는 그대로입니다. `?`는 모든 키를 보여 주고, `Ctrl+P`는 모든 명령을
찾고, `Ctrl+,`는 설정을 엽니다.

!["stage"로 필터링한 명령 팔레트](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ko/desktop-palette.png)

## 구하는 방법

모든 릴리스는 터미널 제품과 함께 같은 버전의 GitPoulpi Desktop을 제공합니다.
시스템별 릴리스 아카이브(Windows x86_64, Linux x86_64, Apple silicon과 Intel의
macOS), Windows 설치 프로그램과 MSI, Linux와 macOS용 `install.sh --product desktop`,
그리고 Chocolatey, Scoop, apt, Homebrew(cask)용 `gitpoulpi-desktop` 패키지,
winget용 `GitPoulpi.GitPoulpiDesktop`, AUR의 `gitpoulpi-desktop-bin`입니다. 표와
단계는 [설치](installation.md#gitpoulpi-desktop)에 있습니다. 어느 것이든 창을 자체
`gitpoulpi` 프로그램 사본과 함께 터미널 설치 옆에(절대 그 위에 덮어쓰지 않고)
설치하며, 터미널 제품처럼 자체 채널로 업데이트됩니다([업데이트](updates.md) 참고).

터미널 UI에 필요한 것(시스템 `git` 2.34 이상,
[필요한 것](installation.md#필요한-것) 참고)이 필요하되 터미널과 Nerd Font는
필요 없습니다.

### crates.io에서

최근의 안정 버전 Rust 툴체인으로 다음을 실행합니다.

```
cargo install --locked gitpoulpi-desktop
```

이 명령은 `gitpoulpi-desktop` 프로그램을 Cargo의 `bin` 폴더에 컴파일합니다.
옆에 다른 것이 필요 없습니다. 창이 자체 백그라운드 프로세스를 직접
시작합니다. 설정의 터미널 UI 런처는 같은 폴더에서 `gitpoulpi`를 찾으며,
`cargo install --locked gitpoulpi-cli`가 그곳에 설치합니다. Linux에서는
빌드에 xcb와 xkbcommon의 개발 파일이 필요합니다(Debian과 Ubuntu:
`libxcb1-dev libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev
libvulkan-dev libfontconfig-dev`). 업데이트하려면 같은 명령을 다시
실행하세요. 새 릴리스가 나오면 업데이트 패널이 이 명령을 보여 줍니다.

### 소스에서 빌드하기

최근의 안정 버전 Rust 툴체인도 필요합니다. 그런 다음 저장소 클론에서 다음을
실행합니다.

```
cd desktop
cargo build --release
```

프로그램은 `desktop/target/release/gitpoulpi-desktop`입니다(Windows에서는
`.exe`). 클론의 루트에서 `./build-desktop.sh`(Windows: `build-desktop`)를
실행해도 같은 일을 하며 크기를 출력합니다. `build-desktop-opti`와
`build-desktop-custom`은 최적화 빌드와 사용자 지정 빌드를 만듭니다
([사용자 지정 빌드](custom-builds.md#데스크톱-창) 참고).
첫 빌드는 사용자 인터페이스 툴킷을 컴파일하므로 몇 분 걸립니다. 데스크톱 코드는
`desktop/`에 자체 Cargo 워크스페이스가 있어 루트 폴더의 빌드에 포함되지
않습니다. 소스에서 빌드한 프로그램은 스스로 업데이트하지 않습니다
([업데이트](updates.md) 참고).

## 처음 시작하기

```
gitpoulpi-desktop [REPO] [-s|--session NAME] [--repo PATH] [-a|--add [PATH]] [--no-raise]
                  [--new-window] [--launcher] [--theme SLUG] [--lane-theme SLUG] [--lang CODE]
```

- `REPO`(또는 터미널 UI와 같은 표기인 `--repo PATH`)는 저장소이거나 그 안의
  폴더입니다. 생략하면 현재 폴더입니다. 어느 탭이 열릴지는 터미널 UI와 같은
  규칙을 따릅니다([설정 > 일반](settings.md#일반)에서 시작할 때 열 탭을 정하는
  설정).
- 창은 하나: 데스크톱 창이 열려 있는 동안 (터미널, 명령 별칭, 바로 가기에서)
  데스크톱을 다시 시작하면 폴더가 그 창의 탭으로 열리고(폴더가 이미 열려
  있으면 그 탭을 보여 줌), 창이 앞으로 나온 뒤 두 번째 실행은 종료됩니다.
  바로 가기에서 시작하거나 어떤 저장소에도 속하지 않은 폴더에서 시작하면 창만
  앞으로 가져옵니다. **열려 있는 창 재사용**(설정 > 런처,
  [`ui.reuse_window`](desktop-toml.md#desktoptoml의-ui), 기본값 켜짐)을 끄면
  시작할 때마다 별도의 창을 엽니다.
- `-a`, `--add [PATH]`는 **열려 있는 창 재사용**이 꺼져 있어도 PATH(기본값:
  현재 폴더)를 열려 있는 창의 탭으로 엽니다. 열린 창이 없으면 그 폴더로 새
  창을 시작합니다. `--no-raise`는 창을 그 자리에 두고, `--new-window`는 이번
  한 번만 별도의 창을 엽니다.
- `-s`, `--session NAME`은 CLI의 `--session`처럼 다른 이름 있는 세션에
  참여합니다([CLI 참조](cli-reference.md) 참고). 위의 옵션과 함께 쓰면 그
  세션의 창만 사용합니다.
- `--theme`, `--lane-theme`, `--lang`은 이번 실행에 한해 테마, 그래프 색상
  팔레트, 언어를 덮어씁니다. `-h`는 옵션 목록을, `-V`는 버전을 출력합니다.
  알 수 없는 옵션은 목록과 함께 거부됩니다.
- `--shortcut install|remove [launcher|desktop|startmenu]`는 **설정 > 런처**와
  똑같이 창의 바로 가기를 만들거나 제거하고, 창을 열지 않고 끝납니다. 설치
  프로그램이 이 옵션을 사용합니다. `launcher`(기본값)는 응용 프로그램 메뉴, 시작
  메뉴 또는 응용 프로그램 폴더입니다.
- macOS에서는 Finder나 Dock에서 `GitPoulpi Desktop.app` 번들을 여는 것이
  바로 가기에서 시작한 것(`--launcher`)으로 간주됩니다.

Windows에서는 창이 앞으로 나옵니다. Linux에서는 데스크톱 환경에 창을 앞으로
가져와 달라고 요청하며, 환경에 따라 창이 앞으로 나오거나 주의가 필요하다는
표시만 됩니다. 데스크톱 창만 사용하므로 열려 있는 터미널 UI가 탭을 받는 일은
없습니다.

데스크톱 창에는 다른 GitPoulpi 프로그램이 필요 없습니다. 실행 중인 세션
백그라운드 프로세스가 없으면 직접 시작합니다. 데스크톱과 터미널 UI는 각자
백그라운드 프로세스를 가진 별개의 두 프로그램이므로, 같은 설치나 같은 소스
체크아웃에서 나왔더라도 서로를 찾거나 앞으로 가져오거나 멈추지 않습니다.
데스크톱 창에서 시작한 `gitpoulpi` CLI나 AI 에이전트(창이 여는 터미널이나
에이전트)는 데스크톱의 세션에 참여하므로 에이전트가 하는 일이 창에
나타납니다. 다른 곳에서 시작한 것은 터미널 UI의 세션으로 작업합니다.

## 런처 항목

**설정 > 런처**는 터미널 UI와 똑같이 동작합니다([설정](settings.md#런처) 참고).
다른 점은 하나뿐인데, 데스크톱 창에서 만든 바로 가기는 데스크톱 창을 시작합니다.
**런처: 바로 가기 만들기**와 **런처: 바탕 화면 바로 가기 만들기**는 데스크톱
프로그램 전용 항목을 `GitPoulpi Desktop`이라는 이름으로(소스 클론에서 빌드한
프로그램은 `GitPoulpi Desktop (dev)`, 다른 설치가 이미 그 이름을 쓰면 뒤에
번호가 붙으며, **설정 > 런처**의 **런처 이름** 행으로 이름을 바꿀 수 있습니다)
앱 런처나 시작 메뉴, 그리고 바탕 화면에 씁니다. 이 항목은 터미널 없이
`gitpoulpi-desktop --launcher`를 직접 실행하므로 **런처에서 시작할 때의 탭**이
적용됩니다. 파일 이름도 따로 있어 터미널 UI의 바로 가기는 전혀 건드리지
않습니다. Linux에서는 항목에 창의 클래스(`gitpoulpi-desktop`)가 들어 있어 독이
창을 그 항목 아래로 묶습니다. 터미널 UI의 항목처럼, 시작할 때마다 프로그램 위치
변경이나 새 문어 색상을 스스로 따라갑니다. 데스크톱 프로그램에는 자체 문어
색상이 있습니다. 그 설정의 **문어 색상** 행과 정보 창이 이를 정하며
(`desktop_logo_color`), 터미널 UI의 색상과 데스크톱의 색상은 서로를 절대 바꾸지
않습니다.

명령 별칭, PATH 항목, 파일 관리자의 **GitPoulpi에서 열기** 메뉴는 설치에 속하며,
터미널 UI의 설정에서 만들 때와 마찬가지로 터미널 UI를 시작합니다.

## 설정: 공유 파일 하나, 인터페이스마다 파일 하나

데스크톱 창은 터미널 UI와 같은 설정 화면(같은 페이지, 이름, 검색, 팔레트 항목)을
열고, 같은 설정 폴더의 파일 세 개에 씁니다.

| 파일 | 내용 | 쓰는 쪽 |
|---|---|---|
| `config.toml` | 공통 설정 전부: 저장소, 계정과 연동, git 동작, AI, MCP, 업데이트, 설치, 외부 도구. | 두 인터페이스와 CLI. |
| `tui.toml` | 터미널 UI의 인터페이스 설정과 `[keybindings]`. | 터미널 UI만. |
| [`desktop.toml`](desktop-toml.md) | 데스크톱 창의 인터페이스 설정과 `[keybindings]`. | 데스크톱 창만. |

따라서 인터페이스 설정(언어, 테마, 그래프 색상, 레이아웃, 열, diff와 이미지 표시,
날짜, 단축키...)은 **인터페이스마다 값이 하나씩** 있습니다. 데스크톱 창에서
테마를 바꿔도 터미널 UI의 테마는 바뀌지 않으며, 반대도 마찬가지입니다. 각 키의
분류는 `crates/gitpoulpi-config/src/split.rs`의 `KEY_HOME`에 있습니다.

- **처음 시작할 때는 내장 기본값을 씁니다.** `desktop.toml`은 `tui.toml`에서
  복사되지 않습니다. 파일이 없으면 창은 언어 **자동**, 테마 **시스템**으로
  시작합니다(`crates/gitpoulpi-config/src/schema/desktop_ui.rs`의
  `DesktopUiConfig::default()`로, 공유 기본값은 모두
  `crates/gitpoulpi-config/src/schema/ui.rs`의 `UiConfig::default()`에서
  가져옵니다). 터미널 UI와 다른 기본값이 하나 있습니다. **작성자 아바타**
  ([`ui.avatars`](desktop-toml.md#desktoptoml의-ui))는 **그래프**입니다(터미널
  UI에서는 끔). 파일에 명시한 값이 우선합니다.
- **Terminal (16 colors)는 터미널 UI에만 있습니다.** 이 테마(`terminal`)는
  터미널 자체의 16색만 써서 창에서는 읽기 어렵기 때문에, 데스크톱 창은 목록에
  보여 주지 않고 `gitpoulpi config set desktop.ui.theme terminal`도 거부합니다.
  여전히 이 테마를 지정한 `desktop.toml`이나 `--theme`은 기본 테마
  **시스템**을 받습니다. 파일은 그대로 둡니다.
- **다른 곳에서 한 편집은 1초 안에 적용됩니다**: 텍스트 편집기, CLI, 다른 창.
- **CLI에서는** 데스크톱 키를 `desktop.ui.<키>`로 씁니다.
  `gitpoulpi config set desktop.ui.theme nord`는 `desktop.toml`에 쓰고,
  `gitpoulpi config path`는 그 경로를 `desktop_file`로 출력합니다. 변수
  `GITPOULPI_DESKTOP_UI_<KEY>`는 터미널 UI의 `GITPOULPI_UI_<KEY>`처럼 한 번
  실행하는 동안 키를 덮어씁니다.
- **단축키**: **설정 > 키보드 및 마우스**는 `desktop.toml`의
  [`[keybindings]`](desktop-toml.md#keybindings) 테이블을 편집하며, 문법과 규칙은
  터미널 UI의 것과 같습니다([키보드 단축키](keybindings.md#키-다시-할당) 참고).
- `GITPOULPI_CONFIG_DIR`은 다른 모든 GitPoulpi 프로그램처럼 창이 다른 설정
  폴더를 쓰게 합니다.

### 데스크톱 창에만 있는 설정

- **메뉴 표시줄**(설정 > 모양): 항상 표시, Alt를 누를 때(기본값: `Alt`나 `F10`을 누를 때까지 숨김), 표시 안 함(명령
  팔레트에서는 여전히 모든 명령을 사용할 수 있습니다). 키:
  [`ui.menu_bar`](desktop-toml.md#메뉴-표시줄과-확대축소).
- **확대/축소 (%)**(설정 > 모양): 창 전체의 확대/축소로, 50에서 300까지입니다.
  키: [`ui.zoom_percent`](desktop-toml.md#메뉴-표시줄과-확대축소).
- **글꼴**(설정 > 모양): 인터페이스, Log, 사이드바, 세부 정보, 코드 각 부분의
  글꼴 패밀리, 크기, 굵기. 키: [`ui.font_<area>_*`](desktop-toml.md#글꼴).
- **중국어, 일본어, 한국어 텍스트**: 이 세 언어에서는 글자와 문장 부호를 해당 지역의 글꼴 하나로 그립니다. 시스템에서 흔히 쓰는
  글꼴 중 처음으로 설치되어 있는 글꼴입니다(예: 한국어는 Malgun Gothic, Apple SD Gothic Neo, Noto Sans
  CJK KR, 중국어는 Microsoft YaHei, PingFang SC, Noto Sans CJK SC). **글꼴**에서 고른 글꼴이
  항상 먼저 쓰입니다. GitPoulpi는 각 언어마다 확실히 잘 표시되는 글꼴도 하나씩 제공합니다.
  `raw.githubusercontent.com`에서 받는 Noto Sans SC(8 MB), Noto Sans JP(5 MB) 또는
  Noto Sans KR(5 MB)입니다(Noto CJK 프로젝트, SIL Open Font License). 선택 사항입니다. Log 위의
  띠에서 한 번만 제안하며, 알맞은 글꼴이 설치되어 있지 않으면 권장합니다. 클릭하지 않으면 아무것도 다운로드하지 않으며, **다운로드 안
  함**을 고르면 기억합니다. **자세히...** 버튼은 설정에서 전체 설명을 엽니다. 다운로드한 글꼴은 시스템 글꼴보다 먼저 쓰입니다.
  GitPoulpi만 사용하며 시스템에 설치되지 않습니다. Windows와 macOS에서는 인터페이스의 라틴 문자도 이 글꼴로 그리고,
  코드에는 시스템 글꼴을 그대로 씁니다. 나중에 **설정 > 모양 > 글꼴**과 명령 팔레트의 `글꼴:` 행에서 글꼴을 다운로드하거나 제거할
  수 있습니다. 파일은 사용 전에 검증하며 라이선스와 함께 `~/.local/share/gitpoulpi/fonts`(Linux),
  `%APPDATA%\GitPoulpi\data\fonts`(Windows) 또는 `~/Library/Application
  Support/GitPoulpi/fonts`(macOS)에 보관합니다. 네트워크가 없는 컴퓨터에서는 [Noto CJK 2.004
  릴리스](https://github.com/notofonts/noto-cjk/tree/Sans2.004/Sans/SubsetOTF)의 같은
  파일을 원래 이름(`NotoSansSC-Regular.otf`, `NotoSansJP-Regular.otf` 또는
  `NotoSansKR-Regular.otf`) 그대로 그 위치에 직접 넣고 창을 다시 시작하세요.
- **행 간격**과 **그래프 원 크기**(설정 > 로그 및 그래프): Log 두 행 사이의
  공간과 그래프 원의 크기. 키:
  [`ui.log_row_spacing`, `ui.log_node_size`](desktop-toml.md#log-모양).
- **병합 커밋 모양** (설정 > 로그 및 그래프): 그래프에서 병합 커밋을 그리는 방식입니다. 고리가 있는 점(작은 점을 고리가 둘러쌈), 채운 점(기본값, 레인 색으로 채운 점으로 작은 원보다 조금 큼), 아바타(다른 커밋처럼 작성자
  이미지. **작성자 아바타**가 graph 또는 그래프와 작성자일 때만 적용되며, 그 밖에는 채운 점). 다른 커밋은 이 설정을 따르지 않습니다. 작성자 이미지 표시 여부는 **작성자 아바타**만으로 정해집니다. 키: [`ui.log_node_style`](desktop-toml.md#log-모양).
- **커밋 모양** (설정 > 로그 및 그래프): 그래프에서 아바타가 없는 커밋을 그리는 방식입니다. **작성자 아바타**가 graph도 그래프와 작성자도 아닐 때는 병합 커밋을 뺀 모든 커밋에 적용됩니다. 고리(기본값, 속이 빈 작은 고리), 채운 점(레인 색으로 채운 작은 점으로 고리와 너비가 같음), 고리가 있는 점(작은 점을 고리가 둘러쌈). **작성자 아바타**가 graph 또는 그래프와 작성자이면 커밋에 작성자 이미지가 대신 표시됩니다. 병합 커밋은 **병합 커밋 모양**을 따릅니다. 키: [`ui.log_commit_style`](desktop-toml.md#log-모양).

![데스크톱 창의 설정 > 모양과 메뉴 표시줄, 확대/축소 (%) 행](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ko/desktop-settings.png)

창은 드래그로 정한 내용도 `desktop.toml`의 `[ui]`에 기억합니다.
[창 크기와 위치, 최대화 여부, Refs 사이드바와 오른쪽 창의 표시 여부와 너비](desktop-toml.md#창과-패널),
[Log 열 너비와 diff 옆의 commit 열](desktop-toml.md#log-열과-commit-열)입니다.
Log 열 너비는 [저장소마다](desktop-toml.md#repospath) 따로 저장할 수도 있습니다.
파일의 범위를 벗어난 값은 범위 안으로 되돌려집니다. 모든 키와 기본값, 범위는
[`desktop.toml` 참조](desktop-toml.md)를 보세요.

### 데스크톱 창에 나타나지 않는 설정

다음 설정은 터미널의 특성 때문에만 존재하므로 데스크톱 설정에서는 빠집니다
(`crates/gitpoulpi-app/src/settings/rows.rs`의 `offered_to()`로,
`crates/gitpoulpi-app/src/surface.rs`의 `TERMINAL_ONLY_SETTINGS`와 `KEY_HOME`
중 `tui.toml`에만 있는 키를 바탕으로 합니다). [설정](settings.md)에는 각각
*(터미널 UI 전용)* 표시가 붙어 있습니다.

| 페이지 | 설정 |
|---|---|
| 런처 | 바로 가기용 터미널, 더블클릭 시 해당 터미널에서 다시 열기 |
| 에이전트 및 MCP | 에이전트용 창 열기, 실행 명령 (custom) |
| 모양 | 텍스트 커서, 색상 깊이 |
| 로그 및 그래프 | 그래프 렌더러, 이미지 프로토콜, 열 크기 조절 |
| Diff 및 편집기 | Blame 주석 너비, merge 편집기: 나란히 보기 기준(열) |
| 열기 위치 | 활성 탭의 폴더 따라가기 |
| 이미지 | 이미지 프로토콜이 없을 때 |
| 키보드 및 마우스 | Kitty 키보드 프로토콜, 마우스 사용, 마우스 휠 줄 수 |

**열 크기 조절**은 열 경계를 잡는 방식만 고릅니다. 데스크톱 창에서도 Log,
Radar, commit 열의 열을 드래그해 크기를 조절하며, 잡는 방식은 항상
**선**입니다.

**키보드 및 마우스**의 **일반** 탭에 있는 행은 모두 터미널 설정이므로, 데스크톱
창에는 이 탭이 표시되지 않고 페이지가 바로 **단축키**로 열립니다. 행이 하나도
없는 설정 탭은 모두 마찬가지로 표시되지 않습니다.

## 터미널 UI에만 남는 것

몇몇 명령은 터미널 안에서만 의미가 있어 데스크톱 창, 그 메뉴, 그 팔레트에는
없습니다.

- **창 가로 스크롤**(Refs 사이드바, commit 세부 정보, 변경된 파일, 작업 중인
  변경 사항에서의 `Alt+Left` / `Alt+Right`, 그리고 **보기: 창을 왼쪽으로 스크롤**
  / **보기: 창을 오른쪽으로 스크롤**): 데스크톱의 창은 긴 이름을 말줄임표로
  줄이고, 대신 구분선을 끌어 크기를 바꿉니다.
- **탭: 종료 후 여기로 cd**와 **활성 탭의 폴더 따라가기**: GitPoulpi가 종료될 때
  셸을 저장소 폴더에 남겨 두는 기능인데, 데스크톱 창 주위에는 셸이 없습니다.
  [활성 탭의 폴더 따라가기](following-the-tab-folder.md)를 보세요.
- 위에 나열한 터미널 설정(색상 깊이, 키보드 프로토콜, 마우스 리포팅, 이미지
  프로토콜과 그림 대신 쓰는 텍스트 표시, 텍스트 커서 모양, 런처가 시작하는
  터미널).

그 밖의 모든 것, 즉 한 줄 단위 스테이징부터 기록 다시 쓰기 워크벤치, merge 편집기, 리뷰,
Radar, AI 도움까지는 양쪽에 모두 있습니다.

대신 작업을 제안하는 거부([거부 대신 제안되는 작업](log-and-history.md#거부-대신-제안되는-작업) 참조)는 터미널 UI와
마찬가지로 **Push** 버튼 위치에 메뉴를 엽니다. *여기에 브랜치 만들기...*와 *다른 이름 선택...*은 작은 대화 상자에서 이름을
묻습니다.

![스테이징 안 된 파일의 diff와 Hunk 스테이징, Hunk 버리기 버튼](https://raw.githubusercontent.com/Poulpi-Lab/GitPoulpi-docs-images/main/ko/desktop-diff.png)

## 다른 동작

[마우스와 제스처](mouse-and-gestures.md)의 마우스 규칙이 그대로 적용되며, 다음이
다릅니다.

- **설정의 드롭다운은 한 번 클릭으로 고릅니다**: 항목을 클릭하면 그 항목이
  선택되고 목록이 닫힙니다. 검색 필드가 있는 드롭다운에서도 같습니다.
- **포인터 모양이 항상 바뀝니다**: 터미널 지원이 필요 없습니다(터미널 UI의 포인터
  모양은 터미널에 따라 다릅니다.
  [마우스 포인터 모양](mouse-and-gestures.md#마우스-포인터-모양) 참고).
- **복사는 시스템 클립보드로 바로 갑니다**. 터미널 클립보드 시퀀스(OSC 52)와 SSH
  너머에서의 그 제약은 해당하지 않습니다.
- **긴 이름은 스크롤되지 않고 줄여서 표시됩니다**: 터미널 UI에서 창을 가로로
  스크롤하는 곳에서는 창의 구분선을 끌어 더 넓게 봅니다.
- **입력은 시스템의 텍스트 입력을 거칩니다**. 그래서 편집기에서 데드 키와 입력기
  조합이 동작합니다.
- **`Alt`와 `F10` 키**는 메뉴 표시줄이 숨겨져 있는 동안 그것을 표시합니다. `Alt`를 짧게 누르면 키보드가 표시줄로 옮겨
  갑니다. 화살표 키로 이동하고, `Down`이나 `Enter`로 메뉴를 열며, `Esc`나 다른 곳 클릭으로 다시 숨깁니다. 메뉴 표시줄이
  표시 안 함으로 설정되어 있으면 아무 동작도 하지 않습니다.

## 개발자

데스크톱 창을 빌드하고 실행하고 테스트하는 방법은
[`desktop/README.md`](../../../desktop/README.md)에 있으며, 설계 결정은
[ADR 0011](../../architecture/decisions/0011-a-second-native-desktop-frontend.md)입니다.
