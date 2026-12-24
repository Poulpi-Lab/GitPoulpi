[English](../desktop-toml.md) · [Čeština](../cs/desktop-toml.md) · [Deutsch](../de/desktop-toml.md) · [Español](../es/desktop-toml.md) · [Français](../fr/desktop-toml.md) · [Italiano](../it/desktop-toml.md) · [日本語](../ja/desktop-toml.md) · **한국어** · [Nederlands](../nl/desktop-toml.md) · [Polski](../pl/desktop-toml.md) · [Português (Brasil)](../pt-BR/desktop-toml.md) · [Português (Portugal)](../pt-PT/desktop-toml.md) · [Русский](../ru/desktop-toml.md) · [Svenska](../sv/desktop-toml.md) · [Türkçe](../tr/desktop-toml.md) · [Українська](../uk/desktop-toml.md) · [简体中文](../zh-CN/desktop-toml.md)

# `desktop.toml` 참조

`desktop.toml`의 모든 키와 기본값, 그리고 그 역할입니다. [GitPoulpi Desktop](desktop.md)의 인터페이스 설정입니다. 파일 위치와 값이 정해지는 방식은 [설정 참조](config-reference.md)를 보세요. 공통 설정은 [`config.toml`](config-toml.md)에 있고, 터미널 UI는 인터페이스 설정의 자체 사본을 [`tui.toml`](tui-toml.md)에 둡니다.

이 파일은 데스크톱 창만 씁니다. 파일이 없으면 창은 내장 기본값으로 시작하며, 파일을 `tui.toml`에서 복사하는 일은 없습니다. CLI에서는 키를 `desktop.ui.<키>`로 씁니다(`gitpoulpi config set desktop.ui.theme nord`). `gitpoulpi config path`는 파일을 `desktop_file`로 출력하고, 변수 `GITPOULPI_DESKTOP_UI_<KEY>`는 한 번 실행하는 동안 키를 덮어씁니다. 외부(텍스트 편집기, CLI)에서 바꾼 내용은 1초 안에 적용됩니다.

표에서 **다시 시작**은 값을 시작할 때 읽는다는 뜻입니다. 나머지는 즉시 적용됩니다(또는
다음 새로 고침, fetch, 설정 닫기 때 적용됩니다).

## `desktop.toml`의 `[ui]`

이 키들은 `tui.toml`과 이름, 값, 의미가 같고, `ui.avatars`를 제외하면 기본값도 같습니다. 값은 인터페이스마다 따로 보관됩니다.

**로그 및 그래프**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.theme` | `"system"` | 색상 테마: 내장 슬러그(`gitpoulpi theme list`가 모두 나열), `<config>/themes/`에 있는 파일의 슬러그, 또는 `system`(시스템 모양에 따라 GitPoulpi Dark 또는 Light, 변화를 실시간으로 따름). 터미널 UI의 **Terminal (16 colors)** 테마(`terminal`)는 제공하지 않습니다. 이 테마를 지정한 파일은 `system`이 됩니다. [테마](themes.md)를 보세요. |
| `ui.graph_color_theme` | `"theme"` | 레인 팔레트: `theme`(테마를 따름) 또는 임의의 레인 팔레트 이름. |
| `ui.graph_lane_background` | `"off"` | `off` 또는 `row_tint`(그래프 뒤의 옅은 레인 색 띠와 그 가장자리의 막대). |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle`(`row_tint`일 때만). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left`와 `right`는 세로 열로 그립니다. |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: 도구 모음에서 버튼이 놓이는 위치. |
| `ui.toolbar_pr_pinned` | `true` | 풀 리퀘스트 버튼을 도구 모음의 맨 끝에 고정합니다. `false`이면 다른 버튼과 함께 배치됩니다. |
| `ui.statusbar_position` | `"bottom"` | `top`(저장소 탭 위) 또는 `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom` 또는 `left`(왼쪽 가장자리의 세로 열). |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: 옮기거나 크기를 바꾼 대화상자의 자리를 GitPoulpi를 닫을 때까지 유지할지(기본값), 다음 실행을 위해 디스크에 저장할지, 전혀 유지하지 않을지 정합니다. |
| `ui.graph_show_stashes` | `true` | Log에 stash마다 한 행을 표시합니다. |
| `ui.ref_connector` | `true` | ref 레이블에서 해당 commit까지 가는 선을 그립니다. |
| `ui.ref_tree` | `true` | Refs 사이드바에서 브랜치와 tag를 `/` 기준으로 폴더로 묶습니다. |
| `ui.tree_folders_first` | `true` | 파일 창의 트리 보기에서 폴더가 하위 폴더를 파일보다 먼저 나열합니다. `false`이면 경로 순서를 그대로 둡니다. |
| `ui.graph_ghost_ref` | `true` | 포인터를 올린 commit에 자체 ref가 없으면, Log의 Ref 열에 그 commit이 속한 브랜치를 흐린 알약 모양으로 표시합니다. |
| `ui.reveal_on_ref_click` | `true` | Refs 창에서 ref를 한 번 클릭하면 Log가 그 commit까지 스크롤하고 행이 깜박입니다. 선택은 움직이지 않습니다. |
| `ui.log_wip_counts_in_message` | `true` | 변경 열이 숨겨져 있는 동안 WIP 메시지에 WIP 변경 수를 표시합니다. |
| `ui.log_columns_layout` | `"fit"` | `fit`: 보이는 모든 열이 창에 맞고 `message`만 늘어나거나 줄어듭니다. `scroll`: 열이 너비를 유지하고, 표가 창보다 넓으면 가로로 스크롤됩니다. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | 비어 있음 | 표시되는 Log 열(`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`)과 그 순서. 열을 숨기거나 끌 때 기록됩니다. `message`는 숨길 수 없습니다. 너비는 [`ui.column_widths_px`](#log-열과-commit-열)에 있습니다. |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order` | 비어 있음 | diff 옆 [commit 열](interface-tour.md#commit-열)의 부분으로, Log의 열과는 별개입니다: 표시할 부분의 이름(비어 있으면 레인, 메시지, 작성자, 날짜)과 그 순서. `message`는 숨길 수 없습니다. 너비는 [`ui.commit_column_widths_px`](#log-열과-commit-열)에 있습니다. |
| `ui.sidebar_sections_hidden` | 비어 있음 | 숨긴 왼쪽 창 섹션(`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). 자체 선택이 없는 저장소의 기본값입니다. |
| `ui.sidebar_sections_scope` | `"repository"` | `repository`(저장소마다 자체 선택을 유지) 또는 `global`(모든 저장소가 `ui.sidebar_sections_hidden`을 표시). |
| `ui.language` | `"auto"` | 인터페이스 언어: `auto`(시스템 로캘, 없으면 영어), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **실시간.** `GITPOULPI_LANG`과 `--lang`이 우선합니다. |
| `ui.translate_git_terms` | `false` | `true`: 영어 단어 대신 선택한 언어의 git 용어를 씁니다. **실시간.** |
| `ui.git_terms_english` | `false` | ja, ko, zh-CN만: 음역 대신 영어 git 용어를 표시합니다. `ui.translate_git_terms`가 `true`인 동안에는 효과가 없습니다. **실시간.** |

**아바타**(켜면 작성자 이메일의 SHA-256 해시가 Gravatar로 전송되고, 연결된 GitHub/GitLab
계정에도 요청합니다)

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.avatars` | `"graph"` | `graph`(그래프의 commit 원 안. `ui.log_node_style = "avatar"`이면 병합 커밋에도 표시), `author`(작성자 열), `both`(둘 다: commit 원과 작성자 열), `off`. 데스크톱의 기본값은 `graph`이고 터미널 UI의 기본값은 `off`입니다. 예전 `ui.show_avatars`(`true`)는 `ui.avatars`가 없는 동안 `author`로 읽힙니다. |
| `ui.avatar_fallback` | `"identicon"` | `identicon`(로컬에서 생성) 또는 `initials`. |
| `ui.author_tooltip_avatar` | `false` | Log 행 작성자의 툴팁이 이름과 이메일 옆에 작성자의 아바타를 보여 줍니다. 꺼져 있으면 이름과 이메일만 보입니다. 설정 > 모양 > **작성자 툴팁에 아바타 표시**. |

**diff 및 편집기 표시**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` 또는 `split`. |
| `ui.diff_hunks_only` | `true` | `false`이면 변경 사항을 제자리에 둔 채 파일 전체를 보여 줍니다. |
| `ui.diff_whitespace_glyphs` | `false` | WS: 공백을 `·`, 탭을 `→`, 줄 끝을 `¬`로 옅은 색으로 그립니다. 복사하면 언제나 실제 텍스트가 됩니다. |
| `ui.diff_ignore_whitespace` | `false` | 공백 무시(diff 막대의 `...` 메뉴, `Shift+S`): 공백만 다른 변경을 바뀌지 않은 줄로 보여 줍니다. 이 키가 없는 동안 예전 `ui.diff_show_whitespace`가 `false`이면 여기서 `true`로 읽힙니다. 예전 키는 다시 쓰이지 않으며 기호를 켜지도 않습니다. |
| `ui.diff_word_wrap` | `false` | diff의 긴 줄을 줄 바꿈합니다. |
| `ui.diff_intraline` | `true` | 바뀐 줄에서 바뀐 단어를 더 진한 배경으로 칠합니다. |
| `ui.minimap` | `false` | diff와 편집기의 스크롤바 옆에 미니맵을 표시합니다. |
| `ui.input_color` | `"theme"` | 텍스트 필드 배경: `theme`, `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` 색, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | AI commit 작성기를 열 때 각 제안의 파일을 `expanded` 또는 `collapsed`로 보여 줍니다. |
| `ui.blame_side` | `"right"` | Blame 보기에서 주석 열이 놓이는 쪽: `right` 또는 `left`. |
| `ui.pr_terminology` | `"auto"` | `auto`(GitHub에서는 pull request, GitLab에서는 merge request), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | 체크아웃한 브랜치의 최신 요청이 닫히거나 merge되면 도구 모음의 해당 칩을 숨기고, 대신 흐리게 표시된 "+ PR" 칩을 보여 줍니다. |

diff 안에서 바꾼 diff 토글은 여기에 바로 저장됩니다.

**날짜**: `ui.date_format`(`"YYYY-MM-DD"`, Blame / 파일 기록의 날짜 열),
`ui.date_time_format`(`"YYYY-MM-DD HH:mm"`, Log의 날짜 열),
`ui.date_verbose_format`(`"D MMMM YYYY HH:mm"`, commit 세부 정보). 토큰은
[`tui.toml`](tui-toml.md#tuitoml의-ui)과 같습니다. `ui.date_locale`(기본값 `"system"`
또는 `"english"`)은 언어와 관계없이 월과 요일 이름을 영어로 유지합니다.

**에이전트와 창**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | 창이 에이전트의 `ui show` / `ui propose`를 받아들입니다. [MCP와 에이전트](mcp-and-agents.md#사용자에게-보여-주기)를 보세요. |
| `ui.reuse_window` | `true` | **열려 있는 창 재사용**(설정 > 런처). 데스크톱 창이 열려 있는 동안 데스크톱을 다시 시작하면 폴더를 그 창의 탭으로 열고 그 창을 앞으로 가져옵니다. 끄면 시작할 때마다 새 창을 엽니다. `gitpoulpi-desktop --add`는 항상 열려 있는 창을 사용합니다. |

**이미지**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.image_view` | `true` | 이미지인 바이너리 파일을 Diff 보기와 파일 보기에서 그림으로 표시합니다. |
| `ui.image_view_max_mib` | `32` | 이보다 큰 이미지(MiB, 1~1024)는 디코딩하지 않고 정보 카드를 대신 보여 줍니다. |
| `ui.image_view_max_unit` | `"auto"` | 설정에서 한도를 보여 주는 단위: `mib`, `gib` 또는 `auto`. 표시 전용입니다. |
| `ui.image_view_pixelated_from` | `"2x"` | 확대할 때 부드럽게 처리하는 대신 네모난 픽셀을 보여 주기 시작하는 배율: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | 변경 전과 변경 후 창이 배율과 스크롤 위치를 공유합니다. |

**보관되지만 데스크톱 창은 읽지 않음**: `ui.graph_colorization`(불러올 때 받아들이지만
이 값을 읽는 곳은 없음)과 `ui.tab_dir_follow`(탭의 폴더를 따라가려면 GitPoulpi를 둘러싼
셸이 필요한데, 데스크톱 창에는 셸이 없음).

## 데스크톱 전용 키

이 `[ui]` 키들은 `desktop.toml`에만 있습니다. 크기와 위치는 논리 픽셀 단위입니다(확대/축소에
맞춰 크기가 바뀜). 파일에 있는 범위 밖의 값은 읽을 때 범위 안으로 되돌려지고,
`gitpoulpi config set desktop.ui.<키>`는 그런 값을 거부합니다.

### 메뉴 표시줄과 확대/축소

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.menu_bar` | `"auto"` | `auto`: `Alt`나 `F10`을 누를 때까지 메뉴 표시줄을 숨깁니다(`Alt`를 짧게 누르면 키보드가 옮겨 간 상태로 표시합니다). `always`: 항상 표시합니다. `never`: 전혀 표시하지 않으며 `Alt`와 `F10`은 아무 동작도 하지 않고, 명령 팔레트에서는 여전히 모든 명령을 사용할 수 있습니다. 설정 > 모양 > **메뉴 표시줄**. |
| `ui.zoom_percent` | `100` | 창 전체의 확대/축소(인터페이스 배율과 글꼴 크기), 50~300. `Ctrl+Plus`, `Ctrl+Minus`, `Ctrl+0`으로도 바뀝니다. 설정 > 모양 > **확대/축소 (%)**. |

### 글꼴

창의 다섯 부분에는 각자의 글꼴이 있고, 각각 키가 세 개입니다:
`ui.font_<area>_family`, `ui.font_<area>_size`, `ui.font_<area>_weight`.
`<area>`는 아래 단어 중 하나입니다. 설정 > 모양의 **글꼴** 아래에 있으며 바로
적용됩니다. 키가 없으면 기본값입니다. 읽을 수 없는 값(다섯 단어 중 어느 것도
아닌 굵기, 숫자가 아니거나 범위를 벗어난 크기, 비어 있거나 여러 줄인 패밀리)도
기본값이 되며 파일의 나머지 부분은 건드리지 않습니다. `gitpoulpi config set`은
그런 값을 거부합니다. 이 컴퓨터에 설치되지 않은 패밀리는 내장 글꼴로 그립니다.

| 부분 | 대상 | 기본 크기 | 크기 |
|---|---|---|---|
| `ui` | 도구 모음, 메뉴, 탭, 대화상자, 설정, 상태 표시줄: 창의 기본 글자로, 더 작은 레이블의 크기가 여기서 정해집니다 | `16` | 12~22 |
| `log` | Log의 행(메시지, 작성자, 날짜, SHA)과 열 머리글 | `13` | 10~18 |
| `sidebar` | Refs 패널과 오른쪽 패널의 목록(그 기본 글자) | `16` | 12~22 |
| `details` | 선택한 commit의 세부 정보와 메시지(메시지의 글자) | `13` | 10~20 |
| `code` | diff, 파일 보기, 편집기, merge 편집기(고정폭, 행은 글자에 맞춰 커짐) | `12` | 9~24 |

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.font_ui_family`, `ui.font_log_family`, `ui.font_sidebar_family`, `ui.font_details_family`, `ui.font_code_family` | `""` | 이 컴퓨터에 설치된 글꼴 패밀리. 비어 있으면 내장 글꼴입니다(Adwaita Sans, `code`는 JetBrains Mono). |
| `ui.font_ui_size`, `ui.font_log_size`, `ui.font_sidebar_size`, `ui.font_details_size`, `ui.font_code_size` | 위 참고 | 확대/축소 100%에서의 논리 픽셀 크기(확대/축소에 따라 비례). |
| `ui.font_ui_weight`, `ui.font_log_weight`, `ui.font_sidebar_weight`, `ui.font_details_weight`, `ui.font_code_weight` | `"regular"` | `light`, `regular`, `medium`, `semibold`, `bold`. 이유가 있어 굵은 글자(제목, 체크아웃된 브랜치)는 굵게 남습니다. |

### Log 모양

설정 > 로그 및 그래프에 있으며 바로 적용됩니다. 읽을 수 없는 값은 기본값입니다.

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.log_row_spacing` | `"compact"` | Log 두 행 사이의 공간: `compact`(22 px 행), `comfortable`(4 px 더), `spacious`(8 px 더). 글자, 그래프의 레인과 원, ref 연결선은 가운데에 머뭅니다. 설정 > 로그 및 그래프 > **행 간격**. |
| `ui.log_node_size` | `"normal"` | 그래프 원과 그 안의 아바타 크기: `small`, `normal`, `large`. 원은 행보다 커지지 않습니다. 큰 원은 더 넉넉한 간격에서 제 크기가 됩니다. 설정 > 로그 및 그래프 > **그래프 원 크기**. |
| `ui.log_node_style` | `"dot"` | 그래프가 병합 커밋을 그리는 방식: `ringed`(작은 점을 고리가 둘러쌈), `dot`(레인 색으로 채운 점, 작은 원보다 조금 큼), `avatar`(다른 커밋처럼 작성자 이미지. `ui.avatars`가 `graph` 또는 `both`일 때만이며, 그 밖에는 `dot`). 다른 커밋은 이 설정을 따르지 않으며, 이미지 표시 여부는 `ui.avatars`만으로 정해집니다. 이전 값도 읽힙니다: `dots`와 `large_dots`는 `dot`, `avatars`는 `avatar`. 설정 > 로그 및 그래프 > **merge commit 모양**. |
| `ui.log_commit_style` | `"ring"` | 그래프에서 아바타가 없는 커밋을 그리는 방식. `ui.avatars`가 `graph`도 `both`도 아닐 때는 병합 커밋을 뺀 모든 커밋에 적용됩니다: `ring`(속이 빈 작은 고리), `dot`(레인 색으로 채운 작은 점으로 고리와 너비가 같음), `ringed`(작은 점을 고리가 둘러쌈). `ui.avatars = "graph"` 또는 `"both"`이면 커밋에 작성자 이미지가 대신 표시됩니다. 병합 커밋은 `ui.log_node_style`을 따릅니다. 설정 > 로그 및 그래프 > **commit 모양**. |

### 창과 패널

창을 옮기거나 크기를 바꾸거나 최대화할 때, 또는 구분선을 끌 때 기록됩니다.

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.window_width`, `ui.window_height` | `1500`, `900` | 창 크기, 900 x 560부터 16000 x 16000까지. **다시 시작.** |
| `ui.window_x`, `ui.window_y` | 없음 | 창의 왼쪽 위 모서리, -32000~32000. 없으면 창 관리자가 배치합니다. **다시 시작.** |
| `ui.window_maximized` | `false` | 창을 최대화한 상태로 엽니다. **다시 시작.** |
| `ui.left_pane_visible`, `ui.right_pane_visible` | `true`, `true` | Refs 사이드바와 오른쪽 패널을 표시할지 여부. |
| `ui.left_pane_width` | `260` | Refs 사이드바의 너비, 180~520. |
| `ui.right_pane_width` | `380` | 오른쪽 패널의 너비, 280~760. |

### Log 열과 commit 열

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.column_widths_px.ref_w` | `190` | Log의 Ref 열, 64~420. |
| `ui.column_widths_px.graph_w` | `180` | 그래프 열, 48~700. |
| `ui.column_widths_px.author_w` | `130` | 작성자 열, 72~400. |
| `ui.column_widths_px.date_w` | `132` | 날짜 열, 124~240. |
| `ui.column_widths_px.sha_w` | `72` | SHA 열, 72~160. |
| `ui.column_widths_px.message_w` | 없음 | Log `scroll` 레이아웃의 메시지 열, 80~4000, 거기서 끌거나 맞춘 뒤에 생깁니다. 없으면 다른 열이 남긴 너비를 씁니다. `fit` 레이아웃은 무시합니다. |
| `ui.commit_column` | `"auto"` | diff, 파일, blame 보기 옆의 commit 열: `auto`(창이 충분히 넓을 때 표시), `on`, `off`. |
| `ui.commit_column_mode` | `"file"` | 보여 주는 목록: `file`(열린 파일의 commit) 또는 `all`(모든 commit, 그래프 포함). |
| `ui.commit_column_widths_px` | 비어 있음 | commit 열 각 부분의 드래그한 너비로, 이름(`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`)별로 24~800. 적지 않은 부분은 자동이고, 알 수 없는 이름은 버려집니다. |

메시지 열은 다른 열이 남긴 너비를 씁니다. 단, `scroll` 레이아웃에서 크기를
정한 뒤에는 예외입니다. `ui.column_widths_px`에는 자체 너비가 없는 저장소의
너비가 들어 있습니다(아래 참고).

## `[repos."<path>"]`

창이 저장소마다 그 저장소의 경로 아래에 기억하는 것: `column_widths_px`
([`ui.column_widths_px`](#log-열과-commit-열)와 같은 다섯 키, 같은 범위), 즉 그
저장소 고유의 Log 열 너비입니다. 없으면 저장소는 `ui.column_widths_px`를 씁니다.
`gitpoulpi config get|set`으로는 접근할 수 없습니다.

## `[keybindings]`

데스크톱 창 고유의 단축키입니다. 설정 > 키보드 및 마우스(**단축키** 탭)에서 편집합니다.
문법과 규칙은 `tui.toml`과 같습니다: `[keybindings.<context>] <action> = "<chord>"`, 대체
키는 목록으로, `[]`는 할당 해제이며, 줄을 지우면 기본값으로 돌아갑니다.

```toml
[keybindings.global]
settings = ["Ctrl+,", "F2"]
```

컨텍스트, 동작 ID, 기본값, 충돌: [키보드 단축키](keybindings.md#키-다시-할당).
