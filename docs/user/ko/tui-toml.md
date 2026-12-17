[English](../tui-toml.md) · [Čeština](../cs/tui-toml.md) · [Deutsch](../de/tui-toml.md) · [Español](../es/tui-toml.md) · [Français](../fr/tui-toml.md) · [Italiano](../it/tui-toml.md) · [日本語](../ja/tui-toml.md) · **한국어** · [Nederlands](../nl/tui-toml.md) · [Polski](../pl/tui-toml.md) · [Português (Brasil)](../pt-BR/tui-toml.md) · [Português (Portugal)](../pt-PT/tui-toml.md) · [Русский](../ru/tui-toml.md) · [Svenska](../sv/tui-toml.md) · [Türkçe](../tr/tui-toml.md) · [Українська](../uk/tui-toml.md) · [简体中文](../zh-CN/tui-toml.md)

# `tui.toml` 참조

`tui.toml`의 모든 키와 기본값, 그리고 그 역할입니다. 터미널 UI의 인터페이스 설정입니다. 파일 위치, 파일이 생기는 방식, 값이 정해지는 방식은 [설정 참조](config-reference.md)를 보세요. 공통 설정은 [`config.toml`](config-toml.md)에 있습니다.

표에서 **다시 시작**은 값을 시작할 때 읽는다는 뜻입니다. 나머지는 즉시 적용됩니다(또는
다음 새로 고침, fetch, 설정 닫기 때 적용됩니다).

## `tui.toml`의 `[ui]`

**로그 및 그래프**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.graph_renderer` | `"auto"` | `auto`(터미널이 그림을 그릴 수 있으면 그림, 아니면 문자), `image`, `text`. **다시 시작.** |
| `ui.image_protocol` | `"auto"` | 그림(그래프, 아바타)이 터미널에 전달되는 방식: `auto`, `kitty`, `iterm2`, `sixel`, `none`. `auto` = kitty, Ghostty, iTerm2 3.7.7 이상, 그리고 `kitty_graphics = true`인 herdr에서는 Kitty 프로토콜. WezTerm과 Rio(투명도 혼합), 이전 iTerm2와 mintty(불투명 배경)에서는 iTerm2 프로토콜. Windows Terminal, foot, Tabby, Konsole, mlterm, 뒤의 터미널이 sixel을 지원하는 tmux, 그리고 시작 응답에 sixel이 나오는 모든 터미널(`-ti vt340`으로 시작한 xterm, 이미지를 켠 VS Code 터미널)에서는 sixel(그래프 열과 아바타). zellij, screen, 알 수 없는 터미널에서는 문자. tmux에서 kitty 그림을 쓰려면 여기서 `kitty`를 고르고 `allow-passthrough on`이 필요합니다([멀티플렉서](multiplexers.md)). 터미널의 의사 콘솔이 그림을 버리거나 엉뚱한 곳에 놓는 경우(Windows의 WezTerm 20240203, Rio, mintty)에는 `ui.graph_renderer = "text"`를 쓰세요([터미널 고르기](terminals.md#windows)). **다시 시작.** |
| `ui.theme` | `"system"` | 색상 테마: 내장 슬러그(`gitpoulpi theme list`가 전체를 나열), `<config>/themes/`에 있는 파일의 슬러그, 또는 `system`(시작할 때 감지한 터미널의 밝거나 어두운 배경을 따름. 예전 값 `default`도 같은 뜻). `config set`은 알 수 없는 이름을 거부합니다. [테마](themes.md)를 참고하세요. |
| `ui.graph_color_theme` | `"theme"` | 레인 팔레트: `theme`(테마를 따름) 또는 임의의 레인 팔레트 이름: `gitpoulpi`, `light`, `material`, `serie`, 그리고 다른 테마의 팔레트. |
| `ui.graph_lane_background` | `"off"` | `off` 또는 `row_tint`(그래프 뒤의 옅은 레인 색 띠와 그 가장자리의 막대). **앱: 그래프 행 색조 전환**(`Ctrl+N Shift+Y`)이 이를 전환하고, **앱: 그래프 색상 테마 변경...**(`Ctrl+N Shift+T`)이 `ui.graph_color_theme`을 고릅니다. |
| `ui.graph_row_tint_strength` | `"medium"` | `strong`, `medium`, `subtle`(`row_tint`일 때만). |
| `ui.toolbar_position` | `"bottom"` | `top`, `bottom`, `left`, `right`. `left`와 `right`는 세로 열로 그리며, 80열 미만의 창에서는 `bottom`으로 되돌아갑니다. |
| `ui.dialog_geometry` | `"session"` | `session`, `saved`, `never`: 옮기거나 크기를 바꾼 대화상자(제목 표시줄이나 테두리를 끌거나 `Ctrl+N m`)가 자리를 유지할지 정합니다. 모든 대화상자에 적용되는 하나의 설정이며 각 대화상자가 자신의 위치와 크기를 따로 기억합니다. GitPoulpi를 닫을 때까지(기본값), 다음 실행에도(모든 대화상자가 데이터 폴더의 하나의 `dialog_geometry.txt`에 디스크 저장), 또는 유지하지 않음(모든 대화상자가 기본 위치와 크기로 열림). |
| `ui.toolbar_align` | `"start"` | `start`, `center`, `end`: 도구 모음에서 버튼이 놓이는 위치(행의 왼쪽·가운데·오른쪽, 열의 위·가운데·아래). |
| `ui.toolbar_pr_pinned` | `true` | 풀 리퀘스트 버튼을 도구 모음의 맨 끝에 고정합니다. `false`이면 다른 버튼과 함께 배치됩니다. |
| `ui.statusbar_position` | `"bottom"` | `top`(저장소 탭 위) 또는 `bottom`. |
| `ui.tabs_position` | `"top"` | `top`, `bottom`(창의 마지막 줄, 상태 표시줄 아래) 또는 `left`(왼쪽 가장자리의 열, 80열 미만에서는 위에 유지). |
| `ui.graph_show_stashes` | `true` | Log에 stash마다 한 행을 표시합니다. |
| `ui.ref_connector` | `true` | ref 배지에서 해당 commit까지 가는 가는 선. |
| `ui.column_resize` | `"line"` | Log, Radar, diff·파일·blame 보기의 commit 열에서 열 경계를 잡는 방식. `line`: 각 경계는 한 칸 폭의 틈이고 머리글에 작은 눈금이 있으며, 포인터가 경계 위(머리글 또는 표의 어디든)에 있는 동안 전체 높이에 걸쳐 가는 강조선이 그려지고 그 선의 어느 지점에서든 드래그하면 크기가 바뀝니다. `header`: 틈도 눈금도 없고, 경계 뒤 머리글 셀의 첫 글자가 밝아지며 거기서 드래그하면 크기가 바뀝니다(머리글에서만). 키보드 크기 조절 키와 팔레트 항목은 두 모드에서 같습니다. |
| `ui.ref_tree` | `true` | Refs 사이드바에서 브랜치와 tag를 `/` 기준으로 폴더로 묶습니다(`y`로 전환). |
| `ui.graph_ghost_ref` | `true` | Log의 Ref 열은 자체 ref가 없는 마우스를 올린 commit에, 열에 공간이 있으면, 소속 브랜치(없으면 원격 브랜치)의 이름을 흐린 알약 모양으로 표시하며, tag는 절대 표시하지 않습니다. 삭제된 브랜치는 그것을 병합한 merge commit의 제목에서 추론해 취소선으로 그립니다. 알약에 마우스를 올리면 종류가 표시됩니다. |
| `ui.tree_folders_first` | `true` | 파일 창(Changes, 상세, 비교)의 트리 보기에서 폴더가 파일보다 하위 폴더를 먼저 나열합니다. `false`이면 경로 순서를 그대로 유지합니다. 평평한 목록은 바뀌지 않습니다(설정 > 로그 및 그래프). |
| `ui.reveal_on_ref_click` | `true` | Refs 창에서 ref(브랜치, tag, 리모트 브랜치, stash)를 한 번 클릭하면 Log가 해당 commit으로 스크롤하고 행이 깜박입니다. commit 선택은 움직이지 않습니다. |
| `ui.log_wip_counts_in_message` | `true` | 변경 열이 숨겨져 있을 때 WIP 메시지에 WIP 변경 수를 표시합니다. |
| `ui.log_columns_layout` | `"fit"` | Log가 열을 배치하는 방식. `fit`: 보이는 모든 열이 창에 정확히 맞춰지고 `message`만 늘어나며, 창이 좁으면 열이 통째로 양보합니다. `scroll`: 열이 너비를 유지하고(`message`도), 양보하는 열이 없으며, 표가 창보다 넓으면 옆으로 스크롤됩니다. |
| `ui.log_column_widths_scroll` | 비어 있음 | 이전 방식: Log의 열 너비는 이제 저장소별로 저장소의 `repo-state.toml`(`[log_columns]`, 이름 -> 칸 수의 `fit` 및 `scroll` 맵. `scroll`은 `message`를 담을 수 있고 `fit`은 담지 않습니다)에 있습니다. 저장된 것이 없는 저장소는 있으면 이전의 `ui.log_column_widths` / `ui.log_column_widths_scroll`을 쓰고, 없으면 처음 열 때 내용에 맞춰집니다. |
| `ui.log_columns_hidden`, `ui.log_columns_order` | 비어 있음 | 표시되는 Log 열(`ref`, `graph`, `message`, `author`, `date`, `sha`, `changes`)과 그 순서. 열을 숨기거나 끌 때 기록되며 모든 저장소가 공유합니다. `message`는 숨길 수 없습니다. `ui.log_column_widths`는 이전 방식입니다(위 참고). |
| `ui.commit_column_columns_visible`, `ui.commit_column_columns_order`, `ui.commit_column_columns_widths` | 비어 있음 | diff 옆 [commit 열](interface-tour.md#commit-열)의 부분을 Log와는 별도로 저장합니다. 표시할 부분의 이름(`ref`, `graph`, `message`, `author`, `date`, `changes`, `sha`. 비어 있으면 레인, 메시지, 작성자, 날짜), 왼쪽에서 오른쪽으로의 순서(같은 이름으로 쓰며, 비어 있으면 방금 나열한 순서이고 빠진 이름은 그 순서대로 뒤에 붙습니다), 부분별로 끌어서 정한 너비(셀 단위, 빠진 부분은 자동)이며, 부분을 고르거나 옮기거나 크기를 바꿀 때 기록됩니다. `message`는 숨길 수 없습니다. 이 키가 생기기 전에 쓰인 세션 파일은 한 번 읽어 이 키로 옮겨집니다. |
| `ui.sidebar_sections_hidden` | 비어 있음 | 숨긴 왼쪽 창 섹션(`local`, `remote`, `worktrees`, `stashes`, `tags`, `pull_requests`, `issues`, `submodules`). 창의 오른쪽 클릭 메뉴나 팔레트에서 기록됩니다. 존재하는 섹션 중 적어도 하나는 항상 표시됩니다. 이 값은 기본값입니다. 저장소마다 자체 섹션을 숨길 수 있고(저장소의 상태 파일에 저장), 이 키는 자체 선택이 없는 저장소에 적용됩니다. *모든 저장소에 사용*이 이 키를 씁니다. |
| `ui.sidebar_sections_scope` | `"repository"` | 왼쪽 창 섹션을 누구의 선택으로 적용할지 정합니다. `repository`(저장소마다 자체 선택을 가지며 `ui.sidebar_sections_hidden`이 기본값)이거나 `global`(모든 저장소가 `ui.sidebar_sections_hidden`을 표시하며 변경도 거기에 기록됨)입니다. 전환해도 어느 쪽 선택도 사라지지 않습니다. `global`이 켜져 있는 동안에도 저장소별 선택은 상태 파일에 남습니다. 설정: *왼쪽 창 섹션*. |
| `ui.language` | `"auto"` | 인터페이스 언어: `auto`(시스템 로캘, 없으면 영어), `en`, `fr`, `es`, `pt-BR`, `pt-PT`, `it`, `de`, `zh-CN`, `ja`, `ko`, `ru`, `uk`, `pl`, `cs`, `nl`, `sv`, `tr`. **실시간.** `GITPOULPI_LANG`가 이를 재정의합니다. 이 빌드에 없는 언어는 영어로 표시됩니다. **앱: 언어 변경...**(`Ctrl+N l`)도 실시간 미리 보기와 함께 이를 설정합니다. CLI와 MCP 출력은 영어로 유지됩니다. |
| `ui.translate_git_terms` | `false` | `false`: commit, push, pull, stash, tag... 가 모든 언어에서 영어로 유지됩니다. `true`: 선택한 언어의 git 어휘(프랑스어의 "remiser", "étiquette", "valider"...). **실시간.** |
| `ui.git_terms_english` | `false` | ja, ko, zh-CN에만 해당: 음역 대신 영어 git 단어(stage, unstage, staged, unstaged...)를 표시합니다. `ui.translate_git_terms`가 `true`인 동안에는 효과가 없습니다. **실시간.** |
| `ui.mouse_enabled` | `true` | `false`이면 마우스(및 텍스트 선택)를 터미널에 맡깁니다. **다시 시작.** |
| `ui.mouse_scroll_lines` | `3` | 휠 한 칸당 Log 행 수, 1~20. **다시 시작.** |
| `ui.kitty_keyboard` | `"auto"` | `auto`는 터미널에 kitty 키보드 프로토콜을 요청합니다(그러면 `Ctrl+,`, `Ctrl+Enter`, `Ctrl+Shift+N`이 도착함. Unix 전용이며 tmux는 응답하지 않음: [멀티플렉서](multiplexers.md#tmux) 참고). `off`는 요청하지 않습니다. **다시 시작.** |

**아바타**(기본적으로 꺼짐. 켜면 작성자 이메일의 SHA-256 해시를 Gravatar에 보내고 연결된
GitHub/GitLab 계정에도 질의합니다)

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.avatars` | `"off"` | `graph`(그림 그래프의 commit 원 안), `author`(작성자 열 안), `both`(둘 다: commit 원과 작성자 열), `off`. 예전 `ui.show_avatars`(`true`)는 `ui.avatars`가 없는 동안 `author`로 읽힙니다. |
| `ui.avatar_fallback` | `"identicon"` | `identicon`(로컬에서 생성) 또는 `initials`. 그림 프로토콜이 없는 터미널에서는 항상 이니셜 배지를 씁니다. |
| `ui.author_tooltip_avatar` | `false` | `true`이면 Log의 작성자 셀(및 그래프의 그림) 툴팁에서 이름과 이메일 옆에 작성자 아바타를 표시합니다. 터미널이 이미지를 그릴 수 없으면 대신 아바타 대체 이미지를 표시합니다. `ui.avatars`가 `off`인 동안에는 효과가 없습니다. |

**Diff와 편집기 표시**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.diff_layout` | `"inline"` | `inline` 또는 `split`(diff에서 `m`). |
| `ui.diff_hunks_only` | `true` | `false`이면 변경 사항이 제자리에 표시된 전체 파일을 보여 줍니다(`H`). |
| `ui.diff_whitespace_glyphs` | `false` | WS(`s`): diff와 파일 보기의 줄에서 공백을 `·`, 탭을 `→`, 줄 끝을 `¬`로 옅은 색으로 그립니다. 복사하면 언제나 실제 텍스트가 됩니다. |
| `ui.diff_ignore_whitespace` | `false` | 공백 무시(diff 막대의 `⋯` 메뉴, `Shift+S`): 삭제된 줄과 그것이 바뀐 추가된 줄이 공백을 빼면 같을 때 하나의 바뀌지 않은 줄로 보이고, 다른 변경이 없는 hunk는 사라집니다. 꺼져 있으면 공백만 바뀐 변경이 보입니다. |
| `ui.diff_word_wrap` | `false` | 긴 diff 줄을 줄 바꿈합니다(`w`. 설정 > Diff 및 편집기). |
| `ui.diff_intraline` | `true` | 변경된 줄에서 바뀐 단어를 더 진한 배경으로 칠합니다(팔레트 `Diff: 변경된 단어 강조 전환`. 설정 > Diff 및 편집기). |
| `ui.minimap` | `false` | diff와 편집기의 스크롤바 옆에 미니맵을 표시합니다(`M`). |
| `ui.text_cursor` | `"terminal"` | 포커스된 텍스트 필드의 캐럿이 표시되는 위치: `terminal`은 터미널 자체의 커서를 그 자리에 놓고(깜박이는 막대이므로 터미널의 커서 설정과 입력기의 후보 창이 따라가며, 키보드를 받는 필드가 없으면 숨겨지고 종료할 때 사용자의 커서 모양으로 복원됨), `drawn`은 GitPoulpi 자체의 캐럿 글리프를 그리고 터미널 커서는 숨깁니다. 즉시 적용. |
| `ui.color_depth` | `"auto"` | `auto`, `truecolor`, `256`, `16`: 그리는 데 쓸 색 수. `auto`는 Apple Terminal(256), Linux 콘솔(16), `COLORTERM`이 없는 `*-256color` 터미널(256)을 제외하면 truecolor입니다. 실시간. [테마](themes.md)를 참고하세요. |
| `ui.input_color` | `"theme"` | 텍스트 필드 배경: `theme`(테마 자체의 것), `gray`, `blue`, `slate`, `dark`, `custom`. |
| `ui.input_color_custom` | `"#2a2a2a"` | `custom` 색, `#rrggbb`. |
| `ui.composer_files` | `"expanded"` | AI commit 작성기가 각 제안의 파일을 `expanded` 또는 `collapsed` 상태로 엽니다. |
| `ui.blame_side` | `"right"` | Blame 보기에서 주석 열(아바타, 작성자, 경과 시간, 요약)이 놓이는 쪽: `right`(기본값) 또는 `left`. |
| `ui.blame_width` | `46` | Blame 주석 열의 너비(셀 단위, 24에서 90). 경계를 드래그하거나 보기에서 `<` / `>`를 누르세요. 새 너비는 여기에 저장됩니다. |
| `ui.pr_terminology` | `"auto"` | `auto`(GitHub에서는 pull request, GitLab에서는 merge request), `pull_request`, `merge_request`. |
| `ui.hide_finished_pr_chip` | `true` | 체크아웃한 브랜치의 최신 pull request 또는 merge request가 닫히거나 병합되면 도구 모음의 해당 칩을 숨기고, 대신 흐리게 표시된 "+ PR" 칩(새로 만들기)이 브랜치에 요청이 없는 것처럼 표시됩니다. `false`: 칩은 상태와 관계없이 항상 최신 요청을 보여 줍니다. |

diff 안에서 바꾼 전환 설정은 즉시 여기에 저장되며 이후 열리는 모든 diff에 사용됩니다.

**날짜**: `ui.date_format`(`"YYYY-MM-DD"`, Blame / 파일 기록 날짜 열), `ui.date_time_format`
(`"YYYY-MM-DD HH:mm"`, Log의 날짜 열), `ui.date_verbose_format`(`"D MMMM YYYY HH:mm"`,
commit 상세, 날짜 툴팁, *복사 > 날짜*). 토큰: `YYYY` `YY` `MMMM` `MMM` `MM` `M` `DD` `D`
`dddd` `ddd`(요일, 전체 / 약어) `HH` `mm` `ss`. 그 외는 그대로 복사됩니다. 월과 요일 이름은
`ui.language`를 따르며, 일 번호 뒤에 쓰는 월은 해당 언어에 속격형이 있으면 속격형입니다
(러시아어, 우크라이나어, 폴란드어, 체코어). `D MMMM YYYY` 형식은 일본어, 중국어, 한국어에서
연도가 앞에 오도록 기록됩니다(`2024年3月5日`). `ui.date_locale`(`"system"`이 기본값, 또는
`"english"`)은 언어와 관계없이 이름을 영어로 유지합니다.

**에이전트, 터미널, 탭 폴더**

| 키 | 기본값 | 값과 효과 |
|---|---|---|
| `ui.allow_agent_view_control` | `true` | 창이 에이전트의 `ui show` / `ui propose`를 아예 받아들입니다(설정 > 에이전트 및 MCP > *AI 에이전트의 화면 제어 허용*). 끄면 어떤 에이전트도 닿지 못합니다. [MCP와 에이전트](mcp-and-agents.md#사용자에게-보여-주기)를 참고하세요. |
| `ui.launch` | `"off"` | 열린 창이 없을 때 에이전트가 GitPoulpi 창을 열 수 있는지 여부: `off`, 프리셋(`kitty`, `foot`, `alacritty`, `wezterm`, `wezterm-tab`, `ghostty`, `gnome-terminal`, `xdg-terminal-exec`, `windows-terminal`, `windows-terminal-tab`, `tmux`, `zellij`, `cmux`) 또는 `custom`. |
| `ui.launch_command` | `""` | `custom` 템플릿: `{repo}`, `{session}`, `{gitpoulpi}`. 인수로 분할되며 셸은 사용되지 않습니다. |
| `ui.tab_dir_follow` | `"buttons"` | `buttons`(탭 표시줄이 *종료 후 cd*를 제공) 또는 `auto`(종료할 때마다 셸의 폴더가 바뀌고, 새 탭은 기본 *열기 위치* 항목을 실행). [활성 탭의 폴더 따라가기](following-the-tab-folder.md)를 참고하세요. |
| `ui.launch_terminal` | `"auto"` | 데스크톱 바로 가기(설정 > 런처)와 Windows의 다시 열기가 GitPoulpi를 시작하는 터미널입니다. `auto`는 설치된 것 중에서 고릅니다(Windows: Windows Terminal, 없으면 WezTerm, Alacritty, 일반 콘솔. Linux: `xdg-terminal-exec`, 없으면 처음 찾은 터미널. macOS: iTerm2, Ghostty, WezTerm, kitty가 설치되어 있으면 그것, 없으면 Terminal). `default`는 OS 자체의 기본값이며, `windows-terminal`, `wezterm`, `alacritty`, `console`, `kitty`, `foot`, `ghostty`, `gnome-terminal`, `konsole`, `iterm`, `apple-terminal` 같은 터미널 ID를 지정할 수도 있습니다. |
| `ui.relaunch_in_terminal` | `true` | Windows 전용: exe가 더블 클릭으로 자체 콘솔에서 시작되면 GitPoulpi가 `ui.launch_terminal`에서 다시 열리고 종료합니다. exe를 직접 실행하는 터미널(`wezterm-gui start -- gitpoulpi.exe`, `wt.exe gitpoulpi.exe`, Rio, Tabby, Alacritty `-e`)도 자체 콘솔이지만 고전적인 콘솔 창이 아니므로 다시 시작되지 않습니다. 끄면 그 콘솔에 그대로 있습니다. |
| `ui.reuse_window` | `true` | GitPoulpi 바로 가기(`gitpoulpi launch`)를 클릭하면 새로 시작하지 않고 이미 열려 있는 GitPoulpi의 창을 보여 줍니다. 끄면 클릭할 때마다 새 창을 시작합니다. |

### 이미지

| 키 | 기본값 | 의미 |
|---|---|---|
| `ui.image_view` | `true` | 이미지(PNG, JPEG, GIF, WebP, BMP, ...)인 바이너리 파일을 Diff 보기와 파일 보기에서 그림으로 표시합니다. 끄면 일반 바이너리 안내가 표시됩니다. |
| `ui.image_view_max_mib` | `32` | 이보다 큰 이미지(MiB)는 디코딩하지 않으며 대신 정보 카드가 표시됩니다. |
| `ui.image_view_max_unit` | `"auto"` | 설정이 한도를 표시하는 단위: `mib`, `gib`(1024 MiB), `auto`. 표시 전용이며 한도는 항상 `image_view_max_mib` MiB(1에서 1024)입니다. |
| `ui.image_view_text_fallback` | `"halfblock"` | 이미지 프로토콜이 없는 터미널에서: `halfblock`(색이 있는 반블록 문자) 또는 `card`(정보 카드만). |
| `ui.image_view_pixelated_from` | `"2x"` | 확대할 때 부드럽게 처리하는 대신 정사각형 픽셀을 보여 주기 시작하는 배율: `1x`, `2x`, `never`. |
| `ui.image_view_sync` | `true` | 이전과 이후 창이 하나의 확대/축소와 스크롤 위치를 공유합니다. |

**아직 사용하지 않음**(허용되고 저장되지만 아무것도 읽지 않음):
`ui.graph_colorization`(설정에서 제거됨. 로드할 때는 여전히
허용됨), `ui.date_word_format`(설정에서 제거됨. 로드할 때는 여전히 허용됨). 예전 `ui.diff_view_mode`는
`diff_layout` / `diff_hunks_only`로 한 번 읽힙니다.
예전 `ui.diff_show_whitespace`("공백만 바뀐 변경을 표시"라는 뜻)는 값이
`false`이고 파일이 `diff_ignore_whitespace`를 직접 정하지 않았을 때
`diff_ignore_whitespace = true`로 읽힙니다. 기호를 켜지 않으며 다시 쓰이지도
않습니다. 그 환경 변수 `GITPOULPI_UI_DIFF_SHOW_WHITESPACE`도 같은 방식으로
읽힙니다.

## `[merge]`

파일: `tui.toml`.

merge 충돌 편집기([merge 충돌 해결](merge-conflicts.md))입니다. 설정 > Diff 및 편집기에 표시됩니다.

| 키 | 기본값 | 의미 |
|---|---|---|
| `merge.side_by_side_min_width` | `100` | A와 B를 나란히 표시하기 시작하는 편집기 영역의 너비(열 단위). 긴 줄은 옆으로 스크롤됩니다(Shift+휠, Shift+화살표). 더 좁으면 탭 뒤에 한 번에 한쪽만 표시합니다. `40`이 최솟값이며 `0`은 항상 나란히 표시를 뜻합니다(40열 미만에서의 안내는 유지됨). 편집기는 열려 있는 동안 Refs와 Status 패널을 숨기므로 영역은 보통 창 전체입니다. |

## `[keybindings]`

파일: `tui.toml`.

TUI의 단축키를 다시 할당합니다. 설정 > 키보드 및 마우스에서 편집합니다.

```toml
[keybindings.global]
git_prefix = "Ctrl+B"            # default Ctrl+G
nav_prefix = "Alt+n"             # default Ctrl+N
settings   = ["Ctrl+,", "F2"]    # a list = alternatives
tab_menu   = []                  # unbound

[keybindings.git_prefix]         # the key pressed after the git prefix
stage_file = "z"
```

`[keybindings.<context>] <action> = "<chord>"`. 값은 그 동작의 기본값을 대체하며, 줄을
제거하면 기본값이 복원됩니다. 키 조합: `Ctrl+Shift+N`, `Alt+n`, `F2`, `PageDown`, `Space`,
`,`, `P`(= `Shift+p`). 잘못된 항목은 아무것도 막지 않습니다. TUI가 이를 무시하고 기본값을
유지하며 상태 표시줄에 알려 줍니다. 컨텍스트, 동작 ID, 기본값, 충돌 규칙은
[키보드 단축키](keybindings.md)에 있습니다.
`[keybindings.sequence]`는 [`[[sequences]]`](config-toml.md#sequences)를 ID로 바인딩합니다.
