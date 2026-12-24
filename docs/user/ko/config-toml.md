[English](../config-toml.md) · [Čeština](../cs/config-toml.md) · [Deutsch](../de/config-toml.md) · [Español](../es/config-toml.md) · [Français](../fr/config-toml.md) · [Italiano](../it/config-toml.md) · [日本語](../ja/config-toml.md) · **한국어** · [Nederlands](../nl/config-toml.md) · [Polski](../pl/config-toml.md) · [Português (Brasil)](../pt-BR/config-toml.md) · [Português (Portugal)](../pt-PT/config-toml.md) · [Русский](../ru/config-toml.md) · [Svenska](../sv/config-toml.md) · [Türkçe](../tr/config-toml.md) · [Українська](../uk/config-toml.md) · [简体中文](../zh-CN/config-toml.md)

# `config.toml` 참조

`config.toml`의 모든 키와 기본값, 그리고 그 역할입니다. GitPoulpi를 어떤 방식으로 쓰든 공통인 설정입니다. 파일 위치와 값이 정해지는 방식은 [설정 참조](config-reference.md)를 보세요. 터미널 UI의 인터페이스 설정은 [`tui.toml`](tui-toml.md)에 있습니다.

표에서 **다시 시작**은 값을 시작할 때 읽는다는 뜻입니다. 나머지는 즉시 적용됩니다(또는
다음 새로 고침, fetch, 설정 닫기 때 적용됩니다).

## `[general]`

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `general.default_backend` | `"git2"` | 기본 Git 백엔드의 예전 표기: `git2` 또는 `system`. `git_backend.main`이 설정되지 않았을 때는 여전히 읽습니다(그리고 이 키의 환경 변수나 `--backend`는 파일의 `git_backend.main`보다 여전히 우선합니다). 설정은 `git_backend.main`을 쓰고 이 키를 제거합니다. [`[git_backend]`](#git_backend-git-작업을-어떤-구현이-하는가)를 참고하세요. |
| `general.auto_stash` | `"ask"` | 로컬 변경 사항이 체크아웃(새 브랜치의 체크아웃 포함), pull, merge, rebase, cherry-pick, revert, stash pop/apply를 막을 때: `ask`(TUI에서는 대화상자. CLI와 MCP는 실패하며 `--autostash`를 안내), `always`(stash하고 실행한 뒤 pop), `never`(거부). [자동 stash](log-and-history.md#자동-stash)를 참고하세요. |
| `general.include_untracked_in_autostash` | `false` | 자동 stash가 추적되지 않는 파일도 포함합니다. |
| `general.initial_commits_in_graph` | `5000` | Log가 처음 불러오는 commit 수(최소 500). 값이 클수록 큰 저장소에서 메모리와 그리기 시간이 더 듭니다. |
| `general.lazy_load_commits_in_graph` | `true` | 끝 근처로 스크롤하면 더 오래된 commit을 불러옵니다. 끄면 Log가 초기 개수에서 멈춥니다. |
| `general.commits_per_lazy_page` | `1000` | 백그라운드 페이지당 commit 수(최소 50). |
| `general.max_commits_in_graph` | `100000` | 지연 로딩이 멈추는 지점(commit당 약 300바이트). `0` = 제한 없음. |
| `general.auto_fetch_interval_minutes` | `5` | N분마다 백그라운드 Fetch All, 0~60. `0` = 끔. **다시 시작.** |
| `general.auto_fetch_interval_unit` | `"auto"` | 설정이 간격을 표시하는 단위: `minutes`, `hours`, `auto`. 표시 전용이며 간격은 항상 `auto_fetch_interval_minutes`분입니다. `auto`(와 이 키가 없는 설정)는 분을 나누어떨어지게 하는 가장 큰 단위를 고릅니다 (60은 "1시간", 45는 "45분"). 맞지 않는 단위는 무시됩니다. 설정은 두 키를 모두 쓰며, 이전 GitPoulpi는 단위를 무시하고 분만 읽습니다. |
| `general.fetch_on_tab_open` | `true` | 탭이 열릴 때 Fetch All(GitPoulpi가 60초 이내에 그 저장소를 fetch했다면 건너뜀). |
| `general.post_quantum_tls` | `true` | GitPoulpi가 직접 여는 보안 연결(호스팅과 이슈 트래커, AI 제공자, 아바타, 글꼴, 업데이트 다운로드)에서 하이브리드 양자 내성 키 교환 X25519MLKEM768을 제안합니다. 기본값은 켜짐입니다. 프록시나 오래된 서버가 연결을 거부하면 끄세요. git 자체의 트래픽(SSH 포함)에는 영향이 없습니다. 변경은 다음 연결부터 적용됩니다. 관리자 권한으로 실행되는 업데이트 단계는 이 파일을 읽지 않고 항상 하이브리드 그룹을 제안합니다. |
| `general.auto_prune` | `true` | fetch가 사라진 remote-tracking 브랜치도 정리(prune)합니다. 실행 취소할 수 없습니다: 정리된 ref는 브랜치가 다시 나타나면 다음 fetch 때 돌아옵니다. 남겨 두려면 `false`로 설정하세요. |
| `general.auto_prune_tags` | `false` | fetch가 리모트에서 삭제된 로컬 tag도 삭제합니다 (리모트에 있었던 tag만 대상이며, push한 적 없는 tag는 유지). Git 2.41 이상. |
| `general.hosting_refresh_minutes` | `5` | pull request / 이슈 목록과 도구 모음 칩의 새로 고침 주기, 0~120. `0` = 요청 시와 이벤트 때만. |
| `general.hosting_refresh_unit` | `"auto"` | 설정이 새로 고침 주기를 표시하는 단위: `minutes`, `hours`, `auto`이며 `general.auto_fetch_interval_unit`처럼 읽습니다. 표시 전용입니다. |
| `general.hosting_post_as` | `""` | 저장소의 토큰이 봇의 것일 때(GitHub App 토큰) 호스트에 보내는 메시지가 게시되는 이름. 예: `my-app[bot]`. 모든 입력창에 표시되며 내 댓글을 알아보는 데 쓰입니다. 비어 있으면 호스트에 물어보고, 그래도 모르면 처음 게시할 때 알아냅니다. 저장소가 이를 덮어쓸 수 있습니다 (설정, 저장소의 SSH 및 자격 증명). |
| `general.keep_submodules_up_to_date` | `false` | 체크아웃이나 pull 후 서브모듈이 어긋나 있으면 `git submodule update --init --recursive`를 실행합니다. [서브모듈](submodules.md)을 참고하세요. |
| `general.default_branch_name` | `"main"` | Init으로 만든 저장소의 첫 브랜치. 비워 두면 git이 정합니다. 기존 브랜치의 이름은 바꾸지 않습니다. |
| `general.delete_orig_files_after_merge` | `false` | merge가 완료된 후 `*.orig` 백업 파일을 삭제합니다. |
| `general.optimistic_display` | `false` | "ref 변경을 바로 표시": 브랜치 삭제, 이름 변경, 생성, fast-forward와 tag 생성, 이동, 삭제가 실제 ref가 도착할 때까지 예상 결과를 바로 보여 줍니다(ref 필이 사라지거나 옮겨지거나 추가되며, 대기 중으로 기울임꼴). 실패한 작업은 되돌려지고 상태 표시줄이 그렇게 알려 줍니다. 그때까지 대기 중인 ref에 대한 작업은 이유와 함께 거부됩니다. 즉시 적용됩니다. |
| `general.remember_tabs` | `true` | 지난 세션의 탭을 다시 엽니다. 끄면 시작할 때 해당 저장소만 엽니다(저장소 밖에서는 저장소 탭 없이 홈만). **다시 시작.** |
| `general.radar_enabled` | `true` | [Radar](radar.md): 탭, 팔레트 명령, `Alt+R`, 백그라운드 가져오기. 끄면 모두 숨겨지고 Radar를 위해 아무것도 가져오지 않습니다. 즉시 적용되며 `radar` 기능이 없는 빌드에는 표시되지 않습니다. |
| `general.startup_tab_in_repo` | `"current-repo"` | 시작한 폴더가 저장소 안에 있을 때 처음 여는 탭: `"current-repo"` (그 저장소의 탭, 없으면 새로 엽니다), `"last"` (마지막 종료 때 활성이던 탭), `"home"` 또는 `"radar"`. `--repo`로 지정한 저장소는 항상 자기 탭을 엽니다. `"last"`: `remember_tabs`가 꺼져 있거나 기억된 탭이 없으면 홈으로 열립니다. `"radar"`: Radar가 꺼져 있거나 빌드에 없으면 홈으로 열립니다. 시작할 때 한 번 읽으며, 적용하려면 재시작이 필요합니다. |
| `general.startup_tab_outside_repo` | `"home"` | 시작한 폴더가 저장소가 아닐 때(예: 사용자 폴더) 처음 여는 탭: `"home"`, `"last"` 또는 `"radar"`. `"last"`: `remember_tabs`가 꺼져 있거나 기억된 탭이 없으면 홈으로 열립니다. `"radar"`: Radar가 꺼져 있거나 빌드에 없으면 홈으로 열립니다. 시작할 때 한 번 읽으며, 적용하려면 재시작이 필요합니다. |
| `general.startup_tab_launcher` | `"last"` | GitPoulpi가 만든 바탕 화면 또는 시작 메뉴 바로 가기(`--launcher`를 전달합니다)로 시작할 때, 폴더와 관계없이 처음 여는 탭: `"home"`, `"last"` 또는 `"radar"`. 위의 두 설정보다 우선합니다. `"last"`: `remember_tabs`가 꺼져 있거나 기억된 탭이 없으면 홈으로 열립니다. `"radar"`: Radar가 꺼져 있거나 빌드에 없으면 홈으로 열립니다. 시작할 때 한 번 읽으며, 적용하려면 재시작이 필요합니다. |
| `general.group_worktree_tabs` | `true` | 저장소에 연결된 worktree의 탭을 그 저장소 탭 바로 뒤에 둡니다. worktree를 열 때, worktree 탭을 멀리 끌어 놓았을 때(그룹 옆으로 다시 붙습니다. 저장소 탭이 그룹의 머리이고 worktree가 그 뒤를 따릅니다), 이 설정을 켤 때 적용됩니다. 끄면 탭이 놓은 자리에 그대로 남습니다. |
| `general.undo_depth` | `100` | 실행 취소가 되돌릴 수 있는 작업 수. `0` = 무제한. |
| `general.conflict_detection` | `true` | 사전 충돌 감지: 현재 브랜치를 갈라져 나온 브랜치로 merge하면 충돌이 생길 때 Log에 배지를 표시합니다. 백그라운드에서 계산하며(메모리 안의 merge이므로 파일, 인덱스, ref는 바뀌지 않습니다) 저장소마다 끌 수 있습니다(`[preferences] conflict_detection`). 비교하는 기준 브랜치에는 자체 목록이 있습니다: [`[conflict_prevention]`](#conflict_prevention-기준-브랜치-목록). [merge 충돌 해결](merge-conflicts.md#충돌-방지)을 참조하세요. |
| `general.dev_mode` | 없음(자동) | 체크아웃에서 GitPoulpi를 빌드하는 사람을 위한 것이며 설정에는 표시되지 않습니다. 없으면 실행 중인 exe가 `<checkout>/target/<profile>/`에 있을 때 켜집니다(`target` 옆에 `Cargo.toml`과 `crates/gitpoulpi-tui`가 있음). `true` / `false`로 강제할 수 있습니다. 개발 모드는 `ui.launcher_build`만 사용할 수 있게 합니다. 체크아웃의 데스크톱 워크스페이스 빌드도 해당됩니다: `<checkout>/desktop/target/<profile>/`. |
| `general.journal_outside` | `true` | 셸이나 AI 에이전트가 브랜치, tag, stash, HEAD에 한 작업을 실행 취소 기록의 항목으로 기록하고 외부 작업으로 표시하여 `Ctrl+Z`로 되돌릴 수 있게 합니다. 파일 편집은 기록하지 않습니다. `undo_enabled`가 필요합니다. [실행 취소와 다시 실행](undo-redo.md#gitpoulpi-밖에서-한-변경)을 참고하세요. |
| `general.undo_enabled` | `true` | `false`: 실행 취소 기록을 아예 하지 않고(가장 빠름), 실행 취소 기록이 지워지며, 실행 취소/다시 버튼이 사라집니다. [실행 취소와 다시 실행](undo-redo.md)을 참고하세요. |
| `general.active_profile` | `""` | commit을 만들 때 사용하는 `[[profiles]]` 신원의 ID. 비어 있거나 이름이나 이메일이 빈 프로필이면 git의 `user.name` / `user.email`을 사용합니다. |
| `general.external_editor` | `""` | 파일의 *외부 편집기로 열기*에 쓰는 명령. 예: `code -r {file}`. 비어 있으면 설치된 경우 VS Code, 아니면 시스템 기본값. |
| `general.external_diff_tool` | `""` | *외부 diff 도구로 열기*에 쓰는 명령: `{local}`(commit된 / HEAD 버전), `{remote}`(작업 트리 / 인덱스 버전). 비어 있으면 `git difftool --no-prompt`. |
| `general.external_merge_tool` | `""` | 충돌 카드(바이너리, LFS 또는 너무 큰 파일)의 *외부 merge 도구로 열기*에 쓰는 명령: `{base}`, `{local}`(A, 현재), `{remote}`(B, 수신), `{merged}`(도구가 결과를 기록하는 파일. 도구가 성공적으로 종료하면 GitPoulpi가 스테이징합니다). 비어 있으면 `git mergetool --no-prompt`. |
| `general.file_explorer` | OS별 | *폴더에서 보기*에 쓰는 명령: `{path}`(파일), `{dir}`(그 폴더). 기본값: `explorer.exe /select,"{path}"`, `open -R "{path}"`, `xdg-open "{dir}"`. |

세 명령 템플릿은 먼저 인수로 분할되고(`"..."`가 한 단어로 묶음), 그다음 자리 표시자가
채워지므로 공백이 있는 경로도 하나의 인수로 유지됩니다. 셸은 사용되지 않습니다.

```toml
[[profiles]]                # commit identities (Settings > Profiles)
id = "work"
name = "Work"
author_name = "Jane Doe"
author_email = "jane@work.example"
```

## `config.toml`의 `[ui]`

어떤 인터페이스를 쓰든 같은 `[ui]` 키는 소수입니다. 이 컴퓨터의 외부 도구, 이 설치의 식별 정보, 아바타를 어느 네트워크 서비스에 질의할지, 그리고 `log --format mermaid`의 기본값입니다. 이 키들은 `config.toml`에서만 읽습니다. 나머지 `[ui]` 키는 [`tui.toml`](tui-toml.md#tuitoml의-ui)에 있습니다.

**폴더를 다른 곳에서 열기**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.terminal_launch` | `"auto"` | 레거시. 아래와 [열기 위치](open-in.md)를 참고하세요. 예전 *여기서 터미널*이 터미널을 여는 방식: `auto`(`ui.launch` 프리셋, 없으면 `$TERMINAL`, `xdg-terminal-exec`, Windows Terminal, Terminal), 프리셋 또는 `custom`. |
| `ui.terminal_launch_command` | `""` | `custom` 템플릿. `{repo}`는 폴더입니다. |
| `ui.open_in` | *(없음)* | [열기 위치](open-in.md) 목록. `label`과 `command`를 가진 테이블 배열 `[[ui.open_in]]`입니다. 없으면 "아직 구성되지 않음"을 뜻하며, 목록은 레거시 `ui.terminal_launch*` 키(`auto`가 아닌 값은 첫 항목이 됨), OS 파일 탐색기, 환경에서 감지한 멀티플렉서와 터미널(herdr, tmux, zellij, WezTerm, kitty, Windows Terminal, ...), `PATH`에서 찾은 편집기로부터 계산됩니다. 설정에서 처음 저장할 때 목록이 기록됩니다. `open_in = []`는 빈 목록입니다. `config set`으로는 설정할 수 없습니다(파일을 편집). |
| `ui.open_in_default` | `""` | "기본 위치에서 열기"가 실행하는 항목의 레이블. 비어 있거나 알 수 없는 값이면 첫 항목. |

**`ui.open_in` 명령**은 먼저 인수로 분할되고(공백, `'...'`, `"..."`), 그다음 각 인수 안에서 변수가 치환되므로 공백이 있는 폴더도 하나의 인수로 유지됩니다. 명령이 셸을 시작하지 않는 한(`sh -c '... "$GITPOULPI_CWD"'`) 셸은 사용되지 않습니다. 변수: `${cwd}`(탭의 폴더), `${repo}`(저장소 루트), `${name}`(폴더의 기본 이름), `${branch}`(detached 상태에서는 비어 있음), `${web_url}`(`origin` 리모트가 GitHub 또는 GitLab 프로젝트이면 그 웹 페이지, 아니면 비어 있음. 이를 사용하는 항목은 비어 있으면 실행을 거부함), `${env:NAME}`(설정되지 않았으면 비어 있음). 예전 `{repo}`는 여전히 `${cwd}`를 뜻합니다. 그 밖의 `${...}`는 그 이름을 알려 주는 오류입니다. 예시:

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

레거시: `ui.terminal_launch`와 `ui.terminal_launch_command`는 여전히 읽히지만(`ui.open_in`이 없는 동안 목록의 초기값이 됩니다. `custom`은 `{repo}`가 `${cwd}`로 바뀐 "Terminal (custom)"이 되고, 프리셋 ID는 그 프리셋이 됩니다) `ui.open_in`으로 대체되었습니다.

**이미지 편집기**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.image_editors` | *(없음)* | "편집 프로그램" 이미지 편집기. `label`과 `command`를 가진 테이블 배열 `[[ui.image_editors]]`입니다. 없으면 "아직 구성되지 않음"을 뜻하며, 목록은 이 컴퓨터에서 감지한 편집기(`PATH`의 프로그램, Flatpak 설치, Windows의 알려진 설치 폴더, macOS의 `/Applications`)와 그다음 OS 기본 앱입니다. 설정에서 처음 저장할 때 목록이 기록됩니다. `image_editors = []`는 빈 목록입니다. `config set`으로는 설정할 수 없습니다(파일을 편집). |
| `ui.image_editor_default` | `""` | "기본 편집 프로그램"이 실행하는 편집기의 레이블. 비어 있거나 알 수 없는 값이면 첫 항목. |

**`ui.image_editors` 명령**은 먼저 인수로 분할되고(공백, `'...'`, `"..."`), 그다음 각 인수 안에서 변수가 치환되므로 공백이 있는 경로도 하나의 인수로 유지됩니다. 셸은 사용되지 않습니다. 변수: `${file}`(이미지의 절대 경로), `${dir}`(그 폴더), `${name}`(파일 이름), `${repo}`(저장소 루트. 임시 사본에서는 비어 있음), `${env:NAME}`(설정되지 않았으면 비어 있음). 그 밖의 `${...}`는 그 이름을 알려 주는 오류입니다. 작업 트리 파일이 아닌 이미지(commit의 버전, 인덱스, 삭제된 파일)는 **읽기 전용 임시 사본**으로 열리므로 편집기가 저장소를 건드릴 수 없습니다. 명령줄이 없는 편집기(Microsoft Store의 Affinity Photo, 일부 Photoshop 설치)는 프리셋에 없으므로 사용자 지정 항목을 작성하세요. 예시:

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

**런처와 식별 정보**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.logo_color` | `""` | 정보 창의 로고 색 구성, 슬러그(`violet`, `orange`, `teal`, `ocean`, `magenta`, `candy`, `coral`, `green`, `cyan`, `indigo`, `lavender`, `sun`, `mint`, `slate`). 비어 있거나 알 수 없는 값이면 빌드의 기본값(`lavender`). 정보에서 로고를 클릭하거나 색을 고르면 기록됩니다. |
| `ui.command_alias` | `""` | 터미널에서 GitPoulpi를 시작하는 명령의 이름, 예를 들어 `gp`(설정 > 런처, `gitpoulpi alias create`). 비어 있으면 없음입니다. 영문자, 숫자, `-`, `_`, `.`만 쓸 수 있습니다. **만들기: 명령 별칭** 버튼이 쓰는 이름일 뿐이며 만들기 전에는 아무것도 생기지 않습니다. |
| `ui.command_alias_add` | `""` | `gitpoulpi --add`를 실행하는 두 번째 명령의 이름, 예를 들어 `gpa`. 현재 폴더를 이미 실행 중인 GitPoulpi의 새 탭으로 엽니다(설정 > 런처, `gitpoulpi alias create gpa --add`). 비어 있으면 없음입니다. 이름 규칙은 같으며, **만들기** 버튼이 `ui.command_alias`와 함께 만듭니다. |
| `ui.launcher_build` | `"current"` | 개발 모드 전용(`general.dev_mode` 참고. 그때만 설정 > 런처에 표시되며 그 밖에는 무시됨). `"current"`: 바로 가기와 명령 별칭이 자신을 만든 빌드를 시작합니다. `"newest"`: 체크아웃의 `target/dist`와 `target/release` 중 가장 최근에 빌드된 것을 클릭할 때마다 판단해 시작하며, 어느 빌드를 시작해도 바로 가기를 다시 쓰지 않습니다. 데스크톱 프로그램에서는 `"newest"`가 `desktop/target/dist`와 `desktop/target/release` 중에서 고르며, 터미널 빌드는 고르지 않습니다. |

**아바타 조회**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.avatar_sources` | `"gravatar_hosting"` | 조회 순서: `hosting_gravatar`, `gravatar_hosting`, `gravatar`, `hosting`. GitLab 호스트는 연결된 프로필을 통해서만 질의합니다. |

**Mermaid 기본값**(`log --format mermaid`. Log의 Mermaid gitGraph로 복사는 팝업에서 고른 값을 기억합니다)

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.mermaid_detail` | `refs` | Log의 Mermaid gitGraph로 복사의 상세 수준: `structure`, `refs`, `subjects`, `full`(팝업에서 기억되며 `log --format mermaid`의 기본값). |
| `ui.mermaid_orientation` | `lr` | 그 그래프의 방향: `lr`(왼쪽에서 오른쪽) 또는 `tb`(위에서 아래). |
| `ui.mermaid_fence` | `false` | 복사한 Mermaid 스크립트를 `mermaid` 코드 펜스로 감쌉니다. |
| `ui.mermaid_subject_width` | `40` | Mermaid id에서 커밋 제목을 이 글자 수로 자릅니다(`subjects`, `full`). |

## `[editor]`

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `editor.tab_size` | `4` | 탭 정지당 열 수, 1~8(편집기와 diff). |
| `editor.eol` | `"auto"` | 내장 편집기가 기록하는 줄 끝: `auto`(파일의 것을 유지), `lf`, `crlf`. |
| `editor.syntax_highlighting` | `true` | 편집기의 언어별 색상. |
| `editor.line_numbers` | `true` | 편집기와 diff의 줄 번호. |
| `editor.follow_selection` | `true` | 편집기가 열려 있는 동안 오른쪽 창에서 다른 파일을 선택하면 그 파일도 편집기에서 열리며, 저장하지 않은 변경 사항이 있으면 먼저 저장할지 묻습니다. 편집할 수 없는 파일은 기본 보기로 열립니다. commit의 파일을 고르면 편집기를 떠나 그 diff가 열립니다. |

## `[git]`, `[credentials]`, `[ssh]`

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `git.pull_mode` | `"merge"` | Pull(버튼, `Ctrl+G p`, `Git: Pull`)이 하는 일: `merge`(가능하면 fast-forward), `ff_only`, `rebase`. 항상 git에 명시적으로 전달됩니다. 예전 `fetch_all`은 `merge`로 읽힙니다. |
| `git.push_behavior` | `"direct"` | `direct`는 기본 리모트로 push합니다. `ask`는 먼저 리모트 메뉴를 표시합니다. |
| `git.push_group_preflight` | `true` | 브랜치를 여러 리모트로 push하기 전에 모든 대상을 먼저 확인합니다(`ls-remote`, 그리고 해당 리모트와 다를 때만 fetch). 그래서 뒤쪽 리모트의 문제가 첫 push 전에 발견됩니다. |
| `git.commit_graph_maintenance` | `true` | 열려 있는 각 저장소의 git commit-graph 파일(`objects/info/commit-graph`, libgit2도 읽는 유일한 파일)을 최신으로 유지합니다. 데몬은 파일이 없거나 어떤 브랜치 끝이 그 안에 없을 때(새 commit, fetch) `git commit-graph write --reachable --changed-paths`로 씁니다. 저장소에 대한 요청 몇 초 뒤에, 낮은 우선순위로, 한 번에 하나씩 쓰며, 다른 쓰기 주체의 잠금을 무시하지 않습니다. `core.commitGraph = false`를 따릅니다. `false`: GitPoulpi는 쓰지 않습니다. git 자체도 기본적으로 이 파일을 유지하고(`gc.writeCommitGraph`) 이는 설정이 아니라 캐시이므로 기본값이 켜짐입니다. 구성은 아무것도 바뀌지 않습니다. 즉시 적용됩니다. |
| `git.merge_fast_forward` | `"never"` | 직접 시작하는 merge(브랜치 메뉴, 드래그 앤 드롭, 팔레트, `gitpoulpi merge`)에서 브랜치를 fast-forward할 수 있을 때의 동작: `never`는 항상 merge commit을 만들고(`--no-ff`), `allowed`는 가능하면 fast-forward하며(git 기본값, `merge.ff`가 적용됨), `only`는 fast-forward하거나 거부합니다. 저장소 자체의 선택(설정 > Merge 옵션, 그 `repo-state.toml`의 `merge_fast_forward`)이 우선하며, CLI의 `--ff`, `--no-ff`, `--ff-only`는 둘 다보다 우선합니다. 즉시 적용됩니다. |
| `git.default_encoding` | `"utf-8"` | 유효한 UTF-8이 **아닌** 텍스트(파일 내용, blame, diff, `encoding` 헤더가 없는 commit 메시지)의 인코딩: 모든 WHATWG 레이블(`windows-1252`, `shift_jis`, ...). 표시 전용이며 스테이징은 다시 인코딩하지 않습니다. 저장소가 재정의할 수 있습니다. |
| `git.lfs_enabled` | `true` | Git LFS를 표시하고 제어합니다. 저장소가 재정의할 수 있습니다. [Git LFS](lfs.md)를 참고하세요. |
| `git.lfs_autofix_filters` | `true` | LFS를 사용하는 저장소를 pull 또는 push하기 전에, 누락된 LFS 필터 / pre-push 훅을 설치합니다(`git lfs install --local`, 이 저장소에만 해당). [Git LFS](lfs.md)를 참고하세요. |
| `git.autocrlf`, `git.eol` | `"unset"`, `"native"` | *사용하지 않음*: 저장소의 `core.autocrlf` / `core.eol`은 git 자체 설정이며 설정 > Git 및 인코딩(또는 `gitpoulpi repo-config`)에서 편집합니다. `core.fsmonitor`와 `core.untrackedCache`도 마찬가지입니다(이 페이지의 스위치는 `true`를 쓰거나 키를 제거합니다). |
| `credentials.https_mode` | `"credential_helper"` | fetch, pull, push, clone의 HTTPS 인증: `credential_helper`(git의 것), `prompt`(도우미를 무시. git이 터미널에서 묻기 때문에 백그라운드 데몬에서는 실패함), `none`(공개 리모트만). 예전 `encrypted_file` 값은 `credential_helper`로 읽힙니다. |
| `ssh.key_type` | `"ed25519"` | *키 쌍 생성*이 만드는 유형: `ed25519`, `rsa`(4096비트), `ecdsa`(NIST P-256). 파일은 `gitpoulpi_<type>`입니다. SSH 자체는 항상 ssh-agent와 ssh 설정을 사용합니다. |
| `ssh.private_key_path`, `ssh.public_key_path` | 설정 안 됨 | *키 쌍 생성*이 기록합니다. `ssh.private_key_path`가 설정되어 있으면 fetch, pull, push, clone이 `GIT_SSH_COMMAND=ssh -i "<key>" -o IdentitiesOnly=yes`로 git을 실행합니다. 개인 키 경로가 비어 있으면 `ssh.public_key_path`가 같은 일을 합니다(ssh가 일치하는 agent 키를 고름). 환경의 `GIT_SSH_COMMAND`/`GIT_SSH` 또는 git 설정의 `core.sshCommand`(저장소별 고정, `gitpoulpi ssh-command set --key`)가 우선합니다. 전송 직전마다 읽으므로 변경 사항은 다음 전송에 적용됩니다. |

## `[git_backend]` (git 작업을 어떤 구현이 하는가)

설정 > **Git 백엔드**. 즉시 적용: 데몬이 요청마다 이 값을 읽으므로 변경은 다시
시작하지 않고 다음 작업부터 적용됩니다(데몬을 시작할 때 준 `--backend` 플래그는
기본 백엔드에 대해 여전히 우선합니다).

```toml
[git_backend]
main = "system-git"           # 없음: general.default_backend, 그것도 없으면 libgit2

[git_backend.operations]
status = "libgit2"            # 없음 또는 "inherit": 기본 백엔드
```

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `git_backend.main` | 설정 안 됨(libgit2) | `libgit2`(프로세스 안에서 동작하며 대부분의 읽기에서 프로세스를 시작하지 않습니다. git과 똑같이 할 수 없는 일은 여전히 `git` 프로그램에 넘깁니다), `system-git`(설치된 `git`) 또는 `wsl`(WSL 배포판 안의 git, Windows 전용, [WSL의 git](#wsl의-git) 참조). 예전 단어 `git2`와 `system`도 받아들입니다. |
| `git_backend.wsl_distro` | `""` | `wsl`이 git을 실행하는 WSL 배포판(`wsl --list`가 보여 주는 이름). 비어 있으면: WSL의 기본 배포판. 저장소 자체의 값이 우선합니다. |
| `git_backend.operations.repository` | `"inherit"` | 저장소 열기 및 만들기(아직 저장소가 없으므로 저장소 자체의 선택은 적용되지 않음). |
| `git_backend.operations.status` | `"inherit"` | 상태와 rebase 상태. LFS 저장소에서, 그리고 rebase가 진행 중일 때는 libgit2도 `git`을 씁니다. |
| `git_backend.operations.log` | `"inherit"` | Log, commit 메시지와 통계, reflog, mailmap 이름. 경로로 거른 로그에는 libgit2도 `git`을 씁니다. 전체 commit 수는 `log.commit_count`입니다. |
| `git_backend.operations.diff` | `"inherit"` | diff. LFS 저장소의 작업 트리와 인덱스 diff에는 libgit2도 `git`을 씁니다. |
| `git_backend.operations.blame` | `"inherit"` | blame. |
| `git_backend.operations.files` | `"inherit"` | 파일 내용, 트리 목록, 트리 검색, LFS 포인터 목록. |
| `git_backend.operations.refs` | `"inherit"` | 브랜치, 태그, 리모트, stash, worktree, 서브모듈 목록. 리비전 조회, merge base, ahead/behind. |
| `git_backend.operations.conflicts` | `"inherit"` | 충돌 목록과 단계, 충돌 예측. 충돌이 생긴 뒤의 목록 표시와 파일의 3-way merge에는 `git`을 씁니다. |
| `git_backend.operations.stage` | `"inherit"` | 스테이징, 스테이징 해제, 버리기. hunk와 줄, 그리고 LFS 저장소의 모든 것에는 `git`을 씁니다. |
| `git_backend.operations.commit` | `"inherit"` | commit. commit 훅이 있거나 merge, cherry-pick, revert를 마무리할 때는 libgit2가 commit을 `git`에 넘깁니다. |
| `git_backend.operations.branches` | `"inherit"` | 만들기, 이름 변경, 삭제, upstream 설정, fast-forward. 체크아웃된 브랜치의 fast-forward와 LFS 저장소의 모든 것에는 `git`을 씁니다. |
| `git_backend.operations.tags` | `"inherit"` | 태그 만들기, 삭제, 주석 달기, 이동. |
| `git_backend.operations.reset` | `"inherit"` | reset: libgit2는 `soft`만 하며, `mixed`와 `hard`는 항상 `git`을 씁니다. |
| `git_backend.operations.reword` | `"inherit"` | reword와 amend. |
| `git_backend.operations.config` | `"inherit"` | 저장소의 git 구성, SSH 명령, 리모트 URL(아직 URL이 없는 리모트는 `git`을 씀). |
| `git_backend.operations.snapshots` | `"inherit"` | 실행 취소 기록의 스냅숏. 실행 취소 기록 자체는 무엇을 고르든 libgit2를 먼저 시도합니다. |

위의 각 `git_backend.operations.*` 키는 `inherit`, `libgit2`, `system-git` 또는 `wsl`(Windows 전용)을 받습니다.

git 프로그램만 하는 계열은 `inherit`, `system-git` 또는 `wsl`(Windows 전용)을 받습니다. `libgit2`도 받아들이지만 이 계열을 맡지는 않습니다. `inherit`는 기본 백엔드가 git 프로그램(`system-git` 또는 `wsl`)이면 그것을, 아니면 `system-git`을 사용합니다.

| 키 | 기본값 | 대상 |
|---|---|---|
| `git_backend.operations.network` | `"inherit"` | fetch, pull, push, clone, 리모트 점검, 리모트 ref. |
| `git_backend.operations.checkout` | `"inherit"` | checkout, 체크아웃된 추적 브랜치, `reset --keep`. |
| `git_backend.operations.merge` | `"inherit"` | merge. |
| `git_backend.operations.rebase` | `"inherit"` | rebase. |
| `git_backend.operations.cherry_pick_revert` | `"inherit"` | cherry-pick과 revert. |
| `git_backend.operations.stash` | `"inherit"` | stash. |
| `git_backend.operations.worktrees` | `"inherit"` | worktree. |
| `git_backend.operations.submodules` | `"inherit"` | 서브모듈. |
| `git_backend.operations.rewrite` | `"inherit"` | 기록 다시 쓰기, commit 분할, mailmap 편집. |
| `git_backend.operations.lfs` | `"inherit"` | Git LFS. |
| `git_backend.operations.patches` | `"inherit"` | 패치 파일, `git am`, hunk 버리기. |
| `git_backend.operations.file_history` | `"inherit"` | 파일 기록. |
| `git_backend.operations.patch_ids` | `"inherit"` | patch-id 동등성(`git cherry`). libgit2의 patch-id는 git이 비교하는 것과 다릅니다. |
| `git_backend.operations.remotes` | `"inherit"` | 리모트 추가, 이름 변경, 제거. |
| `git_backend.operations.conflict_resolution` | `"inherit"` | 충돌 해결. |
| `git_backend.operations.sparse_checkout` | `"inherit"` | 스파스 체크아웃. |
| `git_backend.operations.file_edits` | `"inherit"` | ignore, 속성, 줄 끝 편집, 파일 삭제. |
| `git_backend.operations.recovery` | `"inherit"` | 중단된 작업, 인덱스 잠금, 잃어버린 commit. |

`gitpoulpi config set`은 Windows가 아닌 곳에서 `wsl`을 거부합니다. 그것을 지정한 파일(Windows 컴퓨터에서 동기화된 것)은 그래도 로드되며, 그 환경에서는 시스템 git이 그 작업을 합니다. `--backend` 플래그는 `git2`와 `system`만 압니다.

저장소는 자신의 `repo-state.toml`(`[preferences.git_backend]`, 같은 형태)에서 이를
재정의합니다. 강한 것부터: 작업에 대한 저장소의 선택, 저장소의 `main`, 작업에
대한 전역 선택, 전역 `main`.

### WSL의 git

`wsl`은 Linux용 Windows 하위 시스템의 Linux 배포판 안에서 git을 실행합니다. WSL, 배포판, 그 안의 git 2.34 이상이 필요합니다. 그렇지 않으면 그곳으로 보낸 각 작업이 무엇이 없는지 알려 주는 메시지와 함께 실패하고, 설정에서도 이 선택지는 나타나지 않습니다. GitPoulpi는 모든 git 명령을 위해 배포판마다 `wsl.exe` 하나를 시작하며(`wsl.exe`를 시작하는 비용은 대부분의 git 명령보다 훨씬 큽니다), 처음 사용할 때 배포판의 `~/.cache/gitpoulpi/`에 복사한 작은 도우미를 실행합니다. WSL 1과 WSL 2 배포판 모두 동작합니다. GitPoulpi는 `wsl.exe`와만 통신합니다. Windows 드라이브에 있는 저장소에는 보통 WSL 1이 git에 더 빠르고(드라이브를 직접 읽습니다. WSL 2는 파일 공유 계층을 거칩니다), 배포판 자체 파일 시스템 안의 저장소에는 WSL 2가 더 빠릅니다.

| 항목 | 동작 |
|---|---|
| 경로 | Windows 경로는 WSL 경로로, 또 그 반대로 바뀝니다. `C:\x`는 `/mnt/c/x`, `\\wsl.localhost\<distro>\x`(또는 `\\wsl$\...`)는 그 배포판의 `/x`입니다. 다른 배포판 안이나 네트워크 공유에 있는 저장소에는 접근할 수 없습니다. |
| 줄 끝 | Git for Windows는 보통 자체 설정에 `core.autocrlf`를 두는데, WSL의 git은 이를 읽지 않습니다. Windows 드라이브의 작업 트리에서는 GitPoulpi가 Windows의 `core.autocrlf`와 `core.eol`을 WSL의 git에 시스템 설정으로 넘겨 둘이 같은 파일을 보게 합니다. WSL의 `~/.gitconfig`와 저장소 자체 설정은 여전히 우선합니다. |
| 파일 모드 | Windows 드라이브에서는 파일이 Linux에 실행 가능으로 보입니다. Git for Windows가 만든 저장소는 `core.filemode = false`이며 WSL의 git도 이를 따릅니다. Windows 드라이브에서 WSL의 git이 만든 저장소는 git 자신에게서 같은 답을 얻습니다. |
| 저장소마다 한쪽 | Git for Windows와 WSL의 git은 인덱스에 서로 다른 파일 세부 정보를 기록하므로, 한쪽이 갱신하면 다른 쪽은 모든 파일을 다시 읽습니다. 저장소는 한쪽에서만 쓰세요. 저장소의 인덱스 작업이 둘로 나뉘면 설정과 로그가 경고합니다. |
| 리모트와 설정 | 저장소 설정에 쓰이는 값은 표기가 그대로 유지되므로 Windows 도구도 계속 쓸 수 있습니다. `C:\x\repo.git`로 추가한 리모트는 그대로 남고, WSL의 git은 GitPoulpi가 네트워크 명령마다 넘겨 주는 URL 재작성으로 그곳에 닿습니다(Git LFS의 `file:///C:/...` 형식도 마찬가지). Windows 경로가 들어 있는 다른 설정 값(자격 증명 도우미나 훅 명령, 서명 키, `lfs.url`)은 변환되지 않습니다. |
| 인덱스 갱신 | 인덱스의 파일 세부 정보를 확인 없이 믿는 명령(`reset`, `read-tree`, `sparse-checkout`) 앞에서 GitPoulpi는 WSL의 git을 위해 인덱스를 갱신합니다. Git for Windows가 기록한 세부 정보 때문에 파일이 수정되었다며 거부되는 일을 막습니다. |
| worktree | WSL의 git이 만든 worktree는 `.git` 파일에 Linux 경로를 기록하므로 Windows 도구가 따라갈 수 없습니다(반대도 마찬가지). |
| Reftable | reftable 형식을 쓰는 저장소는 배포판에 git 2.45 이상이 필요합니다. |
| 자격 증명 | WSL의 git은 자체 설정의 자격 증명 도우미를 사용합니다. Git for Windows의 Credential Manager를 공유하려면 WSL에서 `git config --global credential.helper "/mnt/c/Program Files/Git/mingw64/bin/git-credential-manager.exe"`를 설정하세요. GitPoulpi에서 설정한 저장소 자체의 로그인은 계속 적용되며 프로그램 경로는 변환됩니다. |
| SSH | 배포판 자체의 `ssh`, 키, 에이전트를 사용합니다. Windows 드라이브에 있는 키 파일은 그곳에서 보통 ssh가 거부합니다(권한이 너무 열려 보이기 때문). |
| 훅, LFS, 서명 | 훅은 Linux에서(Linux 도구로) 실행됩니다. Git LFS에는 배포판에 설치된 `git-lfs`가 필요합니다. 서명에는 배포판의 `gpg` 또는 ssh를 사용합니다. |

## `[[integrations]]` (호스팅과 이슈 트래커)

설정 > 연동 또는 `gitpoulpi hosting integrations add`가 기록합니다. 모든 종류에 클라이언트가
있습니다(개인 토큰만 지원하며 OAuth는 없음).

```toml
[[integrations]]
id = "corp"                         # what --id takes; the token is stored under integration:corp
kind = "gitlab_self_managed"        # github | github_enterprise | gitlab | gitlab_self_managed | ...
url = "https://gitlab.example.com"  # the API root is derived from it
token_ref = "integration:corp"      # a reference, never the token
name = "Corp GitLab"                # optional display name
account = "me@example.com"          # optional, see below
enabled = true                      # false: ignored for host matching
```

자체 호스팅 서버는 평문 http일 수 있습니다. `url = "http://localhost:3000"`은 입력한 그대로
유지됩니다(스킴과 포트가 모든 요청에 쓰이며, 그 호스트의 리모트가 이 프로필과 일치합니다). 평문 http로
보낸 토큰은 암호화되지 않은 채 전송되므로, http는 로컬 또는 신뢰할 수 있는 네트워크에서만 사용하세요.

`kind`는 `azure_devops`, `azure_devops_server`, `bitbucket`, `bitbucket_data_center`,
`jira_cloud`, `jira_data_center`, `trello`, `gitea`, `forgejo`, `linear`, `youtrack`, `redmine`, `gerrit`도 허용합니다
(Gitea와 Forgejo는 클라이언트 하나를 공유하며, Forgejo 프로필의 기본값은 `https://codeberg.org`입니다). Jira, Trello,
Linear, YouTrack, Redmine은 이슈 트래커 전용이고, Gerrit은 리뷰 전용입니다(변경이 곧 pull request이며 이슈는 없습니다).
Bitbucket Cloud에는 이슈 트래커가 없습니다.

`account`는 토큰 옆에 두는 비밀이 아닌 신원 정보로, 대부분의 종류에서는 비어 있으며 생략됩니다.
`jira_cloud`와 `bitbucket`에서는 Atlassian 계정 이메일(Bitbucket 계정이 비어 있으면 워크스페이스
또는 저장소 액세스 토큰을 뜻하며 Bearer로 전송됨), `trello`에서는 API 키, `gerrit`에서는 사용자 이름(토큰은 그 HTTP 비밀번호이며 HTTP basic으로 전송됨)입니다. 비밀은 여전히
토큰 하나뿐입니다. `azure_devops`의 `url`은 `https://dev.azure.com/<organization>`입니다.
`https://<organization>.visualstudio.com` URL은 같은 조직으로 읽힙니다.
`azure_devops_server`에서는 `https://tfs.example.com/tfs/DefaultCollection` 같은 컬렉션
루트입니다.

`user`(연결된 계정)와 `ssh`(프로필의 키 선택)는 자동으로 기록됩니다. 토큰은
`GITPOULPI_TOKEN_<ID>`(ID는 대문자, 영숫자가 아닌 문자는 `_`)에서, 없으면 저장된 토큰에서,
없으면 하나의 프로필만 그 호스트를 사용할 때 해당 호스트의 자격 증명 도우미에서 가져옵니다
(GitHub와 GitLab 프로필만 해당. 다른 종류는 자격 증명 도우미를 읽지 않음). 자세한 내용:
[호스팅과 이슈 트래커 연동](hosting-integration.md). 예전 `[[hosting]]` 테이블은 *사용하지
않습니다*.

`local_markdown`(Markdown 노트 폴더를 이슈 소스로 사용)에서 `url`은 각 저장소 기준 상대 경로 또는 절대 경로의 폴더이며 토큰은 없습니다.
선택적인 `[integrations.local]` 테이블은 `statuses`(보드의 열 순서, 기본값 `todo`, `doing`, `done`), `done_status`(기본값 `done`),
`reference_prefix`(`LOC`이면 `LOC-12`로 표시), `me`("나에게 할당됨"이 뜻하는 사람)를 정합니다.
[로컬 이슈와 Obsidian](local-issues.md)을 참조하세요.

### `git_https` (git over HTTPS에 이 계정 사용)

코드 호스트 프로필의 선택 키이며 기본값은 `false`(생략)입니다:

```toml
[[integrations]]
id = "gitlab"
kind = "gitlab_self_managed"
url = "https://gitlab.example.com"
git_https = true   # gitlab.example.com의 https:// 리모트에 대한 fetch, pull, push가 이 토큰으로 로그인합니다
```

켜면 프로필 호스트의 `https://` 리모트가 있는 모든 저장소가 시스템 자격 증명 도우미 대신
프로필의 토큰을 git에 사용합니다(Git Credential Manager 창이 뜨지 않음). 우선순위는 높은 쪽부터:
저장소 자체의 `repo-auth` HTTPS 설정, 그다음 이 기본값, 그다음 시스템 도우미입니다.
`gitpoulpi repo-auth show`는 실제로 쓰이는 출처를 알려 줍니다(`https_source`: `repository`,
`integration_default` 또는 `system`, 그리고 `https_source_text`, 예: `integration default: gitlab`).
명시적인 `repo-auth set --https integration:<id>`와 같은 거부 규칙이 적용됩니다: 토큰은 프로필
자신의 호스트에만, `https`로만 전송되며, 비활성화되었거나 신뢰되지 않았거나 토큰이 없는 프로필은
컴퓨터 자체의 자격 증명으로 대체하지 않고 전송을 거부합니다. 리모트가 ssh이거나 다른 호스트이거나
일반 `http`인 저장소는 영향을 받지 않습니다. 호스트마다 프로필 하나만 켤 수 있습니다: 두 번째 프로필에
켜는 것은 거부됩니다(손으로 편집한 파일에 둘이 있으면 파일 순서상 첫 번째로 읽히며 `repo-auth show`가
경고합니다). `gitpoulpi hosting integrations git-https <id> --enabled on|off` 또는
설정 > 연동(연결된 프로필의 체크박스)에서 설정합니다. 다른 호스트에도 리모트가 있는 저장소는
명시적인 `repo-auth` 설정을 유지해야 합니다: 기본값 아래에서는 그 다른 호스트가 이 프로필에서
자격 증명을 받지 못하고 프롬프트도 뜨지 않습니다.

### `[integrations.radar]` (계정 전체 목록)

코드 호스트 프로필(GitHub, GitLab, Gitea, Forgejo, Azure DevOps, Bitbucket Data Center, Gerrit; Bitbucket Cloud는 제외)의 선택적 테이블입니다. 없으면 모든 키가 꺼진 것과 같습니다. `gitpoulpi hosting integrations radar`가 쓰고, `gitpoulpi hosting radar`와 Radar가 읽으며, 설정 > 연동(연결된 프로필의 Radar 블록)에서 편집합니다.

```toml
[integrations.radar]
review_requests = true    # requests waiting for my review, every repository
open_requests = false     # every open request of my namespaces
include_drafts = false    # keep draft requests in these lists
assigned_issues = true    # open issues assigned to me, every repository
namespaces = ["acme", "orbit/products"]  # one entry per line in Settings; empty = no limit
namespaces_regex = false  # true: each entry is a regular expression over the full repository path
review_mode = "ask"       # ask | clone | api
```

| 키 | 기본값 | 의미 |
|---|---|---|
| `review_requests` | `false` | 저장소의 클론 여부와 관계없이 내 리뷰를 요청한 열린 요청 |
| `open_requests` | `false` | 내 네임스페이스와 내가 속한 각 org 또는 그룹(또는 `namespaces`)의 열린 요청 전부. "토큰이 볼 수 있는 모든 것"은 아닙니다 |
| `include_drafts` | `false` | 이 값을 켜지 않으면 초안 요청은 이 목록에서 제외됩니다 |
| `assigned_issues` | `false` | 나에게 할당된 열린 이슈, 모든 저장소 |
| `namespaces` | `[]` | 모든 목록(리뷰 요청, 할당된 이슈, 열린 요청)이 유지할 저장소. 비어 있으면 제한 없음이며, 이때 `open_requests`는 내 네임스페이스와 소속된 모든 곳을 검색합니다(GitHub: 최대 12개 검색, GitLab: 그룹 10개와 소유 프로젝트 10개, Gitea, Forgejo, Gerrit: 10개). 항목은 저장소의 전체 경로(`group/sub/project`, Azure DevOps는 `Project/repo`, Bitbucket Data Center는 `KEY/repo`)와 같거나 `/`에서 끝나는 경로 접두사이면 일치합니다. `orbit`은 `orbit/products/x`를 유지하고 `orbitx/y`는 유지하지 않으며 대소문자는 무시합니다. 설정은 한 줄에 항목 하나를 보여 주며, 이전 파일에 쉼표로 구분한 문자열 하나(`"orbit, formation"`)가 있어도 계속 읽히고 목록으로 다시 저장됩니다 |
| `namespaces_regex` | `false` | 각 `namespaces` 항목을 저장소의 전체 경로에 쓴 그대로 일치시키는 정규 표현식으로 읽습니다(그래서 `^orbit/(products\|infra)/`는 시작에 고정되고, `^`나 `$`가 없으면 경로 어디서든 일치하며, 대소문자를 무시하려면 `(?i)`를 붙입니다). 이때 `open_requests`는 소속된 모든 곳을 검색하고 표현식이 행을 걸러 냅니다. 잘못된 표현식은 설정의 필드 아래에 표시되고 저장되지 않으며, 직접 편집한 파일에서는 메모와 함께 목록이 비게 됩니다 |
| `review_mode` | `"ask"` | 클론되지 않은 저장소의 요청을 리뷰할 때의 동작: `ask`, `clone`(클론한 뒤 리뷰) 또는 `api`(호스트 API로 리뷰) |

응답은 프로필별로 `config.toml` 옆의 `radar-account.json`에 5분간 캐시됩니다. 이 파일은 캐시이므로 삭제해도 안전합니다.

### 신뢰 저장소(`config.toml`에 없음)

각 연동과 API 키 AI 프로필이 무엇에 대해 신뢰받았는지(주소, 계정 id, 고정된 인증서 키, 일반 http 허용 여부)는 사용자만 접근할 수 있는 비공개 데이터 폴더의 `trust.toml`(`<data>/private/trust.toml`: Windows는 `%APPDATA%\GitPoulpi\private\`, Linux는 `~/.local/share/gitpoulpi/private/`)에 있습니다. 설정을 편집할 수 있는 사람이 편집만으로 신뢰를 넓힐 수 없어야 하므로 의도적으로 `config.toml`에 포함하지 않습니다. `gitpoulpi hosting integrations trust`와 `gitpoulpi ai trust`로 변경하세요([보안 확인](hosting-integration.md#보안-확인) 참고). 이 파일은 직접 편집하는 것이 아니라 GitPoulpi가 다시 씁니다.

## `[mcp]` (AI 에이전트가 할 수 있는 일)

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `mcp.allow_mutations` | `false` | 꺼짐: 무언가를 바꾸는 MCP 도구가 거부됩니다. 읽기, `ui_*`, 제안은 계속 동작합니다. `true`이면 에이전트가 저장소를 바꿀 수 있습니다. |
| `mcp.mutation_allowlist` | `[]` | 비어 있지 않으면 이 도구 이름만 변경할 수 있습니다(`["stage", "commit"]`). |
| `mcp.allow_ui` | `true` | `false`: 창을 움직이는 `ui_*` 도구를 거부합니다(`ui_state` / `ui_viewers`는 제외). |
| `mcp.ui_control` | `"ask"` | `ask`(창에 확인용 칩이 표시됨), `auto`(바쁘지 않으면 적용), `off`. 서버 명령의 `--ui-control`이 에이전트별로 이를 재정의합니다. `gitpoulpi ui show`에도 적용됩니다. |
| `mcp.allow_ui_propose` | `false` | `ui_propose_*` / `gitpoulpi ui propose`를 허용합니다: 미리 채워진 대화상자를 사용자가 직접 확인합니다. |
| `mcp.allow_history_purge` | `false` | `config.toml`에서만 설정합니다(설정 화면에는 행이 없음). `true`이면 에이전트에게 도구 `rewrite_purge`가 나열됩니다(`allow_mutations`도 여전히 필요). 꺼져 있으면 에이전트에게 도구가 아예 보이지 않습니다. 영구 삭제는 기록 다시 쓰기의 이전 기록과 그 실행 취소, reflog를 완전히 지우기 때문입니다. CLI와 TUI는 이 설정의 제한을 받지 않습니다. |
| `mcp.enabled` | `true` | `false`: `gitpoulpi mcp serve`(및 그 별칭 `gitpoulpi-mcp`)가 이 키를 알려 주는 메시지와 함께 시작을 거부합니다. 설정 > 에이전트 및 MCP > *MCP 서버*. 에이전트가 서버를 시작할 때 읽습니다. |
| `mcp.bind` | `"127.0.0.1:8808"` | 주소를 지정하지 않았을 때 `--http`가 수신하는 주소(`--http ADDR` / `--bind`가 우선). `--allow-remote`가 없으면 루프백만 허용됩니다. 비어 있거나 예전 `"stdio"`는 기본값을 뜻합니다. 설정 > 에이전트 및 MCP > *MCP 서버 포트*가 포트를 편집하고 호스트는 유지합니다. |
| `mcp.http_auth` | `true` | `--http`는 `Authorization: Bearer <token>`(`gitpoulpi mcp token`의 토큰)이 있는 요청에만 응답합니다. `false`는 이 검사를 없애며, 이때 서버는 stderr에 경고하고 `--allow-remote`는 거부됩니다. 설정 > 에이전트 및 MCP > *HTTP 인증*. |
| `mcp.tls` | `"off"` | `off`, `self_signed`(비공개 데이터 폴더에 한 번 생성되는 인증서이며 시작할 때 SHA-256 지문을 출력), 또는 `files`(`tls_cert`와 `tls_key`). TLS를 켜면 서버가 직접 TLS를 종료하며 평문 수신기는 존재하지 않습니다. 설정 > 에이전트 및 MCP > *TLS*. |
| `mcp.tls_cert` | `""` | `tls = "files"`일 때 사용하는 PEM 인증서 체인. |
| `mcp.tls_key` | `""` | `tls = "files"`일 때 사용하는 PEM 개인 키. |
| `mcp.behind_proxy` | `false` | 엔드포인트 앞의 터널이나 리버스 프록시가 암호화를 맡는다고 사용자가 밝힙니다. 서버 안에서는 확인할 수 없으므로 TLS 없는 `--allow-remote`에는 이 값이 필요합니다. 프록시와 서버 사이 구간은 해당 네트워크에서 평문입니다. 설정 > 에이전트 및 MCP > *터널 또는 리버스 프록시 뒤*. |
| `mcp.allow_sensitive_staging` | `false` | `config.toml`에만 있습니다. 꺼져 있으면 MCP 스테이징 도구는 `allow_sensitive`를 제공하지 않으며, 표시된 파일(`[privacy]` 참고)을 추가하게 될 스테이징은 에이전트에게 사용자에게 물어보라는 메시지와 함께 거부됩니다. 켜져 있으면 에이전트가 `allow_sensitive`를 전달할 수 있습니다. CLI와 TUI는 이 값의 제약을 받지 않으며 사용자에게 묻습니다. |

`allow_mutations`, `mutation_allowlist`, `allow_ui`는 MCP 서버에만 적용됩니다. CLI는 사용자
자신의 셸이므로 이 설정의 제한을 받지 않습니다. [MCP와 에이전트](mcp-and-agents.md#권한)를
참고하세요.

## `[ai]` (내장 AI, 기본적으로 꺼짐)

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ai.enabled` | `false` | 스위치입니다. 꺼져 있으면 AI 관련 항목이 어디에도 표시되지 않고 아무것도 전송되지 않습니다. |
| `ai.default_profile` | `"default"` | 동작이 프로필을 지정하지 않을 때 사용하는 프로필의 ID. |
| `ai.global_instructions` | `""` | 모든 동작의 프롬프트에 추가되는 텍스트. `${repo}`, `${uilang}`, ... 를 사용할 수 있습니다([AI > 프롬프트 변수](ai.md#프롬프트-변수) 참고). 동작별 지침과 저장소 지침도 같습니다. |
| `ai.actions.<action>.profile` | `""` | 한 동작의 프로필. 비어 있으면 기본값. 동작: `commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `sequence_draft`. 워크스페이스(`workspaces.toml`, `[workspace.ai_instructions]`와 `[workspace.ai_overrides.<action>]`)와 저장소는 이 지침에 추가하거나 이를 대체할 수 있습니다: [AI](ai.md#지침)를 참조하세요. |
| `ai.actions.<action>.instructions` | `""` | 해당 동작에만 추가되는 텍스트. |
| `ai.review.run_in_repository` | `"profile"` | `profile`, `yes` 또는 `no`: 코드 리뷰 초안의 로컬 에이전트가 해당 실행에서 AI 프로필의 `workdir`을 무시하고 저장소 안에서 작업할지 여부. 저장소가 고유 값을 가질 수 있습니다(`gitpoulpi ai review-context --repo`). [AI > 리뷰 컨텍스트](ai.md#리뷰-컨텍스트)를 참고하세요. |
| `ai.review.include_claude_md` | `true` | 코드 리뷰 초안에 저장소의 `CLAUDE.md`를 전달합니다(루트, 요청이 대상으로 하는 브랜치에서 읽음, 200 KB에서 잘림). |
| `ai.review.include_agents_md` | `true` | `AGENTS.md`도 같습니다. |
| `ai.review.extra_file` | `""` | 코드 리뷰 초안에 쓸 추가 파일 하나: 저장소 루트 기준 경로, 절대 경로 또는 코드 호스트 파일의 링크(일치하는 연동 프로필로 읽고, 없으면 익명). 모든 파일을 합쳐 200 KB에서 잘립니다. |
| `ai.limits.conflict_bytes` | `40000` | "해결 방법 제안"이 보낼 때 merge 충돌 하나(base, 현재, 들어오는 블록 합계)가 가질 수 있는 최대 바이트 수. 이를 넘으면 GitPoulpi는 실패하지 않고 경고하며 *그래도 보내기*(이번 요청에만), *설정 열기*, *취소*를 제공합니다. 충돌은 절대 잘리지 않습니다. 이 한도는 모델이 아닌 GitPoulpi 자체의 안전장치이므로 모델에 여유가 있으면 늘리세요. 1000~50000000 사이로 유지되며 설정 > AI > 한도에서 바꿀 수 있습니다. 아래의 다른 한도도 같은 방식으로 동작하며 모두 그 그룹에 있습니다. |
| `ai.limits.diff_bytes` | `200000` | commit 메시지, 설명, stash 이름, pull request 설명, commit 계획, commit 분할 요청이 담을 수 있는 diff의 최대 바이트 수이자 코드 리뷰 전체 diff의 최대 바이트 수. 이를 넘어도 조용히 잘리지 않습니다. TUI에서는 *AI 한도 초과*가 *모두 보내기*(이번 요청에만, 자르지 않음), *잘라서 보내기*(이전처럼 끝부분 제외), *설정 열기*, *취소*를 제공하고, CLI와 MCP는 잘라서 `truncated`에 알립니다(`--send-all`은 전부 보냄). 1000~50000000 사이로 유지됩니다. |
| `ai.limits.review_file_bytes` | `200000` | 코드 리뷰에서 파일 하나의 diff의 최대 바이트 수. 이를 넘으면 같은 질문과 같은 두 가지 답이 나오며, *잘라서 보내기*는 그 파일을 눈에 보이는 메모와 함께 줄입니다. 범위는 같습니다. |
| `ai.limits.review_text_bytes` | `200000` | 리뷰 대상 pull request 설명의 최대 바이트 수. 이를 넘으면 *잘라서 보내기*가 설명을 `[text cut]` 메모와 함께 자릅니다. 범위는 같습니다. |
| `ai.limits.review_threads_bytes` | `200000` | 이미 있는 리뷰 댓글 목록(모델이 반복하지 않도록 전달됨)의 최대 바이트 수. 이를 넘으면 *잘라서 보내기*가 목록을 자릅니다. 범위는 같습니다. |
| `ai.limits.review_context_file_bytes` | `200000` | 코드 리뷰에 전달되는 프로젝트 컨텍스트 파일 하나(`CLAUDE.md`, `AGENTS.md`, 추가 파일)의 최대 바이트 수. 이를 넘으면 *잘라서 보내기*가 파일을 메모와 함께 줄입니다. 범위는 같습니다. |
| `ai.limits.review_context_bytes` | `200000` | 모든 컨텍스트 파일 합계의 최대 바이트 수. 이를 넘으면 *잘라서 보내기*가 한도를 넘는 파일을 줄이고 그 뒤의 파일은 제외합니다. 범위는 같습니다. |
| `ai.limits.hosting_reply_context_bytes` | `49152` | 초안 답글(또는 이슈 설명)이 내 텍스트 외에 받는 모든 것, 즉 항목과 그 대화의 최대 바이트 수. 넘으면 가장 오래된 댓글부터 빠지고 잘림이 `truncated`에 보고됩니다. 다른 바이트 한도와 같은 범위입니다. |
| `ai.limits.hosting_reply_file_bytes` | `8192` | 초안 답글에 주는 저장소 파일 하나의 최대 바이트 수. AI가 저장소를 읽을 때 사용됩니다. 같은 범위입니다. |
| `ai.limits.hosting_reply_map_bytes` | `6144` | 초안 답글에 주는 저장소 맵의 최대 바이트 수. AI가 저장소를 읽을 때 사용됩니다. 같은 범위입니다. |
| `ai.limits.hosting_reply_hits_per_term` | `20` | 초안 답글의 검색어마다 남기는 최대 검색 결과 수. AI가 저장소를 읽을 때 사용됩니다. 1에서 200 사이로 유지됩니다. |
| `ai.limits.hosting_reply_terms` | `8` | 초안 답글이 찾아보는 최대 검색어 수. AI가 저장소를 읽을 때 사용됩니다. 1에서 50 사이로 유지됩니다. |
| `ai.limits.<limit>_enabled` | `true` | 같은 이름의 한도를 적용할지 여부로, 위의 한도마다 키가 하나씩 있습니다(`conflict_bytes_enabled`, `diff_bytes_enabled`, ..., `hosting_reply_terms_enabled`). 설정 > AI > 한도에서 숫자 바로 앞의 체크박스입니다. `false`는 그 입력에 한도가 없다는 뜻으로, 확인 없이 전부 보내며 잘린 것으로 보고되는 것도 없습니다(CLI와 MCP 포함). 숫자는 파일에 남으므로 `true`로 되돌리면 같은 한도가 돌아옵니다. 키가 없으면 `true`입니다. |
| `ai.hosting_reply.base_prompt` | `""` | 두 가지 작성 동작(`hosting_reply`, `issue_body`)의 기본 프롬프트. 비어 있으면 내장 프롬프트를 쓰고, 여기에 적은 텍스트는 그것을 대체하며 지시문 단계는 그 뒤에 계속 이어집니다. 설정 > AI > 호스트의 답글에서 편집합니다. |
| `ai.hosting_reply.read_repository` | `false` | "AI가 저장소를 읽도록 허용"이 체크된 상태로 시작할지 여부. 기본값은 꺼짐: 그 사용에서 직접 체크할 때만 저장소를 읽습니다. 그러면 로컬 에이전트나 API 프로필이 [AI 장](ai.md#저장소-접근)에 설명된 대로 읽습니다. |
| `ai.hosting_reply.reuse_agent_session` | `true` | 하니스가 지원하면 두 답글 사이에 로컬 에이전트의 세션을 유지합니다. AI가 저장소를 읽을 수 있을 때 적용됩니다. |
| `ai.hosting_reply.context_ttl_minutes` | `30` | 답글을 위해 만든 저장소 컨텍스트를 재사용하는 시간. 1에서 1440 사이로 유지됩니다. AI가 저장소를 읽을 수 있을 때 적용됩니다. |
| `ai.privacy.redact_secrets` | `true` | 스캐너가 인식하는 모든 비밀 정보(토큰, 개인 키 블록, URL 안의 비밀번호, 값이 무작위로 보이는 `password = ...`)를 요청이 나가기 전에 `[REDACTED:<rule>]`로 대체합니다. 꺼져 있는 동안 설정 > AI에 빨간 경고가 표시됩니다. |
| `ai.privacy.exclude_sensitive_files` | `true` | `privacy.sensitive_patterns`에 일치하는 모든 파일의 diff를 전송 내용에서 제외합니다. 저장소 폴더에서 작업하는 로컬 에이전트는 여전히 파일을 직접 읽을 수 있습니다: [AI > 개인정보](ai.md#개인정보)를 참고하세요. |
| `ai.sent_preview.<action>` | `true` | 동작마다 키 하나(`commit_message`, `explain_changes`, `stash_message`, `pull_request_description`, `commit_composer`, `conflict_resolve`, `code_review`, `split_commit`, `rewrite_script`, `rewrite_rules`, `worktree_name`, `hosting_reply`, `issue_body`, `sequence_draft`): 요청이 나가기 전에 "보내는 내용"을 표시합니다. 대화상자의 "다시 표시하지 않기"는 `false`를 기록하고, 설정 > AI > *보내기 전에 전송 내용 표시...*가 다시 켭니다. `rewrite_script`와 `rewrite_rules`는 받아들여지지만 효과가 없습니다: 기록 다시 쓰기 대화상자는 항상 자체 창을 보여 줍니다. `worktree_name`도 받아들여지지만 효과가 없습니다: 워크트리 만들기 대화상자에 입력한 내용과 로컬 브랜치 이름만 보내기 때문입니다. |

저장소 고유의 `[preferences.ai_review]` 테이블(`repo-state.toml`에 있으며, 클론되지 않은 저장소의 항목은 `remote-reviews.toml`에 있음)은 같은 키를 모두 선택 사항으로 받고, 추가로 `no_extra_file = true`를 받습니다. 이는 `ai.review.extra_file`이 무엇이든 그 저장소에는 추가 파일이 없다는 뜻입니다. 설정하지 않은 키, 설정하지 않은 `extra_file`, 없는 `no_extra_file`은 전역 값을 상속하며, `extra_file`을 파일로 설정하면 스위치가 지워지고 그 반대도 마찬가지입니다.

```toml
[[ai.profiles]]
id = "default"
name = "Default"
kind = "open_ai"        # open_ai | anthropic | open_router | open_ai_compatible | local_agent
model = "gpt-5"         # empty = the kind's default
base_url = ""           # empty = the kind's default (Ollama: http://localhost:11434/v1)
token_ref = "ai:default"  # where the API key is stored; never the key
command = ""            # local_agent only: the exact program ("claude", an alias, a wrapper, a path)
harness = ""            # local_agent only: claude | codex | gemini | opencode | cursor-agent | copilot | pi | qwen | aider | goose | crush | amp | other; empty = inferred from `command`
args = []               # local_agent only, e.g. ["-p", "--model", "haiku"]
run_mode = "headless"   # local_agent only: headless (default) | terminal (the agent's interactive screen in a virtual terminal)
terminal_args = []      # local_agent only: the arguments of the terminal mode (args keeps the headless set)
workdir = "default"     # local_agent only: default | dedicated | repository (default = dedicated folder in terminal mode, GitPoulpi's folder in headless mode)
timeout_secs = 0        # local_agent only: seconds before the agent is stopped; 0 = 120 headless, 180 terminal

[ai.profiles.env]       # local_agent only, optional: variables set for that process only
CLAUDE_CODE_DISABLE_NONESSENTIAL_TRAFFIC = "1"
ANTHROPIC_API_KEY = "${env:ANTHROPIC_API_KEY}"   # ${env:NAME} = one of GitPoulpi's own variables
```

`harness`는 `command`와 별개로 설정 > AI가 제안하는 항목(헤드리스 인수, 옵션, 모델 플래그와
목록, 환경 변수)을 고릅니다. 두 키 모두 비어 있으면 파일에서 생략됩니다. 환경 값은 로그에
기록되지 않으며, 비밀처럼 보이면 설정에서 가려집니다.

설정 > AI는 `harness`/`command`/`args`/`env`(헤드리스 플래그, 모델 플래그, 유용한 환경 변수를 갖춘
일반적인 에이전트 CLI)와 `kind`/`base_url`/`model`(호스팅 및 로컬 HTTP 제공자)의 프리셋을
제공합니다. [AI > 구성](ai.md#ai-구성)을 참고하세요.

프로필이 없으면 *Default*라는 프로필이 만들어집니다. 예전 `[[ai.presets]]` /
`[ai.defaults]` 파일은 로드할 때 마이그레이션되며 `[[ai.legacy_presets]]`에 보관됩니다.
나머지는 [AI 지원](ai.md)을 참고하세요.

## `[repos]`, `[session]`

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `repos.clone_root` | `""` | 클론 대화상자가 시작하는 위치. 비어 있으면 `%USERPROFILE%\source\repos` 또는 `~/src`. |
| `repos.clone_start_source` | `"last"` | 클론 대화상자가 처음 여는 소스: `last`(기본값, 비어 있어도 같음) = 대화상자를 마지막으로 닫았을 때 보이던 소스, `url` = 항상 URL로 클론, 또는 연동 프로필 id(`[[integrations]]` 항목의 `id`). 사라졌거나 비활성이거나 연결되지 않은 프로필은 URL로 클론으로 돌아갑니다. 마지막 소스 자체는 상태이며 여기가 아니라 설정 폴더의 `clone-source.toml`에 저장됩니다. |
| `repos.browse_root` | `""` | 찾아보기가 여는 위치. 비어 있으면 마지막으로 선택한 폴더, 그다음 홈. |
| `repos.show_hidden` | `false` | 폴더 선택기가 숨김 폴더를 표시합니다(`Alt+H`로 전환하고 저장). |
| `repos.show_siblings` | `false` | 폴더 선택기의 왼쪽 트리에 열린 모든 단계의 다른 폴더도 실제 계층으로 표시합니다(`Alt+S`로 전환하고 저장). |
| `session.per_repo_state_dir` | `"in_git_dir"` | GitPoulpi가 저장소 하나에 대해 기억하는 것(ref 필터, 접기 상태, 개인 워크플로 재정의, 호스팅 캐시)을 두는 곳. `in_git_dir` = `<git dir>/gitpoulpi`(모든 worktree가 공유하며 `git status`에 나타나지 않음), `in_worktree` = `<repo>/.gitpoulpi`(팀이 `workflow.toml`을 commit할 수 있는 유일한 곳), `user_data` = `<OS 데이터 폴더>/repos/<name>-<id>`(Windows는 `%APPDATA%\GitPoulpi\data`, Linux는 `$XDG_DATA_HOME/gitpoulpi`, macOS는 `~/Library/Application Support/GitPoulpi`). 예전 값 `".gitpoulpi"`는 계속 `in_worktree`를 뜻합니다. 바꿔도 되돌려 옮기지 않습니다. 예전 `<repo>/.gitpoulpi`에서 찾은 데이터는 처음 필요할 때 선택한 위치로 옮겨집니다. |

## `[log]`(애플리케이션 로그)

활동 로그의 "애플리케이션" 탭이 보여 주는 내용과 "진단 정보 복사"가 인용하는 내용입니다. 자세한 내용: [무언가 실패했을 때](troubleshooting.md#무언가-실패했을-때).

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `log.level` | `"info"` | 기록되는 가장 상세한 줄: `error`, `warn`, `info`, `debug`, `trace`. 활동 로그의 수준 상자가 이 값을 바꿉니다(여기에도 저장됩니다). |
| `log.retention_days` | `7` | 보관할 로그 파일의 일수(오늘 포함): 1에서 3650(10년)까지(범위를 벗어나는 값은 맞춰집니다). 설정이 어떤 단위로 보여 주든 항상 일수입니다. 더 오래된 파일은 GitPoulpi가 시작될 때 삭제됩니다. 하루치 파일도 `log.max_file_mb`로 제한되므로 최악의 경우는 약 `2 x max_file_mb x retention_days`입니다. |
| `log.retention_unit` | `"auto"` | 설정이 `log.retention_days`를 표시하는 단위: `days`, `weeks`, `months`, `years`, `auto`. 표시 전용이며 파일을 보관하는 기간은 바꾸지 않습니다. 1주는 7일, 1개월은 30일(달력상의 한 달이 아니므로 언제 적용해도 같은 일수), 1년은 365일입니다. `auto`와 이 키가 생기기 전에 쓴 설정은 일수를 나누어떨어지게 하는 가장 큰 단위를 고릅니다 (14일은 "2주", 45일은 "45일"). 일수를 나누지 못하는 단위(`retention_days = 10`에 `weeks`)는 무시되고 일수가 표시됩니다. 설정은 두 키를 모두 쓰며, 이전 GitPoulpi는 단위를 무시하고 일수만 읽습니다. |
| `log.max_file_mb` | `5` | 하루치 파일이 이 크기가 되면 `.old` 백업 하나로 회전합니다. 그래서 하루치가 이 크기의 두 배를 넘지 않습니다. |
| `log.max_file_unit` | `"auto"` | 설정이 크기를 표시하는 단위: `mib`, `gib`(1024 MiB), `auto`. 표시 전용이며 크기는 항상 `max_file_mb` MiB(1에서 1024)입니다. |
| `log.timings` | `true` | 활동 로그의 "Git 작업" 탭에 각 작업이 걸린 시간을 표시합니다(`Push - 123 ms`: 저장소 열기, 새로 고침, fetch, pull, push, commit, checkout, merge, rebase, stash, clone). 시간은 창이 측정하며 요청부터 데몬의 응답까지이므로 IPC 왕복을 포함합니다. 끄면 시간과 성공한 작업의 항목을 숨깁니다. 실패는 항상 표시됩니다. |
| `log.extended` | `false` | "확장 로깅": "Git 작업" 탭에 백그라운드 작업(상태를 폴링하는 주기적 새로 고침, 자동 fetch)도 소요 시간과 함께 표시합니다. 이 작업들은 항상 애플리케이션 로그에 `debug` 수준으로 기록됩니다. |
| `log.git_timings` | `false` | "활동 로그에 git 소요 시간 표시": 창의 모든 git 호출을, 그것을 실행한 백엔드(`git2`: libgit2, libgit2가 하지 않는 일은 그 뒤의 시스템 git. `system`: 시스템 git. `wsl`: WSL 안의 git), 그것을 실행한 git(`system git` 또는 `wsl`)과 인수, 소요 시간이 붙은 각 git 프로세스, 프로세스 안에서 쓴 시간, 속한 작업, 왕복 시간과 함께 나열합니다. 각 호출은 애플리케이션 로그의 한 줄입니다(활동 로그의 "애플리케이션" 탭). "Git 작업" 탭에는 작업마다 항목 하나(그 호출들)와 작업 후 새로 고침마다 항목 하나(작업의 응답부터 다시 그리기까지의 시간을 대기, 읽기, 그리기로 나누고, 이어서 각 읽기)가 들어갑니다. 프로세스의 소요 시간은 다음 프로세스가 시작될 때까지이므로 출력을 읽는 시간도 포함합니다. 즉시 적용됩니다. |
| `log.commit_count` | `"system-git"` | 상태 표시줄의 `불러온 수 / 전체`가 전체 수를 구하는 방법. `"system-git"`은 `git rev-list --count`를 실행합니다(프로세스 하나, 보통의 컴퓨터에서 가장 빠름. git이 commit-graph 파일을 읽습니다). `"libgit2"`는 libgit2 revwalk로 프로세스 안에서 세며 프로세스를 시작하지 않습니다. 프로세스 시작이 느린 곳에서 고르세요. commit 50,000개에서 12 ms 대신 백그라운드에서 약 200 ms가 걸리지만 프로세스는 시작되지 않습니다. `"off"`는 세지 않으며 바에는 불러온 commit만 표시됩니다. 즉시 적용됩니다. 경로로 걸러서 세는 경우는 항상 시스템 git을 씁니다. |
| `log.use_mailmap` | `true` | Log, blame, 파일 기록에서 각 작성자를 저장소의 `.mailmap`(과 `mailmap.file`)에 적힌 이름으로 표시합니다. 데몬이 git에 `%aN`/`%aE`를 요청하거나(시스템 백엔드) 같은 파일을 직접 적용하므로(libgit2 백엔드) 답은 같습니다. 저장된 commit은 바뀌지 않고 아무것도 다시 쓰이지 않습니다. 작성자로 Log를 검색하면 표시되는 이름에 일치합니다. 즉시 적용되며, Log는 2초 폴링 안에 다시 읽습니다. |

파일은 OS 상태 폴더의 `gitpoulpi-YYYY-MM-DD.log`입니다(Linux는 `~/.local/state/gitpoulpi/logs`, Windows와 macOS는 `<cache>\logs`, `GITPOULPI_CONFIG_DIR`을 쓰면 `<config>/cache/logs`). 토큰, 비밀번호, `Authorization` 헤더는 무엇이든 기록되기 전에 가려집니다.

## `[search]` (워크스페이스 검색)

`gitpoulpi search`(와 그 MCP 도구)가 살펴보는 범위입니다. 자세한 내용: [CLI의 워크스페이스와 검색](cli-reference.md#워크스페이스와-검색).

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `search.commit_limit` | `200000` | 검색 인덱스가 저장소마다 메모리에 보관하는 commit(최신순, 모든 브랜치, 리모트 브랜치, tag 기준)의 메시지 수이며, 각각 약 100바이트에 메시지 길이를 더한 만큼입니다. 더 긴 기록은 거기서 잘리고 응답에 `partial`이라고 표시됩니다. `0`이면 commit 검색을 끕니다(브랜치, tag, stash, worktree는 계속 검색됩니다). 실시간으로 읽습니다: 값을 바꾸면 다음 검색에 적용됩니다. |

## `[rewrite]` (기록 다시 쓰기)

`gitpoulpi rewrite`와 기록 다시 쓰기 워크벤치가 보호하는 것입니다. 자세한 내용: [기록 다시 쓰기](history-rewrite.md).

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `rewrite.protected_branches` | `["main", "master", "develop", "release/*"]` | 이미 push된 경우 다시 쓰기가 건드리지 않는 브랜치(이름 또는 `*`가 아무 텍스트와 일치하는 패턴). 실행에서 직접 지정하면(`--include-protected BRANCH`, push에는 `--include-all-protected`, 워크벤치에서는 브랜치별 체크박스) 포함됩니다. 저장소의 `workflow.toml`이 `protected`로 표시한 기준 브랜치에 더해집니다. 다시 쓰기의 push도 같은 방식으로 건너뜁니다. 이것은 GitPoulpi 자체의 보호 장치이며, force push를 받아들일지는 여전히 호스트의 브랜치 보호가 정합니다. 즉시 반영되며, 다음 미리 보기에 적용됩니다. |
| `rewrite.external_scripts` | `["shell"]` | 스크립트 규칙이 쓸 수 있는 외부 스크립트 언어: `"shell"`(bash 또는 sh. PowerShell 스크립트는 pwsh 또는 powershell), `"python"`, `"lua"`(설치된 Lua. 내장 Lua는 항상 켜져 있으며 항목이 필요 없음) 중 원하는 것. **외부 스크립트는 샌드박스가 없습니다. 내 권한으로 실행됩니다.** 목록에 없는 언어는 워크벤치에서 회색이 되고 CLI, MCP, 데몬이 거부합니다(`scripts_disabled`). 목록에 있어도 저장소나 공유 레시피에서 온 외부 스크립트는 신뢰한 뒤에만 실행됩니다(`gitpoulpi rewrite script trust FILE` 또는 워크벤치의 질문). 신뢰는 스크립트의 내용 해시를 기준으로 하므로 스크립트가 바뀌면 다시 묻습니다. Python을 켜려면 `config.toml`을 직접 편집합니다(목록은 `config set`으로 설정할 수 없음): `[rewrite]` 아래에 `external_scripts = ["shell", "python"]`. 즉시 반영됩니다. |
| `rewrite.script_timeout_ms` | `5000` | 외부 스크립트가 commit 하나에 답하는 데 주어지는 시간. 초과하면 프로세스 트리 전체가 종료되고 다시 쓰기가 실패합니다(`script_failed`, commit 이름 포함). 아무것도 옮겨지지 않은 상태입니다. `0`은 기본값으로 읽습니다. 즉시 반영됩니다. |
| `rewrite.script_timeout_unit` | `"auto"` | 설정이 제한 시간을 표시하는 단위: `milliseconds`, `seconds`, `auto`. 표시 전용이며 제한은 항상 `script_timeout_ms`밀리초입니다. 설정은 1에서 600000(10분)을 받으며 `0`은 여전히 기본값으로 읽습니다. 즉시 반영됩니다. |
| `rewrite.script_total_timeout_s` | `3600` | 외부 스크립트의 한 번의 실행 전체에 걸릴 수 있는 시간. `0`은 기본값으로 읽습니다. 즉시 반영됩니다. |
| `rewrite.script_total_timeout_unit` | `"auto"` | 설정이 제한 시간을 표시하는 단위: `seconds`, `minutes`, `hours`, `auto`. 표시 전용이며 제한은 항상 `script_total_timeout_s`초입니다. 설정은 1에서 86400(하루)을 받으며 `0`은 여전히 기본값으로 읽습니다. 즉시 반영됩니다. |

## `[updates]` (새 릴리스 확인)

제목 표시줄의 버전 칩이 새 릴리스에 대해 하는 일입니다. 자세한 내용: [업데이트](updates.md).

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `updates.mode` | `"notify"` | `"notify"`는 하루에 한 번 백그라운드에서 GitHub에 새 릴리스가 있는지 물어 버전 칩을 `vX.Y.Z available`로 바꿉니다. `"auto"`는 이 빌드가 릴리스 아카이브에서 왔다면 업데이트를 스스로 내려받아 준비해 두기도 하며(재시작하기 전에는 계속 묻습니다), 다른 빌드에서는 `"notify"`처럼 동작합니다. `"off"`는 요청을 전혀 보내지 않습니다. 즉시 적용됩니다. |
| `updates.channel` | `"stable"` | `"stable"`은 정식 릴리스만 대상으로 하고, `"prerelease"`는 릴리스 후보(`-rc.1`)도 알립니다. 즉시 적용됩니다. |
| `updates.repo` | `"Poulpi-Lab/GitPoulpi"` | 릴리스를 확인할 github.com의 `owner/name`. 그 저장소가 비공개인 동안에는 github.com용 토큰이 저장되어 있지 않으면(설정 > 연동) GitHub가 404로 답하며, 토큰이 없으면 확인이 조용히 실패하고 애플리케이션 로그에 한 줄만 기록됩니다. |

관리자는 컴퓨터 전체 정책 파일이나 Windows 레지스트리에서 `mode`, `channel`(`release_channel`로), `repo`와 몇 가지 다른 업데이트 옵션을 설정할 수 있습니다. 정책이 설정한 키는 `config.toml`보다 우선하며 설정에서 **관리자가 설정함**으로 표시됩니다. 정책의 `mode`는 상한입니다: 더 낮은 값은 고를 수 있지만 더 높은 값은 고를 수 없습니다. [엔터프라이즈 배포](enterprise-distribution.md#정책-파일과-레지스트리)를 참고하세요.

## `[privacy]` (민감한 파일)

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `privacy.sensitive_patterns` | `[".env", ".env.*", "!.env.example", "!.env.sample", "!.env.template", "*.pem", "*.key", "id_rsa*", "id_ed25519*", "id_ecdsa*", "*.p12", "*.pfx", "*.jks", "*.keystore", "*.crt", "*.cer", "*.der", "*.kdbx"]` | gitignore 방식의 경로 패턴. `/`가 없는 패턴은 모든 깊이의 파일 이름에 일치하고, `/`가 있는 패턴은 전체 경로에 일치합니다(앞의 `/`는 루트에 고정). `*`와 `?`는 한 폴더 안에 머물고 `**`는 폴더를 넘나듭니다. `!`는 앞선 패턴이 일치시킨 것을 다시 허용하며 마지막으로 일치한 것이 적용됩니다. 대소문자는 무시합니다. 스테이징 가드와 `ai.privacy.exclude_sensitive_files`가 사용합니다. |
| `privacy.staging_guard` | `true` | 패턴에 일치하거나 내용에 인식된 비밀 정보가 있는 파일을 스테이징하면 먼저 묻고(TUI), `--allow-sensitive`가 없으면 거부되며(CLI), `mcp.allow_sensitive_staging`이 에이전트의 `allow_sensitive` 전달을 허용하지 않으면 거부됩니다(MCP). 텍스트 파일은 각각 최대 1 MiB, 전체 32 MiB까지 읽으며, 바이너리 파일은 이름으로만 일치시킵니다. [스테이징과 commit](staging-and-committing.md#민감한-파일)을 참고하세요. |

## `[conflict_prevention]` (기준 브랜치 목록)

사전 충돌 감지가 현재 브랜치의 기준으로 삼을 수 있는 브랜치는 패턴 목록으로 정합니다([merge 충돌 해결](merge-conflicts.md#충돌-방지) 참조). 목록에는 이름을 붙여 공유할 수 있으며, 설정 > 충돌 방지에서 편집합니다.

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `conflict_prevention.default_list` | `""` | 자체 목록이 없는 저장소가 사용하는 목록의 이름. 비어 있거나 어느 목록에도 없는 이름이면 기본 제공 `**`(모든 브랜치)입니다. 검사할 때마다 다시 읽으므로 변경은 다시 시작하지 않아도 열려 있는 저장소에 적용됩니다. |
| `conflict_prevention.lists` | 없음 | 이름 붙인 목록, 목록마다 테이블 하나: `[conflict_prevention.lists.release]`와 `patterns = ["origin/release/**", "!origin/release/old"]`. `patterns`가 비어 있으면 모든 브랜치를 허용합니다. 목록을 편집하면 그 목록을 따르는 모든 저장소에 적용됩니다. |

저장소가 어느 목록을 따르는지는 그 `repo-state.toml`(아래)에 있습니다. 우선순위: 저장소 자체의 패턴, 그다음 따르는 이름 붙인 목록, 그다음 `default_list`, 그다음 `**`.

## `[installation]` (이 컴퓨터의 GitPoulpi마다 항목 하나)

여러 설치(패키지, 개발 체크아웃, cargo 빌드, 풀어 놓은 아카이브)가 하나의 `config.toml`을 공유할 수 있습니다. 각 설치는 자기 폴더(16자리 16진수 id)로 식별되며, 자기 모양과 이름을 `[installation.settings.<id>]`에 따로 보관하므로 한 설치의 색상이나 별칭이 다른 설치에 영향을 주지 않습니다. 직접 고르기 전에는 주 설치가 없으며, 주 설치가 기본 `GitPoulpi` 런처 이름과, 이전 버전이 읽는 공용 `ui.logo_color`, `ui.command_alias`, `ui.command_alias_add` 키를 소유합니다. GitPoulpi가 직접 기록하며(`set_installation_in_file`), `config set`으로는 쓰지 않습니다.

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `installation.primary` | 없음 | 주 설치의 id. 없으면 주 설치가 없습니다. |
| `installation.settings.<id>` | 없음 | 설치마다 테이블 하나: `path`(설치 폴더, 이동하면 갱신됨), `kind`(`dev`, `install`, `cargo`, `portable`, `pinned`), `channel`(참고용), `name`(런처 이름, `GitPoulpi (<label>)`, 첫 실행 때 고정됨), `desktop_name`(데스크톱 프로그램의 런처 이름; 비어 있으면 `GitPoulpi Desktop`, 다른 설치가 이미 그 이름을 쓰면 `GitPoulpi Desktop 2`처럼 번호가 붙음, 계산될 뿐 저장되지 않음), `name_with_version`(기본값은 꺼짐; 켜면 이름에 `<major>.<minor>`를 붙임, 데스크톱 프로그램은 `GitPoulpi Desktop 1.5`), `logo_color`(터미널 UI의 문어 색), `desktop_logo_color`(데스크톱 프로그램의 문어 색, 그 정보 창이나 설정에서 고름; 비어 있으면 터미널 색이 처음 바뀔 때까지 `logo_color`를 따르고 그 뒤로는 자기 색을 유지함: 한 프로그램에서 고른 색이 다른 프로그램의 색을 바꾸지 않음), `command_alias`, `command_alias_add`, `folder_menu_submenu`(비어 있으면 폴더 메뉴 항목이 최상위에 놓임), `env`(비어 있으면 자기 id. 이름이 같은 설치끼리 데몬, 세션, 실행 취소 기록을 공유함), `mcp_bind`(비어 있으면 `mcp.bind`). 빈 값은 주 설치라면 `ui.*`로, 아니면 종류별 기본값으로 대체됩니다(개발 체크아웃은 `sun`). |

## `[[sequences]]`

이름 있는 동작 시퀀스: 팔레트 명령을 차례로 실행하는 목록입니다(예: 백업: 모두 스테이징하고, AI로 메시지를
작성하고, commit하고, push). 시퀀스마다 테이블 하나이며 단계는 `[[sequences.steps]]`입니다.

```toml
[[sequences]]
id = "backup"                    # the slug: its key in [keybindings.sequence] and its CLI name
name = "Backup"                  # your text, never translated
description = "Stage, commit with an AI message, push"   # optional
scope = "installation"           # installation (default) | machine | repo
owner = "3f9a0c1d2b4e5f60"       # the installation id; set with scope = "installation"

[[sequences.steps]]
run = "stage_all"                # a palette command id

[[sequences.steps]]
run = "ai_generate_commit_message"
pause = "always"                 # default | always | never

[[sequences.steps]]
run = "create_worktree_from_current_branch"
pause = "never"
[sequences.steps.options]
name = "wip-${date}-${n}"        # a template: ${branch} ${date} (yyyy-mm-dd) ${time} (hh-mm) ${n} (first free number)
open_tab = true
```

| 키 | 의미 |
|---|---|
| `scope` | `installation`: id가 `owner`인 설치에만 보입니다. `machine`: 이 `config.toml`을 공유하는 모든 설치. `repo`: 저장소의 `.gitpoulpi/sequences.toml`(같은 `[[sequences]]` 형식)에 저장되며 그 저장소에서만 보이고, 그 파일을 신뢰한 뒤에만 쓸 수 있습니다. 커밋된 파일은 남이 만든 명령이기 때문입니다. |
| `steps[].run` | 팔레트 명령 ID로, `[keybindings.palette]`에 표시되는 스네이크 케이스 이름입니다. 고정된 허용 목록만 받아들입니다: 스테이징, commit, stash push, 새 브랜치 / tag, fetch, pull, push(와 모든 대상에 push, 모두 pull, tag push 변형), AI 메시지와 commit 구성 명령, 워크트리 만들기, 탭이나 터미널 열기, lease를 사용한 강제 push. 위험한 명령(버리기, reset, 삭제, 워크트리 제거, stash drop, 기록 다시 쓰기, 종료, 설정)과 다른 시퀀스는 단계가 될 수 없습니다. 이 버전이 모르는 단계는 파일에 그대로 남고 보고됩니다. |
| `steps[].pause` | `default`: 입력이 필요하면 단계가 평소 대화상자에서 멈춥니다. `always`: 그 전에 멈추고 계속할지 묻습니다. `never`: 멈추지 않으며, 이때 단계에는 대화상자가 물었을 옵션(새 브랜치나 워크트리의 `name`)이 필요합니다. lease를 사용한 강제 push는 `never`일 수 없습니다. |
| `steps[].options` | 단계별 답: `name`(새 브랜치, tag, 워크트리), `branch`(고른 브랜치에서 워크트리), `open_tab`(새 워크트리를 탭에서 열기), `message`(commit), `label`(열기 위치 항목), `profile`(에이전트 프로필). |
| 단계 최대 32개 | 시퀀스는 단계가 1개에서 32개 사이입니다. |

시퀀스나 단계의 알 수 없는 키는 GitPoulpi가 파일을 다시 쓸 때 유지됩니다. 볼 수 있는 시퀀스 사이의 중복 ID는
보고됩니다. `[keybindings.sequence] <id> = "<chord>"`로 하나를 바인딩합니다. 예:
`backup = "Ctrl+G b"`.
