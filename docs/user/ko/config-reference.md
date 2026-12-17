[English](../config-reference.md) · [Čeština](../cs/config-reference.md) · [Deutsch](../de/config-reference.md) · [Español](../es/config-reference.md) · [Français](../fr/config-reference.md) · [Italiano](../it/config-reference.md) · [日本語](../ja/config-reference.md) · **한국어** · [Nederlands](../nl/config-reference.md) · [Polski](../pl/config-reference.md) · [Português (Brasil)](../pt-BR/config-reference.md) · [Português (Portugal)](../pt-PT/config-reference.md) · [Русский](../ru/config-reference.md) · [Svenska](../sv/config-reference.md) · [Türkçe](../tr/config-reference.md) · [Українська](../uk/config-reference.md) · [简体中文](../zh-CN/config-reference.md)

# 설정 참조

어느 설정 파일에 무엇이 들어 있는지, 파일이 어디에 있는지, 값이 어떻게 정해지는지 설명합니다. 각 키와 기본값, 그 역할은 해당 파일의 페이지에 있습니다: [`config.toml`](config-toml.md), [`tui.toml`](tui-toml.md), [`desktop.toml`](desktop-toml.md). 파일을 직접 편집해야 하는 일은
드뭅니다. [설정 화면](settings.md)(`Ctrl+,`)이 값을 바꿀 때마다 파일에 기록하며,
`gitpoulpi config set`도 마찬가지입니다.

## 두 파일: `config.toml`과 `tui.toml`

설정은 같은 폴더에 있는 두 파일에 나뉘어 있습니다.

| 파일 | 담고 있는 것 |
|---|---|
| `config.toml` | GitPoulpi를 어떤 방식으로 쓰든 공통인 모든 것: 저장소, 계정과 연동, git 동작, AI, MCP, 업데이트, 설치, 외부 도구, 그리고 [`config.toml`의 `[ui]`](config-toml.md#configtoml의-ui)에 나열된 소수의 `[ui]` 키. |
| `tui.toml` | 터미널 UI의 인터페이스 설정: `[ui]`의 대부분(테마, 레이아웃, 열, diff와 이미지 표시, 언어, 마우스와 터미널 옵션 등), `[keybindings]` 테이블 전체, 그리고 `merge.side_by_side_min_width`. [`tui.toml`의 `[ui]`](tui-toml.md#tuitoml의-ui), [`[keybindings]`](tui-toml.md#keybindings), [`[merge]`](tui-toml.md#merge)에 나열되어 있습니다. |

[GitPoulpi Desktop](desktop.md)에는 같은 폴더에 세 번째 파일 [`desktop.toml`](desktop-toml.md)이 있습니다.
인터페이스마다 따로인 `[ui]` 키와 `[keybindings]`의 자체 사본에, 자체 키 몇 개(창 크기, 확대/축소,
메뉴 표시줄)가 더해집니다. `tui.toml`은 읽지도 쓰지도 않습니다.
[설정: 공유 파일 하나, 인터페이스마다 파일 하나](desktop.md#설정-공유-파일-하나-인터페이스마다-파일-하나)를 보세요.

- **`tui.toml`이 생기는 방식.** GitPoulpi가 스스로 만들며, `config.toml`에 있는
  인터페이스 설정의 사본으로 시작합니다. 터미널 UI가 시작될 때 `config.toml`이 있으면
  그때, 아니면 인터페이스 설정을 처음 바꿀 때입니다. 이 과정에서 `config.toml`은
  수정되지 않습니다.
- **일단 생기면 그 파일이 유일한 출처입니다.** 파일이 담당하는 키 중 언급되지 않은
  키는 기본값을 쓰며, 예전 `config.toml`에 아직 남아 있을 수 있는 값은 쓰지 않습니다.
  그런 키를 초기화하려면 `tui.toml`에서 지우세요.
- **이전 GitPoulpi**를 이 버전 옆에 설치해 두면 그 버전은 자신의 전체 `config.toml`을
  계속 읽습니다. 이전 버전에서 나중에 바꾼 설정은 새 버전이 반영하지 않으며, 반대도
  마찬가지입니다.
- **키가 어느 파일에 있는지.** `gitpoulpi config get <key>`는 파일을 JSON 필드 `file`로
  출력하고(`--json`), `gitpoulpi config set <key> <value>`는 그 파일에 기록하며,
  `gitpoulpi config path`는 `path`(`config.toml`)와 `tui_file`(`tui.toml`)을 출력합니다.
  `gitpoulpi config get`, `set`과 `GITPOULPI_UI_*` 변수는 키를 어느 파일이 담고 있든
  같은 키 이름(`ui.theme`)을 씁니다. 변수는 여전히 두 파일보다 우선합니다.
- **설치.** 주 설치가 아닌 설치의 모양은 `config.toml`의
  `[installation.settings.<id>]` 항목에 그대로 있습니다([`[installation]`](config-toml.md#installation-이-컴퓨터의-gitpoulpi마다-항목-하나) 참고).

## 위치와 값이 정해지는 방식

| | |
|---|---|
| 파일 | `%APPDATA%\GitPoulpi\config.toml` (Windows), `~/.config/gitpoulpi/config.toml` (Linux), `~/Library/Application Support/GitPoulpi/config.toml` (macOS), 그리고 그 옆의 `tui.toml`과 `desktop.toml`. `gitpoulpi config path`가 이들을 출력합니다. |
| 다른 폴더 | `GITPOULPI_CONFIG_DIR=<dir>`은 설정 폴더 전체(파일들, `sessions/`, 데몬 포트 파일)를 옮깁니다. 포터블 설치, 테스트, 또는 에이전트를 자신의 설정과 분리해 두는 용도입니다. |
| 우선순위 | 내장 기본값, 그다음 `config.toml`(`tui.toml`이 담당하는 키는 `tui.toml`), 그다음 `GITPOULPI_*` 변수, 그다음 명령줄 플래그입니다. 가장 뒤의 것이 이깁니다. 잘못된 값(파일의 철자가 틀린 선택지, 잘못된 변수)은 조용히 무시되지 않고 항상 오류가 됩니다. |
| 변수 | 키를 대문자로 바꾸고 점을 밑줄로 바꿉니다. `general.auto_prune`은 `GITPOULPI_GENERAL_AUTO_PRUNE`입니다. GitPoulpi가 실제로 읽는 키에만 해당합니다([`config.toml`](config-toml.md)과 [`tui.toml`](tui-toml.md) 페이지에서 *사용하지 않음*으로 표시된 키나 `ui.log_columns_hidden` 같은 목록은 제외). |
| 플래그 | `--backend git2\|system`은 파일에 무엇이 있든 그 명령이 시작하는 데몬의 기본 Git 백엔드(`git_backend.main`)를 정합니다. |
| 토큰과 키 | 이 파일에는 절대 저장하지 않습니다. 호스팅 토큰과 AI API 키는 시스템 자격 증명 도우미(Git Credential Manager, libsecret / `pass`, Keychain)로 가며, 파일에는 참조(`token_ref`)만 남습니다. 도우미가 없으면 토큰 저장이 메시지와 함께 실패하고 토큰은 세션 동안만 유지됩니다. |

```
gitpoulpi config path                          # the file, and whether it exists yet
gitpoulpi config get general.auto_stash        # the value, the layer it came from (default/file/env/flag), and whether anything reads it
gitpoulpi --json config get ui                 # a whole section
gitpoulpi config set general.auto_stash always # checked against the schema, then written
```

`config set`은 파일을 간결하게 유지하고(누군가 설정한 키만 둠), 요청받지 않은 키는 그대로
두지만 주석은 지웁니다. 목록과 전체 표는 거부하며, `keybindings.*`는 예외입니다(여러 키 조합을
공백으로 구분하고, 비우면 바인딩 해제). `[[profiles]]`, `[[integrations]]`, `[[ai.profiles]]`는
설정 화면에서 또는 직접 편집하세요.

## 저장소별 설정: `.gitpoulpi/repo-state.toml`

저장소 안에 보관되며, 폴더가 스스로를 무시하므로(`*`만 있는 `.gitignore`) 변경 사항으로
나타나지 않습니다. TUI와 CLI가 기록하며 직접 편집할 일은 드뭅니다.

| 키 | 설명 | 설정 방법 |
|---|---|---|
| `[preferences] encoding` | 여기서 `git.default_encoding`을 재정의 | 설정 > Git 및 인코딩 |
| `[preferences] lfs_enabled` | 여기서 `git.lfs_enabled`를 재정의 | 설정 > Git 및 인코딩 |
| `[preferences.git_backend]` | `main`과 `[preferences.git_backend.operations]`: 이 저장소 자체의 Git 백엔드 선택이며 [`[git_backend]`](config-toml.md#git_backend-git-작업을-어떤-구현이-하는가)와 같은 형태. 전역 선택보다 우선합니다 | 설정 > Git 및 인코딩(**Git 백엔드**, 기본 백엔드) |
| `[preferences] profile` | 여기서 commit에 서명하는 `[[profiles]]` ID. 없으면 `general.active_profile` | 도구 모음의 프로필 콤보박스, **저장소: 프로필 변경...** |
| `[preferences] autocrlf`, `eol` | *아직 사용하지 않음* | 설정 > Git 및 인코딩 |
| `[preferences] push_after_commit` | 각 commit 뒤에 브랜치를 업스트림으로 push (없으면 꺼짐) | 설정 > 저장소별 설정 > Commit |
| `[preferences] skip_hooks_by_default` | commit 양식의 훅 건너뛰기가 선택된 채로 시작 (없으면 꺼짐) | 설정 > 저장소별 설정 > Commit |
| `[preferences] squash_merge` | 로컬 브랜치 merge를 squash: 스테이징만 하고 merge commit을 만들지 않음 (없으면 꺼짐) | 설정 > 저장소별 설정 > Merge 옵션 |
| `[preferences] template_apply`, `template_strip_comments` | 비어 있는 commit 양식을 템플릿으로 미리 채움, commit할 때 `#` 주석 줄 제거 (둘 다 없으면 꺼짐) | 설정 > 저장소별 설정 > 메시지 템플릿 |
| `[preferences] conflict_detection` | 이 저장소의 사전 충돌 감지. 없으면 `general.conflict_detection`을 따름 | 설정 > 저장소별 설정 > 충돌 방지 |
| `[preferences] conflict_base_branches` | 이 저장소 자체의 기준 브랜치 패턴, 한 줄에 하나 (**자체 목록**으로 계속 사용됨) | 설정 > 저장소별 설정 > 충돌 방지 |
| `[preferences] conflict_base_source` | 기준 브랜치의 출처: `default`(전역 기본 목록), `list`(`conflict_base_list`) 또는 `own`(`conflict_base_branches`). 없으면 자체 패턴이 있을 때는 그것을, 아니면 기본값을 사용 | 설정 > 저장소별 설정 > 충돌 방지 |
| `[preferences] conflict_base_list` | 출처가 `list`일 때 이 저장소가 따르는 `[conflict_prevention.lists.<name>]`. 삭제된 목록은 기본값으로 되돌아감 | 설정 > 저장소별 설정 > 충돌 방지 |
| `commit-template.txt` (`repo-state.toml` 옆의 파일) | commit 템플릿. git의 `commit.template`이 이 파일을 가리킴 | 설정 > 저장소별 설정 > 메시지 템플릿 |
| `[preferences.ai_instructions]` | `text`, `mode = "add" \| "replace"`: 이 저장소의 AI 지침 | 설정 > 저장소별 설정 > AI |
| `[preferences.ai_overrides.<action>]` | 여기서 한 동작의 `profile`, `instructions` | 설정 > 저장소별 설정 > AI |
| `default_remote` | 원클릭 Push/Pull/Fetch가 사용하는 리모트 | 리모트 메뉴, `gitpoulpi remote default <name>` |
| `hosting_integration` | 여기에 고정된 `[[integrations]]` 프로필 | `gitpoulpi hosting use --id` |
| `pulls_source`, `issues_source` | PR / 이슈 목록이 읽는 제공자 프로젝트, `{ integration, project, filter }` 형태. `filter`는 선택 사항입니다: 목록 쿼리에 AND로 붙는 제공자 고유의 추가 절(Jira JQL 조각, Azure WIQL 조건, Trello 목록 이름). GitHub와 GitLab은 무시합니다. | 사이드바 섹션, `gitpoulpi hosting link` |
| `[preferences] merge_fast_forward` | 여기서 `git.merge_fast_forward`를 재정의합니다: `never`, `allowed`, `only` | 설정 > 저장소별 설정 > Merge 옵션 |
| `[preferences] default_push_targets` | 새 브랜치가 함께 push되는 리모트. 브랜치가 처음 upstream을 얻을 때 브랜치에 복사됩니다 | 설정 > 저장소별 설정 > Git 및 인코딩. [여러 리모트](multiple-remotes.md) 참고 |
| `[preferences.ai_review]`, `[preferences.ai_hosting_reply]` | `[ai.review]`와 `[ai.hosting_reply]` 키에 대한 이 저장소 자체의 값. 없는 키는 전역 값을 따릅니다 | 설정 > 저장소별 설정 > AI |
| `hosting_post_as`, `hosting_identity` | 이 저장소에서 호스트로 보내는 메시지가 게시되는 이름(`general.hosting_post_as`를 재정의), 그리고 설정된 이름이 없을 때 봇 토큰으로 처음 게시한 메시지에서 GitPoulpi가 알아낸 로그인 | 설정 > 저장소별 설정 > SSH 및 자격 증명. [대화](conversations.md#게시-이름) 참고 |
| `assignment_blocked` | 이 저장소의 이슈와 pull request에서는 GitPoulpi로 아무것도 할당할 수 없습니다 | `gitpoulpi hosting assignment --block \| --allow` |
| `board_labels` | 워크플로가 없는 호스트에서 이슈 보드의 열이 되는 레이블, 보드 순서대로 | 보드의 **열** 버튼 |
| `conversation_seen`, `conversation_events`, `posted_comment_ids` | 각 대화에서 마지막으로 읽은 곳(나머지는 읽지 않음), 시스템 이벤트 표시 여부, 이 설치가 게시한 댓글(봇이 편집하거나 삭제할 수 있는 것) | 대화 보기가 기록 |
| `reviews` | 요청별 앱 안 리뷰의 로컬 상태: 보류 중인 댓글, 확인한 파일 | 리뷰 보기가 기록 |
| `ref_visibility` | 숨기거나 솔로로 지정한 ref | Refs 사이드바, `gitpoulpi refs hide\|show\|solo` |
| `hidden_remotes` | 그래프에서 통째로 숨긴 리모트(모든 브랜치, 나중에 fetch하는 것 포함) | 리모트의 ⊙와 메뉴, `gitpoulpi refs hide --remote` |
| `folds`, `collapsed_*_ref_folders` | 접힌 사이드바 섹션과 브랜치 및 tag 폴더. `[folds]`에는 `status_folders`(스테이징 안 된 / 스테이징된 파일 트리의 접힌 폴더)와 `commit_folders`(commit의 변경된 파일 트리의 접힌 폴더. 모든 commit에 동일)도 있으며, 각각 500개 경로로 제한되고 오래된 것부터 삭제됩니다 | 사이드바, 파일 트리 |
| `pending_auto_stash` | GitPoulpi가 만들었으나 아직 되돌리지 않은 stash | 데몬이 기록. [자동 stash](log-and-history.md#자동-stash) 참고 |

## 기타 환경 변수

| 변수 | 효과 |
|---|---|
| `GITPOULPI_CONFIG_DIR` | 설정 폴더(위 참고). |
| `GITPOULPI_TOKEN_<ID>` | 저장된 토큰보다 우선하는, 프로필 `<ID>`의 호스팅 토큰(CI, 일회성 사용). |
| `GITPOULPI_GIT` | 실행할 `git` 실행 파일(기본값: `PATH`의 `git`. Windows에서는 Git for Windows의 `cmd\git.exe` 심(shim) 뒤의 실제 `mingw64\bin\git.exe`로, 호출당 프로세스 하나를 아낍니다). |
| `GITPOULPI_LANG=fr` | `ui.language`보다 우선하는 인터페이스 언어(모든 `ui.language` 값. `qps`는 번역가용 의사 로캘). 알 수 없거나 빈 값은 무시됩니다. |
| `GITPOULPI_TERMINAL_IMAGE=off` | 설정과 관계없이 그림을 전혀 사용하지 않습니다. |
| `GITPOULPI_TERMINAL_CELL_PX=9x21`, `GITPOULPI_TERMINAL_SUPERSAMPLE=1..4` | 그림 해상도 힌트(셀 크기(픽셀), 오버샘플링. 기본값 2이며 `1`은 CPU를 아낌). |
| `GITPOULPI_NO_BROWSER=1` | 웹 브라우저를 절대 실행하지 않습니다(URL은 여전히 표시됨). |
| `GITPOULPI_TIMING=1` | 요청 소요 시간을 임시 폴더의 `gitpoulpi-timing.log`에 기록합니다(성능 보고용). |
| `GITPOULPI_NO_EXIT_PAUSE=1` | TUI가 오류로 종료한 뒤 Enter를 기다리지 않습니다. |
