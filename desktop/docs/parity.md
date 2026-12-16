# Parity with the terminal UI

Generated from the shared registry (`gitpoulpi_app::registry::parity_rows`, every feature on) and
`desktop/parity/status.toml`. Do not edit by hand: run
`UPDATE_PARITY=1 cargo test -p gitpoulpi-desktop parity` from `desktop/` to rewrite it.
The branch merges when `parity_is_complete` passes (see `desktop/parity/README.md`).

**990 rows: 973 done, 17 terminal only, 0 to do.**

| Kind | Rows | Done | Terminal only | To do |
|---|---:|---:|---:|---:|
| action | 378 | 372 | 6 | 0 |
| palette command | 597 | 596 | 1 | 0 |
| family | 15 | 5 | 10 | 0 |

A palette command that is the only twin of a key action shares that action's row.

| Id | Context | Label | Default keys | Status |
|---|---|---|---|---|
| `global.git_prefix` | global | Git Actions Prefix | Ctrl+G | done |
| `global.nav_prefix` | global | Navigation Prefix | Ctrl+N | done |
| `global.palette` | global | Command Palette | Ctrl+P | done |
| `global.settings` | global | Settings | Ctrl+, / Ctrl+N , | done |
| `global.home` | global | Home (Repository Management) | Ctrl+O | done |
| `global.clone` | global | Clone Repository | Ctrl+Shift+N | done |
| `global.new_tab` | global | New Tab | Alt+T | done |
| `global.workspace_switch` | global | Switch Workspace | Alt+W | done |
| `global.radar` | global | Open Radar | Alt+R | done |
| `global.workspaces` | global | Open Workspaces | Alt+Shift+W | done |
| `global.tab_menu` | global | Tab Menu | Ctrl+T | done |
| `global.tab_open_in_popup` | global | Open In (list) | Alt+O | done |
| `global.tab_open_in_default` | global | Open in Default | Ctrl+Alt+O | done |
| `global.close_tab` | global | Close Tab | Ctrl+W | done |
| `global.next_tab` | global | Next Tab | Ctrl+PageDown / Ctrl+Tab | done |
| `global.prev_tab` | global | Previous Tab | Ctrl+PageUp / Ctrl+Shift+Tab | done |
| `global.help` | global | Help | ? | done |
| `global.quit` | global | Quit | q | done |
| `global.refresh` | global | Refresh | r | done |
| `global.refresh_all` | global | Refresh (fetch, pull requests, issues) | F5 | done |
| `global.find_in_log` | global | Search the Commit Graph | f | done |
| `global.workspace_search` | global | Search the Workspace | Ctrl+Alt+F | done |
| `global.select_tab` | global | Select Tab | t / Ctrl+N Tab | done |
| `global.undo` | global | Undo the Last Operation | Ctrl+Z | done |
| `global.redo` | global | Redo the Undone Operation | Ctrl+Y / Ctrl+Shift+Z | done |
| `global.undo_history` | global | Open the Undo History | Alt+Z | done |
| `global.commit_column` | global | Show or Hide the Commit Column | Alt+C | done |
| `global.undo_offer` | global | Restore the Branch to Where the Blocked Action Left It | Alt+Shift+Z | done |
| `global.context_menu` | global | Context Menu | . / Menu / Shift+F10 | done |
| `git_prefix.compose_commit` | git_prefix | Compose Commit Message | c / Ctrl+G c | done |
| `git_prefix.commit_now` | git_prefix | Commit Staged Changes Now | Enter / Ctrl+G Enter | done |
| `git_prefix.ai_compose` | git_prefix | AI: Split Changes into Commits | Shift+C / Ctrl+G C | done |
| `git_prefix.ai_explain` | git_prefix | AI: Explain Changes | w | done |
| `git_prefix.stash_message` | git_prefix | Stash with Message | m / Ctrl+G m | done |
| `git_prefix.ai_commit_message` | git_prefix | AI: Write Commit Message | i / Ctrl+G i | done |
| `git_prefix.stage_all` | git_prefix | Stage All Changes | a / Ctrl+G a | done |
| `git_prefix.discard_all` | git_prefix | Discard All Changes | x / Ctrl+G x | done |
| `git_prefix.stage_file` | git_prefix | Stage Selected File | s / Ctrl+G s | done |
| `git_prefix.unstage_file` | git_prefix | Unstage Selected File | u / Ctrl+G u | done |
| `git_prefix.pull` | git_prefix | Pull | p / Ctrl+G p | done |
| `git_prefix.pull_all_branches` | git_prefix | Pull All Branches | Ctrl+P / Ctrl+G Ctrl+P | done |
| `git_prefix.push` | git_prefix | Push | Shift+P / Ctrl+G P | done |
| `git_prefix.open_linked_pr` | git_prefix | Open Linked Pull Request | g / Ctrl+G g | done |
| `git_prefix.push_tags` | git_prefix | Push All Tags | Shift+U / Ctrl+G U | done |
| `git_prefix.fetch_all` | git_prefix | Fetch All Remotes | f / Ctrl+G f | done |
| `git_prefix.new_tag` | git_prefix | New Tag | t / Ctrl+G t | done |
| `git_prefix.new_branch` | git_prefix | New Branch | b / Ctrl+G b | done |
| `git_prefix.stash_push` | git_prefix | Stash Changes | Shift+T / Ctrl+G T | done |
| `git_prefix.cherry_pick` | git_prefix | Cherry-Pick Selected Commit | y / Ctrl+G y | done |
| `git_prefix.revert` | git_prefix | Revert Selected Commit | v / Ctrl+G v | done |
| `git_prefix.edit_message` | git_prefix | Edit Commit Message | e / Ctrl+G e | done |
| `git_prefix.amend` | git_prefix | Amend Selected Commit | Shift+E / Ctrl+G E | done |
| `git_prefix.edit_author` | git_prefix | Amend Selected Commit Author | Shift+A / Ctrl+G A | done |
| `git_prefix.reset_mixed` | git_prefix | Reset (Mixed) to Selected Commit | Shift+R / Ctrl+G R | done |
| `git_prefix.rebase_onto` | git_prefix | Rebase onto Selected Branch | r / Ctrl+G r | done |
| `git_prefix.stash_pop` | git_prefix | Pop Stash | o / Ctrl+G o | done |
| `git_prefix.delete_ref` | git_prefix | Delete Selected Ref or Drop Stash | d / Ctrl+G d | done |
| `git_prefix.lfs_menu` | git_prefix | Open the LFS Menu | l | done |
| `git_prefix.flow_menu` | git_prefix | Open the Flow Menu | Shift+W | done |
| `git_prefix.lfs_fetch_all` | git_prefix | LFS: Fetch All Objects | Shift+F | done |
| `git_prefix.lfs_checkout` | git_prefix | LFS: Check Out All Files | Shift+K | done |
| `git_prefix.lfs_pull` | git_prefix | LFS: Pull Objects | Shift+L | done |
| `git_prefix.lfs_push_all` | git_prefix | LFS: Push All Objects | Shift+J | done |
| `git_prefix.lfs_prune` | git_prefix | LFS: Prune Local Objects | Shift+V | done |
| `git_prefix.rewrite_workbench` | git_prefix | Open the History Rewrite Workbench | Shift+H | done |
| `nav_prefix.collapse_refs` | nav_prefix | Collapse or Restore Refs Pane | Shift+H / Ctrl+N H | done |
| `nav_prefix.collapse_status` | nav_prefix | Collapse or Restore Status Pane | Shift+L / Ctrl+N L | done |
| `nav_prefix.settings` | nav_prefix | Open Settings | , | done |
| `nav_prefix.about` | nav_prefix | Open About | a | done |
| `nav_prefix.activity_log` | nav_prefix | Open the Activity Log | Shift+A | done |
| `nav_prefix.global_log` | nav_prefix | Open the global Activity Log | Shift+G | done |
| `nav_prefix.jobs` | nav_prefix | Show the Background Jobs | Shift+J | done |
| `nav_prefix.updates` | nav_prefix | Show the Update Panel | u | done |
| `nav_prefix.help` | nav_prefix | Toggle Help | ? | done |
| `nav_prefix.select_tab` | nav_prefix | Select Tab | Tab | done |
| `nav_prefix.change_theme` | nav_prefix | Change Theme | t | done |
| `nav_prefix.change_language` | nav_prefix | Change Language | l | done |
| `nav_prefix.change_graph_color_theme` | nav_prefix | Change Graph Color Theme | Shift+T | done |
| `nav_prefix.toggle_graph_row_tints` | nav_prefix | Toggle Graph Row Tints | Shift+Y | done |
| `nav_prefix.grow_section` | nav_prefix | Grow Refs Section | + / = / Ctrl+N + | done |
| `nav_prefix.shrink_section` | nav_prefix | Shrink Refs Section | - / Ctrl+N - | done |
| `nav_prefix.move_section_up` | nav_prefix | Move Refs Section Up | Shift+Up / Ctrl+N Shift+Up | done |
| `nav_prefix.move_section_down` | nav_prefix | Move Refs Section Down | Shift+Down / Ctrl+N Shift+Down | done |
| `nav_prefix.grow_message` | nav_prefix | Grow Commit Message Block | ] / Ctrl+N ] | done |
| `nav_prefix.shrink_message` | nav_prefix | Shrink Commit Message Block | [ / Ctrl+N [ | done |
| `nav_prefix.refs_wider` | nav_prefix | Widen Refs Pane | Right / Ctrl+N Right | done |
| `nav_prefix.refs_narrower` | nav_prefix | Narrow Refs Pane | Left / Ctrl+N Left | done |
| `nav_prefix.status_wider` | nav_prefix | Widen Status Pane | Shift+Left / Ctrl+N Shift+Left | done |
| `nav_prefix.status_narrower` | nav_prefix | Narrow Status Pane | Shift+Right / Ctrl+N Shift+Right | done |
| `nav_prefix.agent_show` | nav_prefix | Agent: Show the Pending View | Enter / Ctrl+N Enter | done |
| `nav_prefix.agent_back` | nav_prefix | Agent: Back (or Dismiss the Pending View) | Backspace | done |
| `nav_prefix.arrange_dialog` | nav_prefix | Arrange the open dialog (move, resize) | m / Ctrl+N m | done |
| `sequence.cancel` | sequence | Sequence: Cancel |  | done |
| `sequence.continue` | sequence | Sequence: Continue |  | done |
| `refs.filter` | refs | Filter Refs by Name | / | done |
| `refs.solo` | refs | Solo the Selection | o | done |
| `refs.clear_solo` | refs | Stop Soloing | Shift+O | done |
| `refs.toggle_hierarchy` | refs | Toggle Branch Hierarchy View | y | done |
| `refs.show_all` | refs | Show All Hidden Refs | Shift+H | done |
| `refs.reveal` | refs | Reveal in Graph | g | done |
| `refs.mark_drop` | refs | Mark as Drop Source | m | done |
| `refs.drop_marked` | refs | Drop the Marked Ref Here | Shift+M | done |
| `refs.expand_all` | refs | Expand All Folders | = | done |
| `refs.collapse_all` | refs | Collapse All Folders | - | done |
| `refs.expand_below` | refs | Expand the Folder and Its Subfolders | * / Shift+Right | done |
| `refs.collapse_below` | refs | Collapse the Folder and Its Subfolders | _ / Shift+Left | done |
| `refs.scroll_left` | refs | Scroll the Pane Left | Alt+Left | done |
| `refs.scroll_right` | refs | Scroll the Pane Right | Alt+Right | done |
| `log.toggle_file_mode` | log | Files: Path or Tree | m | done |
| `log.lfs_only` | log | Files: LFS Only | o | done |
| `log.view_all_files` | log | Files: View All Files | a | done |
| `log.compare_selection` | log | Compare the Selected Rows | v | done |
| `log.compare_swap` | log | Swap the Comparison Ends | x | done |
| `log.compare_next` | log | Go to the Next Compared Row | n | done |
| `log.filter_author` | log | Filter the Log by Author | Shift+A | done |
| `log.pick_column` | log | Pick a Column to Move or Size | Shift+C | done |
| `log.scroll_left` | log | Scroll the Columns Left | Shift+Left | done |
| `log.scroll_right` | log | Scroll the Columns Right | Shift+Right | done |
| `log.details_scroll_left` | log | Scroll the Pane Left | Alt+Left | terminal only: The terminal scrolls panes sideways; the desktop truncates text and resizes panes instead. |
| `log.details_scroll_right` | log | Scroll the Pane Right | Alt+Right | terminal only: The terminal scrolls panes sideways; the desktop truncates text and resizes panes instead. |
| `log.copy_mermaid` | log | Copy Commits as a Mermaid gitGraph | Shift+Y | done |
| `log_columns.next` | log_columns | Pick the Next Column | Tab | done |
| `log_columns.prev` | log_columns | Pick the Previous Column | Shift+BackTab | done |
| `log_columns.move_left` | log_columns | Move the Column Left | < | done |
| `log_columns.move_right` | log_columns | Move the Column Right | > | done |
| `log_columns.wider` | log_columns | Widen the Column | ] | done |
| `log_columns.narrower` | log_columns | Narrow the Column | [ | done |
| `log_columns.reset_width` | log_columns | Reset the Column Widths | 0 | done |
| `log_columns.fit` | log_columns | Fit the Column to Its Content | = | done |
| `log_columns.fit_all` | log_columns | Fit All Columns to Content | + | done |
| `log_columns.layout` | log_columns | Scroll Sideways or Fit the Pane | s | done |
| `log_files.collapse_all` | log_files | Collapse or Expand All Folders | z | done |
| `log_files.filter` | log_files | Filter the Changed Files | / | done |
| `log_files.expand_all` | log_files | Expand All Folders | = | done |
| `log_files.collapse_all_folders` | log_files | Collapse All Folders | - | done |
| `log_files.expand_below` | log_files | Expand the Folder and Its Subfolders | * / Shift+Right | done |
| `log_files.collapse_below` | log_files | Collapse the Folder and Its Subfolders | _ / Shift+Left | done |
| `log_files.scroll_left` | log_files | Scroll the Pane Left | Alt+Left | terminal only: The terminal scrolls panes sideways; the desktop truncates text and resizes panes instead. |
| `log_files.scroll_right` | log_files | Scroll the Pane Right | Alt+Right | terminal only: The terminal scrolls panes sideways; the desktop truncates text and resizes panes instead. |
| `status.compose` | status | Focus the Commit Message | c | done |
| `status.toggle_file_mode` | status | Files: Path or Tree | m | done |
| `status.lfs_only` | status | Files: LFS Only | o | done |
| `status.view_all_files` | status | Files: View All Files | a | done |
| `status.amend` | status | Toggle Amend | Shift+A | done |
| `status.skip_hooks` | status | Toggle Skip Hooks | Shift+H | done |
| `status.collapse_all` | status | Collapse or Expand All Folders | z | done |
| `status.stage_toggle` | status | Stage or Unstage the Selected Row | Ctrl+Space | done |
| `status.open_diff` | status | Open the Selected File's Diff | d | done |
| `status.expand_all` | status | Expand All Folders | = | done |
| `status.collapse_all_folders` | status | Collapse All Folders | - | done |
| `status.expand_below` | status | Expand the Folder and Its Subfolders | * / Shift+Right | done |
| `status.collapse_below` | status | Collapse the Folder and Its Subfolders | _ / Shift+Left | done |
| `status.scroll_left` | status | Scroll the Pane Left | Alt+Left | terminal only: The terminal scrolls panes sideways; desktop panes ellipsize and resize instead. |
| `status.scroll_right` | status | Scroll the Pane Right | Alt+Right | terminal only: The terminal scrolls panes sideways; desktop panes ellipsize and resize instead. |
| `home.favorite` | home | Star or Unstar the Repository | f / * | done |
| `home.close_repo` | home | Close, Remove or Unstar the Row | x / Delete | done |
| `home.copy_path` | home | Copy the Repository Path | y | done |
| `home.open_in` | home | Open the Repository in the Default Tool | o | done |
| `home.browse` | home | Browse for a Repository | b | done |
| `home.clone` | home | Clone a Repository | c | done |
| `home.init` | home | Initialize a Repository | i | done |
| `home.collapse_all` | home | Collapse All Sections | - | done |
| `home.expand_all` | home | Expand All Sections | + / = | done |
| `home.search` | home | Search the Repositories | / | done |
| `home.workspace_new` | home | New Workspace | n | done |
| `home.workspace_edit` | home | Edit the Workspace | e | done |
| `home.workspace_from_tabs` | home | New Workspace from the Open Tabs | a | done |
| `home.workspace_fetch` | home | Fetch All in the Workspace | Shift+F | done |
| `home.workspace_pull` | home | Pull All in the Workspace | Shift+P | done |
| `home.workspace_clone_missing` | home | Clone the Missing Repositories | m | done |
| `home.workspace_locate` | home | Locate the Missing Repository | l | done |
| `refs.hosting_filter` | refs | Pull Requests / Issues: Choose the Filter | v | done |
| `refs.hosting_edit` | refs | Pull Request: Edit on the Host | e | done |
| `refs.new_pull_request` | refs | Pull Requests: Create One | n | done |
| `refs.add_remote` | refs | Remotes: Add a Remote | + | done |
| `refs.remotes` | refs | Branch: Edit its Remotes | u | done |
| `diff.close` | diff | Close the Diff | q | done |
| `diff.edit` | diff | Edit in Working Directory | e | done |
| `diff.lfs_raw` | diff | LFS: Card or Raw Pointer | r | done |
| `diff.copy` | diff | Copy the Selection or Line | y / Ctrl+C | done |
| `diff.stage_hunk` | diff | Stage or Unstage the Hunk | Space | done |
| `diff.stage_lines` | diff | Stage or Unstage the Selected Lines | Enter | done |
| `diff.discard_hunk` | diff | Discard the Hunk | x | done |
| `diff.discard_lines` | diff | Discard the Selected Lines | Shift+X | done |
| `diff.select_lines` | diff | Start or Drop a Line Selection | v | done |
| `diff.next_hunk` | diff | Next Hunk | n | done |
| `diff.prev_hunk` | diff | Previous Hunk | p | done |
| `diff.toggle_layout` | diff | Layout: Unified or Side by Side | m | done |
| `diff.toggle_hunks_only` | diff | Hunks Only or Whole File | Shift+H | done |
| `diff.toggle_minimap` | diff | Toggle the Minimap | Shift+M | done |
| `diff.choose_encoding` | diff | Choose the Encoding | Shift+C | done |
| `diff.toggle_wrap` | diff | Toggle Word Wrap | w | done |
| `diff.toggle_whitespace` | diff | Show or Hide Whitespace | s | done |
| `diff.toggle_ignore_whitespace` | diff | Ignore Whitespace Changes | Shift+S | done |
| `diff.merge_editor` | diff | Open the Merge Editor (Conflicted File) | Shift+E | done |
| `file_insight.close` | file_insight | Close the File View | q | done |
| `file_insight.edit` | file_insight | Edit in Working Directory | e | done |
| `file_insight.copy` | file_insight | Copy the Selection or Row | y / Ctrl+C | done |
| `file_insight.last_row` | file_insight | Jump to the Last Row | Shift+G | done |
| `file_insight.open_commit` | file_insight | Go to the Row's Commit | Enter | done |
| `history.show_in_log` | history | Show in the Log | Enter | done |
| `history.copy_sha` | history | Copy the commit SHA | y | done |
| `history.copy_summary` | history | Copy the Summary | Shift+Y | done |
| `history.show_diff` | history | Show the diff of This commit | d / Alt+1 | done |
| `history.open_file` | history | Open the File at This commit | o / Alt+2 | done |
| `history.blame` | history | Blame at This commit | b / Alt+3 | done |
| `history.compare_working_tree` | history | Compare with the Working Tree | c | done |
| `history.restore` | history | Restore This Version | Shift+R | done |
| `history.range_up` | history | Extend the Selection Up | Shift+Up | done |
| `history.range_down` | history | Extend the Selection Down | Shift+Down | done |
| `history.switch_focus` | history | Switch Between the List and the Diff | Tab | done |
| `history.widen_list` | history | Widen the List | Alt+Right | done |
| `history.narrow_list` | history | Narrow the List | Alt+Left | done |
| `history.reset_split` | history | Reset the List Width | Alt+0 | done |
| `commit_column.scroll_left` | commit_column | Scroll the Column Left | Shift+Left | done |
| `commit_column.scroll_right` | commit_column | Scroll the Column Right | Shift+Right | done |
| `commit_column.next_part` | commit_column | Size the Next Part | Tab | done |
| `commit_column.move_left` | commit_column | Move the Part Left | < | done |
| `commit_column.move_right` | commit_column | Move the Part Right | > | done |
| `commit_column.wider_part` | commit_column | Widen the Part | ] | done |
| `commit_column.narrower_part` | commit_column | Narrow the Part | [ | done |
| `commit_column.reset_widths` | commit_column | Reset the Part Widths | 0 | done |
| `commit_column.fit` | commit_column | Fit the Part to Its Content | = | done |
| `commit_column.fit_all` | commit_column | Fit All Parts to Content | + | done |
| `file_insight.blame_card` | file_insight | Blame: Show or Hide the Detail Card | i | done |
| `file_insight.blame_next` | file_insight | Blame: Next Hunk | n | done |
| `file_insight.blame_prev` | file_insight | Blame: Previous Hunk | p | done |
| `file_insight.blame_next_same` | file_insight | Blame: Next Hunk of the Same Commit | Shift+N | done |
| `file_insight.blame_prev_same` | file_insight | Blame: Previous Hunk of the Same Commit | Shift+P | done |
| `file_insight.blame_goto` | file_insight | Blame: Go to Line | g | done |
| `file_insight.blame_copy_sha` | file_insight | Blame: Copy Commit SHA | Shift+Y | done |
| `file_insight.blame_diff` | file_insight | Blame: Show the Commit's Diff for This File | d | done |
| `file_insight.blame_parent` | file_insight | Blame: Blame at the Commit's Parent | b | done |
| `file_insight.blame_history` | file_insight | Blame: Open File History | Shift+H | done |
| `file_insight.blame_wider` | file_insight | Blame: Widen the Annotation Column | > | done |
| `file_insight.blame_narrower` | file_insight | Blame: Narrow the Annotation Column | < | done |
| `image.zoom_in` | image | Zoom the Image In | + / = | done |
| `image.zoom_out` | image | Zoom the Image Out | - | done |
| `image.fit` | image | Fit the Image to the View | 0 | done |
| `image.actual_size` | image | Show the Image at Actual Size | 1 | done |
| `image.flip_side` | image | Show the Other Side (Before / After) | Tab | done |
| `image.widen_before` | image | Widen the Before Pane | Alt+Right | done |
| `image.widen_after` | image | Widen the After Pane | Alt+Left | done |
| `image.reset_split` | image | Reset the Before / After Split | Alt+0 | done |
| `image.edit_in` | image | Open With... | Shift+O | done |
| `image.edit_default` | image | Open in the Default App | o | done |
| `editor.save` | editor | Save | Ctrl+S | done |
| `editor.undo` | editor | Undo | Ctrl+Z | done |
| `editor.redo` | editor | Redo | Ctrl+Y / Ctrl+Shift+Z | done |
| `editor.find` | editor | Find | Ctrl+F | done |
| `editor.find_next` | editor | Find Next (Shift: Previous) | F3 | done |
| `editor.paste` | editor | Paste | Ctrl+V | done |
| `editor.toggle_minimap` | editor | Toggle the Minimap | Alt+M | done |
| `editor_prompt.save` | editor_prompt | Unsaved Changes: Save and Close | s / Shift+S | done |
| `editor_prompt.discard` | editor_prompt | Unsaved Changes: Discard and Close | d / Shift+D | done |
| `editor_prompt.cancel` | editor_prompt | Unsaved Changes: Keep Editing | c / Shift+C | done |
| `merge.next_conflict` | merge | Next Conflict | F7 / Alt+Down | done |
| `merge.prev_conflict` | merge | Previous Conflict | Shift+F7 / Alt+Up | done |
| `merge.next_file` | merge | Next Conflicted File | Alt+PageDown | done |
| `merge.prev_file` | merge | Previous Conflicted File | Alt+PageUp | done |
| `merge.next_pane` | merge | Focus the Next Pane | F6 | done |
| `merge.prev_pane` | merge | Focus the Previous Pane | Shift+F6 | done |
| `merge.toggle_panes` | merge | Show or Hide the Side Panels (Refs and Status) | F9 | done |
| `merge.toggle_base` | merge | Show or Hide the Base Pane | Alt+D | done |
| `merge.toggle_full_file` | merge | Toggle Full File Diff | Alt+F | done |
| `merge.undo` | merge | Undo (Picks and Typing) | Ctrl+Z | done |
| `merge.redo` | merge | Redo (Picks and Typing) | Ctrl+Y / Ctrl+Shift+Z | done |
| `merge.widen_current` | merge | Widen the Current (A) Pane | Alt+Right | done |
| `merge.widen_incoming` | merge | Widen the Incoming (B) Pane | Alt+Left | done |
| `merge.reset_panes` | merge | Reset the Pane Sizes | Alt+0 | done |
| `merge.save` | merge | Save without Marking Resolved | Alt+S | done |
| `merge.save_resolve` | merge | Save and Mark Resolved | Ctrl+S | done |
| `merge.ai_suggest` | merge | ✦ Suggest a Resolution (AI) | Alt+I | done |
| `merge.unpick` | merge | Unpick This Conflict (Back to Unresolved) | Alt+U | done |
| `merge.reset_all` | merge | Reset the Whole File to the Original Conflicts | Alt+R | done |
| `merge.focus_a` | merge | Focus the Current (A) Pane | Alt+1 | done |
| `merge.focus_b` | merge | Focus the Incoming (B) Pane | Alt+2 | done |
| `merge.focus_output` | merge | Focus the Output Pane | Alt+3 | done |
| `merge.focus_base` | merge | Focus the Base Pane | Alt+4 | done |
| `merge_sides.toggle_line` | merge_sides | Pick or Drop the Line | Space | done |
| `merge_sides.toggle_chunk` | merge_sides | Pick or Drop the Whole Chunk | Enter | done |
| `merge_sides.take_a` | merge_sides | Take Current (A) Only | a | done |
| `merge_sides.take_b` | merge_sides | Take Incoming (B) Only | b | done |
| `merge_sides.take_both` | merge_sides | Take Both, A Then B | c | done |
| `merge_sides.take_both_reversed` | merge_sides | Take Both, B Then A | Shift+C | done |
| `merge_sides.clear` | merge_sides | Take Nothing for This Conflict | x | done |
| `merge_sides.unpick` | merge_sides | Unpick This Conflict (Back to Unresolved) | u | done |
| `merge_sides.reset_all` | merge_sides | Reset the Whole File to the Original Conflicts | Shift+U | done |
| `merge_sides.swap_order` | merge_sides | Swap the Order of the Two Sides | s | done |
| `merge_sides.next_conflict` | merge_sides | Next Conflict | n | done |
| `merge_sides.prev_conflict` | merge_sides | Previous Conflict | Shift+N | done |
| `merge_sides.take_all_a` | merge_sides | Take All Current (A) | Shift+A | done |
| `merge_sides.take_all_b` | merge_sides | Take All Incoming (B) | Shift+B | done |
| `merge_sides.toggle_base` | merge_sides | Show or Hide the Base Pane | d | done |
| `merge_sides.scroll_left` | merge_sides | Scroll the Panes Left | Shift+Left / Shift+H | done |
| `merge_sides.scroll_right` | merge_sides | Scroll the Panes Right | Shift+Right / Shift+L | done |
| `merge_sides.toggle_full_file` | merge_sides | Toggle Full File Diff | f | done |
| `merge_sides.cycle_height` | merge_sides | Cycle the Output Height | z | done |
| `merge_card.take_a` | merge_card | Keep A (Current) as Is | a | done |
| `merge_card.take_b` | merge_card | Take B (Incoming) as Is | b | done |
| `merge_card.take_base` | merge_card | Take the Base (Common Ancestor) | o | done |
| `merge_card.keep` | merge_card | Keep the File That Is Left | k | done |
| `merge_card.delete` | merge_card | Accept the Deletion | Shift+D | done |
| `merge_card.external_tool` | merge_card | Open in the External Merge Tool | m | done |
| `rebase.pick` | rebase | Pick | p | done |
| `rebase.reword` | rebase | Reword | r | done |
| `rebase.squash` | rebase | Squash | s | done |
| `rebase.fixup` | rebase | Fixup | f | done |
| `rebase.drop` | rebase | Drop | d | done |
| `rebase.edit` | rebase | Edit (Stop to Amend) | e | done |
| `rebase.autosquash` | rebase | Toggle Autosquash | a | done |
| `rebase.start` | rebase | Start the Plan | Ctrl+S / Ctrl+Enter | done |
| `rebase.reset` | rebase | Reset the Plan | Ctrl+R | done |
| `rebase.split` | rebase | Split the Row's Commit | t | done |
| `rebase.move_up` | rebase | Move the Row Up | Ctrl+Up / Alt+Up | done |
| `rebase.move_down` | rebase | Move the Row Down | Ctrl+Down / Alt+Down | done |
| `compose.apply` | compose | Create the Commits | Ctrl+S / Ctrl+Enter / Alt+Enter | done |
| `split.line_mode` | split | Toggle Line Selection | v | done |
| `split.move_up` | split | Move the Commit Up | Alt+Up / Shift+K | done |
| `split.move_down` | split | Move the Commit Down | Alt+Down / Shift+J | done |
| `split.reset` | split | Reset the Split | Shift+R | done |
| `rewrite.preview` | rewrite | Preview the Rewrite | F5 | done |
| `rewrite.apply` | rewrite | Apply the Rewrite | Ctrl+Enter / Ctrl+S | done |
| `rewrite.cancel` | rewrite | Cancel the Preview | Ctrl+X | done |
| `rewrite.add_rule` | rewrite | Add a Rule | a / Insert | done |
| `rewrite.toggle_rule` | rewrite | Switch the Rule On or Off | Space | done |
| `rewrite.move_up` | rewrite | Move the Rule Up | Alt+Up | done |
| `rewrite.move_down` | rewrite | Move the Rule Down | Alt+Down | done |
| `rewrite.delete_rule` | rewrite | Delete the Rule | d / Delete | done |
| `rewrite.restore_rule` | rewrite | Restore the Deleted Rule | Ctrl+Z | done |
| `rewrite.duplicate_rule` | rewrite | Duplicate the Rule | Ctrl+D | done |
| `rewrite.next_tab` | rewrite | Next Preview Tab | Alt+Right | done |
| `rewrite.prev_tab` | rewrite | Previous Preview Tab | Alt+Left | done |
| `rewrite.save_shared` | rewrite | Save the Recipe to the Repository | Alt+S | done |
| `rewrite.save_mine` | rewrite | Save the Recipe for Me Only | Alt+M | done |
| `rewrite.load` | rewrite | Load a Recipe | Alt+L | done |
| `rewrite.name` | rewrite | Rename the Recipe | F2 | done |
| `rewrite.protected_all` | rewrite | Include All Protected Branches | Alt+A | done |
| `rewrite.protected_none` | rewrite | Leave Out All Protected Branches | Alt+U | done |
| `rewrite.check_tools` | rewrite | Check the Tools Again | F6 | done |
| `rewrite.analyze` | rewrite | Analyze the History Sizes | F7 | done |
| `rewrite.host_howto` | rewrite | Explain the Host's Branch Protection | Alt+H | done |
| `rewrite.ai_rules` | rewrite | Create Rewrite Rules with AI | Alt+I | done |
| `reword.apply` | reword | Apply the New Message | Ctrl+Enter / Ctrl+S | done |
| `reword.deeper` | reword | Modify History Deeper | Alt+H | done |
| `composer.commit` | composer | Commit from the Composer | Ctrl+Enter / Alt+Enter | done |
| `composer.insert_issue_ref` | composer | Insert an Issue Reference | Alt+R | done |
| `md_editor.preview` | md_editor | Markdown Editor: Toggle Write and Preview | Alt+P | done |
| `md_editor.split` | md_editor | Markdown Editor: Toggle the Split View | Alt+L | done |
| `md_editor.submit` | md_editor | Markdown Editor: Send the Text | Ctrl+Enter / Ctrl+S / Alt+Enter | done |
| `md_editor.ai` | md_editor | Markdown Editor: Write with AI | Alt+E | done |
| `dialog.browse` | dialog | Browse for a Folder | Ctrl+B | done |
| `dialog.sources` | dialog | Go to the Clone Sources | Alt+S | done |
| `dialog.submit` | dialog | Submit the Pull Request Form | Ctrl+S | done |
| `dialog.web` | dialog | Open the Provider's Web Form | Alt+W | done |
| `folder_picker.choose` | folder_picker | Choose the Folder | Ctrl+S / Ctrl+Enter | done |
| `folder_picker.new_folder` | folder_picker | New Folder | Alt+N | done |
| `folder_picker.filter` | folder_picker | Filter the Folder's Entries | Ctrl+F / / | done |
| `folder_picker.toggle_siblings` | folder_picker | Show or Hide Sibling Folders | Alt+S | done |
| `folder_picker.toggle_hidden` | folder_picker | Show or Hide Hidden Folders | Alt+H | done |
| `preferences.search` | preferences | Search the Settings | Ctrl+F / / | done |
| `preferences.list_add` | preferences | Add a List Item | Insert | done |
| `preferences.list_duplicate` | preferences | Duplicate the Selected List Item | Ctrl+D | done |
| `preferences.list_remove` | preferences | Remove the Selected List Item | Delete | done |
| `preferences.list_move_up` | preferences | Move the Selected List Item Up | Alt+Up | done |
| `preferences.list_move_down` | preferences | Move the Selected List Item Down | Alt+Down | done |
| `preferences.prev_tab` | preferences | Previous Tab of the Settings Page | Alt+Left | done |
| `preferences.next_tab` | preferences | Next Tab of the Settings Page | Alt+Right | done |
| `ai_popup.copy` | ai_popup | Copy the Result | c | done |
| `activity_log.scroll_left` | activity_log | Scroll the Activity Log Left | Left | done |
| `activity_log.scroll_right` | activity_log | Scroll the Activity Log Right | Right | done |
| `integrations.add` | integrations | Add a Profile | a | done |
| `integrations.edit` | integrations | Edit the Selected Profile | e | done |
| `integrations.open_token` | integrations | Open the Token Page | o | done |
| `integrations.remove` | integrations | Remove the Selected Profile | d / Delete | done |
| `palette.configure_shortcut` | palette | Palette: Set the Highlighted Command's Shortcut | Alt+K | done |
| `palette.arrange` | palette | Dialog: Move or Resize the Dialog in Front | Alt+G | done |
| `prompt.ai_stash_message` | prompt | AI: Generate Stash Message | Ctrl+G | done |
| `palette.focus_refs` | palette | Navigation: Focus Refs Pane | Ctrl+N <badge> | done |
| `palette.focus_log` | palette | Navigation: Focus Log Pane | Ctrl+N <badge> | done |
| `palette.focus_status` | palette | Navigation: Focus Status Pane | Ctrl+N <badge> | done |
| `palette.focus_refs_filter` | palette | Navigation: Focus Refs Filter | Ctrl+N <badge> | done |
| `palette.focus_refs_section_local` | palette | Navigation: Focus Refs > Local | Ctrl+N <badge> | done |
| `palette.focus_refs_section_remote` | palette | Navigation: Focus Refs > Remote | Ctrl+N <badge> | done |
| `palette.focus_refs_section_worktrees` | palette | Navigation: Focus Refs > Worktrees | Ctrl+N <badge> | done |
| `palette.focus_refs_section_submodules` | palette | Navigation: Focus Refs > Submodules | Ctrl+N <badge> | done |
| `palette.focus_refs_section_stashes` | palette | Navigation: Focus Refs > Stashes | Ctrl+N <badge> | done |
| `palette.focus_refs_section_tags` | palette | Navigation: Focus Refs > Tags | Ctrl+N <badge> | done |
| `palette.sidebar_sections_menu` | palette | Left pane: Show/Hide Sections... |  | done |
| `palette.refs_maximize_section` | palette | Refs: Maximize Section |  | done |
| `palette.refs_reset_section_order` | palette | Refs: Reset Section Order |  | done |
| `palette.refs_hide_all_in_section` | palette | Refs: Hide All in Section |  | done |
| `palette.refs_show_all_in_section` | palette | Refs: Show All in Section |  | done |
| `palette.reset_sidebar_sections` | palette | Left pane: Reset Sections to Default |  | done |
| `palette.use_sidebar_sections_for_all` | palette | Left pane: Apply These Sections to All Repositories |  | done |
| `palette.toggle_sidebar_section_local` | palette | Left pane: Show/Hide Local Branches |  | done |
| `palette.toggle_sidebar_section_remote` | palette | Left pane: Show/Hide Remotes |  | done |
| `palette.toggle_sidebar_section_worktrees` | palette | Left pane: Show/Hide Worktrees |  | done |
| `palette.show_worktrees_section` | palette | Sidebar: Show Worktrees Section |  | done |
| `palette.toggle_sidebar_section_stashes` | palette | Left pane: Show/Hide Stashes |  | done |
| `palette.toggle_sidebar_section_tags` | palette | Left pane: Show/Hide Tags |  | done |
| `palette.toggle_sidebar_section_pull_requests` | palette | Left pane: Show/Hide Pull requests |  | done |
| `palette.toggle_sidebar_section_issues` | palette | Left pane: Show/Hide Issues |  | done |
| `palette.toggle_sidebar_section_submodules` | palette | Left pane: Show/Hide Submodules |  | done |
| `palette.focus_status_section_unstaged` | palette | Navigation: Focus Status > Unstaged | Ctrl+N <badge> | done |
| `palette.focus_status_section_staged` | palette | Navigation: Focus Status > Staged | Ctrl+N <badge> | done |
| `palette.cycle_focus` | palette | Navigation: Cycle Focus to Next Pane | Tab | done |
| `palette.cycle_focus_back` | palette | Navigation: Cycle Focus to Previous Pane | Shift+Tab | done |
| `palette.clear_author_filter` | palette | Log: Clear Author Filter |  | done |
| `palette.reset_refs_section_sizes` | palette | Navigation: Reset Refs Section Sizes |  | done |
| `palette.reset_layout` | palette | Navigation: Reset Layout |  | done |
| `palette.reset_commit_message_size` | palette | Commit Details: Reset Message Size |  | done |
| `palette.scroll_commit_message_down` | palette | Commit Details: Scroll Message Down |  | done |
| `palette.scroll_commit_message_up` | palette | Commit Details: Scroll Message Up |  | done |
| `palette.open_message_link` | palette | Commit Details: Open Link in Message... |  | done |
| `palette.toggle_commit_file_sort` | palette | Files: Toggle Commit File Sort (A-Z / Z-A) |  | done |
| `palette.checkout_selected_ref` | palette | Refs: Check Out Selected Ref |  | done |
| `palette.copy_ref_field_name` | palette | Refs: Copy Ref Name |  | done |
| `palette.copy_ref_field_full_ref` | palette | Refs: Copy Full Ref (refs/heads/...) |  | done |
| `palette.copy_ref_field_target_sha` | palette | Refs: Copy Ref Target SHA |  | done |
| `palette.merge_selected_ref` | palette | Refs: Merge Selected Branch into Current |  | done |
| `palette.drop_selected_ref_on_current` | palette | Refs: Drop Selected Ref on Checked-Out Branch... |  | done |
| `palette.rename_selected_branch` | palette | Refs: Rename Selected Branch... |  | done |
| `palette.fast_forward_selected_to_current` | palette | Refs: Fast-Forward Selected Branch to Current |  | done |
| `palette.fast_forward_current_to_selected` | palette | Refs: Fast-Forward Current Branch to Selected |  | done |
| `palette.create_worktree_from_selected_ref` | palette | Refs: Create Worktree from Selected Branch or Tag... |  | done |
| `palette.reflog_selected_branch` | palette | Refs: Reflog of the Selected Branch... |  | done |
| `palette.start_pull_request_from_selected_branch` | palette | Refs: Start a Pull Request from Selected Branch... |  | done |
| `palette.open_worktree_in_tab` | palette | Refs: Open Worktree in Tab |  | done |
| `palette.worktree_open_in_selected` | palette | Refs: Open Worktree In... |  | done |
| `palette.worktree_merge_selected` | palette | Refs: Merge Worktree Branch Into... |  | done |
| `palette.worktree_remove_selected` | palette | Refs: Remove Worktree... |  | done |
| `palette.create_worktree_menu` | palette | Refs: Create Worktree... | + | done |
| `palette.create_worktree_from_current_branch` | palette | Refs: Create Worktree from Current Branch |  | done |
| `palette.create_worktree_choose_branch` | palette | Refs: Create Worktree Choosing a Branch |  | done |
| `palette.submodule_update_selected` | palette | Refs: Submodule Update (Selected) |  | done |
| `palette.submodule_init_selected` | palette | Refs: Submodule Init (Selected) |  | done |
| `palette.submodule_open_selected` | palette | Refs: Submodule Open in Tab |  | done |
| `palette.submodule_update_all` | palette | Git: Update All Submodules |  | done |
| `palette.create_worktree_at_selected_commit` | palette | Git: Create Worktree at Selected Commit... |  | done |
| `palette.create_patch_at_selected_commit` | palette | Git: Create Patch from Selected Commit... |  | done |
| `palette.create_patch_from_selected_commit_to_head` | palette | Git: Create Patch from Selected Commit to HEAD... |  | done |
| `palette.create_patch_from_wip` | palette | Git: Create Patch from Working Tree Changes... |  | done |
| `palette.rewrite_purge` | palette | Rewrite: Purge Old History... |  | done |
| `palette.apply_patch` | palette | Git: Apply Patch... |  | done |
| `palette.rewrite_rule_identity` | palette | Rewrite: Replace an Author... |  | done |
| `palette.rewrite_rule_anonymise` | palette | Rewrite: Anonymise Authors... |  | done |
| `palette.rewrite_rule_mailmap` | palette | Rewrite: Apply .mailmap to History... |  | done |
| `palette.rewrite_identities` | palette | Rewrite: Merge Identities (.mailmap)... |  | done |
| `palette.rewrite_rule_date_shift` | palette | Rewrite: Shift Commit Dates... |  | done |
| `palette.rewrite_rule_date_timezone` | palette | Rewrite: Change Commit Time Zone... |  | done |
| `palette.rewrite_rule_date_window` | palette | Rewrite: Keep Commits Within Hours... |  | done |
| `palette.rewrite_rule_committer_from_author` | palette | Rewrite: Set Committer Date to Author Date |  | done |
| `palette.rewrite_rule_message_replace` | palette | Rewrite: Search and Replace in Messages... |  | done |
| `palette.rewrite_rule_message_delete_lines` | palette | Rewrite: Delete Message Lines... |  | done |
| `palette.rewrite_rule_trailer` | palette | Rewrite: Add or Remove Trailers... |  | done |
| `palette.rewrite_rule_remove_signatures` | palette | Rewrite: Remove Signatures... |  | done |
| `palette.rewrite_rule_message_encoding` | palette | Rewrite: Fix Message Encoding... |  | done |
| `palette.rewrite_rule_content_replace` | palette | Rewrite: Search and Replace in Files... |  | done |
| `palette.rewrite_rule_remove_paths` | palette | Rewrite: Remove Files from History... |  | done |
| `palette.rewrite_rule_remove_blobs_over` | palette | Rewrite: Remove Large Files from History... |  | done |
| `palette.rewrite_rule_move_paths` | palette | Rewrite: Move or Rename Paths... |  | done |
| `palette.rewrite_rule_lfs_import` | palette | Rewrite: Migrate Files to LFS... |  | done |
| `palette.rewrite_rule_lfs_export` | palette | Rewrite: Bring Files Back from LFS... |  | done |
| `palette.rewrite_rule_line_endings` | palette | Rewrite: Convert Line Endings... |  | done |
| `palette.rewrite_rule_strip_exec` | palette | Rewrite: Remove the Executable Bit... |  | done |
| `palette.rewrite_rule_reencode` | palette | Rewrite: Convert File Encoding... |  | done |
| `palette.rewrite_rule_script` | palette | Rewrite: Run a Script... |  | done |
| `palette.rewrite_script_ai` | palette | Rewrite: Write a Script with AI... |  | done |
| `palette.rewrite_rules_ai` | palette | Rewrite: Create Rules with AI... |  | done |
| `palette.rewrite_from_selected_commit` | palette | Rewrite: From the Selected Commit to HEAD... |  | done |
| `palette.rewrite_selected_commits` | palette | Rewrite: Selected Commits... |  | done |
| `palette.lfs_initialize` | palette | LFS: Initialize for This Repository |  | done |
| `palette.lfs_track_pattern` | palette | LFS: Track Pattern... |  | done |
| `palette.lfs_untrack_pattern` | palette | LFS: Untrack Pattern... |  | done |
| `palette.lfs_fetch` | palette | LFS: Fetch Objects |  | done |
| `palette.lfs_push` | palette | LFS: Push Objects |  | done |
| `palette.lfs_show_locks` | palette | LFS: Show Locks |  | done |
| `palette.lfs_open_install_page` | palette | LFS: Open Install Page |  | done |
| `palette.lfs_toggle_raw_pointer` | palette | LFS: Toggle Raw Pointer in Diff | r | done |
| `palette.lfs_track_selected_file` | palette | LFS: Track Selected File |  | done |
| `palette.lfs_track_selected_extension` | palette | LFS: Track Selected File's Extension |  | done |
| `palette.lfs_lock_selected_file` | palette | LFS: Lock Selected File |  | done |
| `palette.lfs_unlock_selected_file` | palette | LFS: Unlock Selected File |  | done |
| `palette.lfs_force_unlock_selected_file` | palette | LFS: Force Unlock Selected File |  | done |
| `palette.delete_selected_remote_branch` | palette | Refs: Delete Selected Branch from Its Remote... |  | done |
| `palette.delete_selected_branch_and_remote` | palette | Refs: Delete Selected Branch Locally and on Its Remote... |  | done |
| `palette.copy_selected_branch_link` | palette | Refs: Copy Link to Selected Branch on Remote |  | done |
| `palette.copy_selected_commit_link` | palette | Git: Copy Link to Selected Commit on Remote |  | done |
| `palette.create_annotated_tag_at_selected_commit` | palette | Git: Annotated Tag at Selected Commit... |  | done |
| `palette.push_selected_tag` | palette | Refs: Push Selected Tag to Default Remote |  | done |
| `palette.delete_selected_tag_from_remote` | palette | Refs: Delete Selected Tag from Its Remote... |  | done |
| `palette.fetch_selected_tag` | palette | Git: Fetch Selected Tag |  | done |
| `palette.review_tags_deleted_on_remote` | palette | Git: Review Tags Deleted on the Remote... |  | done |
| `palette.hide_deleted_tags_notice` | palette | Git: Hide the Deleted Tags Notice |  | done |
| `palette.take_remote_selected_tag` | palette | Git: Use the Remote's Version of the Selected Tag |  | done |
| `palette.force_push_selected_tag` | palette | Git: Force Push the Selected Tag to Its Remote |  | done |
| `palette.annotate_selected_tag` | palette | Refs: Annotate Selected Tag... |  | done |
| `palette.move_selected_tag_to_selected_commit` | palette | Refs: Move Selected Tag to Selected Commit... |  | done |
| `palette.toggle_hide_in_graph` | palette | Refs: Toggle Hide in Graph |  | done |
| `palette.toggle_solo` | palette | Refs: Toggle Solo on Selected Ref | o | done |
| `palette.toggle_hide_selected_folder` | palette | Refs: Toggle Hide on Selected Folder/Remote |  | done |
| `palette.toggle_solo_selected_folder` | palette | Refs: Toggle Solo on Selected Folder/Remote | o | done |
| `palette.filter_refs` | palette | Refs: Filter by Name... | / | done |
| `palette.clear_refs_filter` | palette | Refs: Clear Name Filter | Esc | done |
| `palette.next_ref_section` | palette | Refs: Next Section | l | done |
| `palette.prev_ref_section` | palette | Refs: Previous Section | h | done |
| `palette.toggle_section_collapse` | palette | Refs: Expand or Collapse Active Section | Enter | done |
| `palette.file_menu_discard` | palette | Working Changes: Discard Selected File... |  | done |
| `palette.file_menu_ignore_file` | palette | Working Changes: Ignore Selected File |  | done |
| `palette.file_menu_ignore_extension` | palette | Working Changes: Ignore Selected File's Extension |  | done |
| `palette.file_menu_treat_file_binary` | palette | Working Changes: Treat Selected File as Binary... |  | done |
| `palette.file_menu_treat_file_text` | palette | Working Changes: Treat Selected File as Text... |  | done |
| `palette.file_menu_treat_extension_binary` | palette | Working Changes: Treat Selected File's Extension as Binary... |  | done |
| `palette.file_menu_treat_extension_text` | palette | Working Changes: Treat Selected File's Extension as Text... |  | done |
| `palette.file_menu_stash_file` | palette | Working Changes: Stash Selected File |  | done |
| `palette.file_menu_file_history` | palette | Working Changes: Selected File History |  | done |
| `palette.file_menu_file_blame` | palette | Working Changes: Selected File Blame |  | done |
| `palette.file_menu_external_diff` | palette | Working Changes: Open Selected File in External Diff Tool |  | done |
| `palette.file_menu_open_in_editor` | palette | Working Changes: Open Selected File in External Editor |  | done |
| `palette.file_menu_open_in_default` | palette | Working Changes: Open Selected File in Default Program |  | done |
| `palette.file_menu_show_in_folder` | palette | Working Changes: Show Selected File in Folder |  | done |
| `palette.file_menu_copy_path` | palette | Working Changes: Copy Selected File Path |  | done |
| `palette.file_menu_create_patch` | palette | Working Changes: Create Patch from Selected File... |  | done |
| `palette.file_menu_edit_file` | palette | Working Changes: Edit Selected File |  | done |
| `palette.file_menu_delete_file` | palette | Working Changes: Delete Selected File... |  | done |
| `palette.open_folder_menu` | palette | Working Changes: Open Selected Folder Menu |  | done |
| `palette.create_file` | palette | Working Changes: Create File |  | done |
| `palette.edit_wip_message` | palette | Git: Edit WIP Commit Message (in the Log) |  | done |
| `palette.pull_with_mode_merge` | palette | Git: Pull (fast-forward if possible) |  | done |
| `palette.pull_with_mode_ff_only` | palette | Git: Pull (fast-forward only) |  | done |
| `palette.pull_with_mode_rebase` | palette | Git: Pull (rebase) |  | done |
| `palette.pull_all_branches_with_mode_merge` | palette | Git: Pull All Branches (fast-forward if possible) |  | done |
| `palette.pull_all_branches_with_mode_ff_only` | palette | Git: Pull All Branches (fast-forward only) |  | done |
| `palette.pull_all_branches_with_mode_rebase` | palette | Git: Pull All Branches (rebase) |  | done |
| `palette.choose_pull_button_action` | palette | Git: Pull Options... |  | done |
| `palette.push_to_remote` | palette | Git: Push to Remote... |  | done |
| `palette.push_to_selected_remotes` | palette | Git: Push to Selected Remotes... |  | done |
| `palette.push_to_all_targets` | palette | Git: Push to All Targets |  | done |
| `palette.pull_from_all_sources` | palette | Git: Pull from All Sources |  | done |
| `palette.pull_from_one_remote` | palette | Git: Pull from One Remote... |  | done |
| `palette.show_grouped_push` | palette | Git: Show Grouped Push |  | done |
| `palette.continue_grouped_push` | palette | Git: Continue Grouped Push |  | done |
| `palette.abort_grouped_push` | palette | Git: Abort Grouped Push |  | done |
| `palette.retry_failed_pushes` | palette | Git: Retry Failed Pushes |  | done |
| `palette.force_push_with_lease` | palette | Git: Force Push (with lease)... |  | done |
| `palette.set_upstream` | palette | Git: Remotes of Branch... |  | done |
| `palette.add_remote` | palette | Remote: Add Remote... |  | done |
| `palette.remove_remote` | palette | Remote: Remove Remote... |  | done |
| `palette.edit_remote` | palette | Remote: Edit Remote... |  | done |
| `palette.set_default_remote` | palette | Remote: Set Default Remote... |  | done |
| `palette.copy_remote_name` | palette | Remote: Copy Remote Name |  | done |
| `palette.copy_remote_link` | palette | Remote: Copy Link to Remote |  | done |
| `palette.fetch_remote` | palette | Remote: Fetch Remote... |  | done |
| `palette.remote_actions` | palette | Remote: Actions for Selected Remote... | . | done |
| `palette.sparse_checkout` | palette | Repository: Sparse Checkout... |  | done |
| `palette.repo_auth_open` | palette | Repository: SSH & Credentials... |  | done |
| `palette.repo_auth_test` | palette | Repository: Test Connection |  | done |
| `palette.repo_auth_defaults` | palette | Repository: Use Default Credentials |  | done |
| `palette.flow_start_any` | palette | Flow: Start Branch... |  | done |
| `palette.flow_new_issue_any` | palette | Flow: New Issue... |  | done |
| `palette.flow_pick_up` | palette | Flow: Pick Up Host Branch... |  | done |
| `palette.flow_finish` | palette | Flow: Finish Current Branch... |  | done |
| `palette.flow_sync` | palette | Flow: Sync with Parent... |  | done |
| `palette.flow_promote` | palette | Flow: Promote... |  | done |
| `palette.flow_set_parent` | palette | Flow: Set Parent... |  | done |
| `palette.flow_resume` | palette | Flow: Continue or Abort Stopped Action... |  | done |
| `palette.flow_toggle_grouping` | palette | Flow: Toggle Grouped Branches |  | done |
| `palette.flow_settings` | palette | Flow: Workflow Settings... |  | done |
| `palette.hide_remote_in_graph` | palette | Remote: Hide Remote in Graph... |  | done |
| `palette.show_remote_in_graph` | palette | Remote: Show Remote in Graph... |  | done |
| `palette.stash_apply` | palette | Git: Stash Apply |  | done |
| `palette.stash_drop` | palette | Git: Stash Drop... |  | done |
| `palette.checkout_selected_commit` | palette | Git: Check Out Selected Commit (detached HEAD) |  | done |
| `palette.create_branch_at_selected_commit` | palette | Git: Create Branch at Selected Commit... |  | done |
| `palette.create_tag_at_selected_commit` | palette | Git: Create Tag at Selected Commit... |  | done |
| `palette.copy_commit_field_message` | palette | Commit: Copy Message |  | done |
| `palette.copy_commit_field_author_name` | palette | Commit: Copy Author Name |  | done |
| `palette.copy_commit_field_author_email` | palette | Commit: Copy Author Email |  | done |
| `palette.copy_commit_field_date` | palette | Commit: Copy Date |  | done |
| `palette.copy_commit_field_short_sha` | palette | Commit: Copy Short SHA |  | done |
| `palette.go_to_parent_commit` | palette | Commit: Go to Parent |  | done |
| `palette.copy_commit_field_long_sha` | palette | Commit: Copy Full SHA |  | done |
| `palette.amend_selected_commit_summary` | palette | Commit: Amend Summary... |  | done |
| `palette.amend_selected_commit_description` | palette | Commit: Amend Description... |  | done |
| `palette.split_selected_commit` | palette | Git: Split Selected Commit... |  | done |
| `palette.interactive_rebase_from_selected_commit` | palette | Git: Interactively Rebase from Selected Commit... |  | done |
| `palette.rebase_continue` | palette | Rebase: Continue |  | done |
| `palette.rebase_skip` | palette | Rebase: Skip |  | done |
| `palette.rebase_abort` | palette | Rebase: Abort |  | done |
| `palette.am_continue` | palette | git am: Continue |  | done |
| `palette.am_skip` | palette | git am: Skip This Patch |  | done |
| `palette.am_abort` | palette | git am: Abort |  | done |
| `palette.index_lock_remove` | palette | Repository: Remove Stale index.lock |  | done |
| `palette.auto_stash_pop` | palette | Banner: Apply Pending Auto-Stash |  | done |
| `palette.auto_stash_finish` | palette | Banner: Keep Changes and Delete Pending Auto-Stash |  | done |
| `palette.auto_stash_keep` | palette | Banner: Keep Pending Auto-Stash as a Stash |  | done |
| `palette.auto_stash_ai_resolve` | palette | Banner: Resolve Pending Auto-Stash Conflicts with AI... |  | done |
| `palette.auto_stash_show` | palette | Banner: View Pending Auto-Stash |  | done |
| `palette.conflicts_show` | palette | Conflicts: Show Predicted Conflicts |  | done |
| `palette.auto_stash_drop` | palette | Banner: Delete Pending Auto-Stash... |  | done |
| `palette.auto_stash_start_over` | palette | Banner: Undo and Re-Apply Pending Auto-Stash... |  | done |
| `palette.reset_to_selected_commit_soft` | palette | Git: Reset Branch to Selected Commit (soft - keep index and working tree) |  | done |
| `palette.reset_to_selected_commit_hard` | palette | Git: Reset Branch to Selected Commit (hard - discard everything)... |  | done |
| `palette.resolve_conflict_with_ours` | palette | Git: Resolve Conflict Using Ours (this branch) |  | done |
| `palette.resolve_conflict_with_theirs` | palette | Git: Resolve Conflict Using Theirs (incoming) |  | done |
| `palette.resolve_conflict_with_base` | palette | Git: Resolve Conflict Using Base (common ancestor) |  | done |
| `palette.open_merge_editor` | palette | Conflicts: Open Merge Editor |  | done |
| `palette.merge_chunk_a` | palette | Merge: Take Chunk from A |  | done |
| `palette.merge_chunk_b` | palette | Merge: Take Chunk from B |  | done |
| `palette.merge_take_base` | palette | Merge: Take Base for This Conflict |  | done |
| `palette.merge_edit_in_output` | palette | Merge: Edit This Conflict in Output |  | done |
| `palette.merge_pane_left` | palette | Merge: Move to the Pane on the Left (Same Conflict) |  | done |
| `palette.merge_pane_right` | palette | Merge: Move to the Pane on the Right (Same Conflict) |  | done |
| `palette.merge_continue_from_disk` | palette | Merge: Continue from the File on Disk |  | done |
| `palette.merge_start_over` | palette | Merge: Start Over from the Merge |  | done |
| `palette.merge_unresolve` | palette | Merge: Unresolve and Reopen |  | done |
| `palette.merge_reload` | palette | Merge: Reload the File |  | done |
| `palette.merge_close` | palette | Merge: Close Merge Editor |  | done |
| `palette.abort_operation` | palette | Git: Abort Merge, Cherry-Pick or Revert |  | done |
| `palette.skip_operation` | palette | Git: Skip Cherry-Pick or Revert |  | done |
| `palette.browse_repository` | palette | Repository: Browse for a Repository... |  | done |
| `palette.create_repository` | palette | Repository: Create New (Init)... |  | done |
| `palette.management_open_selected` | palette | Repositories: Open Selected | Enter | done |
| `palette.management_selected_menu` | palette | Repositories: Selected Repository Menu... | . | done |
| `palette.management_search` | palette | Repositories: Search | / / Ctrl+F | done |
| `palette.management_close_all_tabs` | palette | Repositories: Close All Tabs... |  | done |
| `palette.management_remove_selected_from_list` | palette | Repositories: Remove Selected from List |  | done |
| `palette.management_remove_all_recent` | palette | Repositories: Remove All Recent |  | done |
| `palette.workspace_close` | palette | Workspace: Close (No Workspace) |  | done |
| `palette.workspace_close_tab` | palette | Workspace: Close Tab |  | done |
| `palette.workspace_delete` | palette | Workspace: Delete... |  | done |
| `palette.workspace_add_tab` | palette | Workspace: Add Tab to Workspace |  | done |
| `palette.workspace_remove_tab` | palette | Workspace: Remove Tab from Workspace |  | done |
| `palette.radar_refresh` | palette | Radar: Refresh | r | done |
| `palette.radar_search` | palette | Radar: Search | / | done |
| `palette.radar_act_open_browser` | palette | Radar: Open in Browser | o | done |
| `palette.radar_act_open_repo` | palette | Radar: Open Repository | Enter | done |
| `palette.radar_act_checkout` | palette | Radar: Check Out Branch | c | done |
| `palette.radar_act_worktree` | palette | Radar: Create Worktree... | t | done |
| `palette.radar_act_show` | palette | Radar: Show in Repository | s | done |
| `palette.radar_act_start_work` | palette | Radar: Start Work on Issue... | n | done |
| `palette.radar_act_pin` | palette | Radar: Pin or Unpin | p | done |
| `palette.radar_act_snooze` | palette | Radar: Snooze... | z | done |
| `palette.radar_act_review` | palette | Radar: Review Request... | e | done |
| `palette.radar_act_conversation` | palette | Radar: Open Issue Conversation | i | done |
| `palette.radar_act_merge` | palette | Radar: Merge Request... | m | done |
| `palette.radar_act_close_item` | palette | Radar: Close... | x | done |
| `palette.radar_act_ready` | palette | Radar: Mark as Ready | y | done |
| `palette.radar_act_clone_repo` | palette | Radar: Clone Repository... | g | done |
| `palette.radar_act_review_api` | palette | Radar: Review Through the API |  | done |
| `palette.radar_act_clone_review` | palette | Radar: Clone and Review... |  | done |
| `palette.radar_act_edit_assignees` | palette | Radar: Edit Assignees... |  | done |
| `palette.radar_act_edit_reviewers` | palette | Radar: Edit Reviewers... |  | done |
| `palette.radar_act_edit_labels` | palette | Radar: Edit Labels... |  | done |
| `palette.radar_act_set_milestone` | palette | Radar: Set Milestone... |  | done |
| `palette.radar_scope` | palette | Radar: Choose Scope | w | done |
| `palette.radar_view` | palette | Radar: Choose View | v | done |
| `palette.radar_filter` | palette | Radar: Choose Filter | f | done |
| `palette.radar_profile` | palette | Radar: Filter by Profile... | P | done |
| `palette.radar_not_cloned` | palette | Radar: Show Not-Cloned Requests | a | done |
| `palette.radar_drafts` | palette | Radar: Show Drafts | d | done |
| `palette.radar_act_turn_on` | palette | Radar: Turn On Account-Wide Review Requests... | T | done |
| `palette.radar_menu` | palette | Radar: Row Menu... | . | done |
| `palette.radar_column_pick` | palette | Radar: Pick Column | C | done |
| `palette.radar_column_wider` | palette | Radar: Widen Column | ] | done |
| `palette.radar_column_narrower` | palette | Radar: Narrow Column | [ | done |
| `palette.radar_column_reset` | palette | Radar: Reset Column Widths | 0 | done |
| `palette.radar_column_fit` | palette | Radar: Fit Column to Its Content | = | done |
| `palette.radar_column_fit_all` | palette | Radar: Fit All Columns to Content | + | done |
| `palette.radar_back` | palette | Radar: Back to Home | Esc | done |
| `palette.radar_close_tab` | palette | Radar: Close Tab |  | done |
| `palette.open_new_menu` | palette | Tab: New... |  | done |
| `palette.tab_menu_close_others` | palette | Tab: Close Other Tabs... |  | done |
| `palette.tab_menu_close_to_the_right` | palette | Tab: Close Tabs to the Right... |  | done |
| `palette.tab_menu_toggle_favorite` | palette | Tab: Add to or Remove from Favorites |  | done |
| `palette.tab_menu_copy_path` | palette | Tab: Copy Repository Path |  | done |
| `palette.tab_menu_open_in_file_manager` | palette | Tab: Open in File Manager |  | done |
| `palette.tab_menu_open_in_terminal` | palette | Tab: Open in Terminal |  | done |
| `palette.tab_dir_terminal` | palette | Tab: Terminal Here |  | done |
| `palette.tab_open_agent_here` | palette | Tab: Open AI Agent Here |  | done |
| `palette.change_profile` | palette | Repository: Change Profile... |  | done |
| `palette.about_licenses` | palette | Help: Licenses and Credits |  | done |
| `palette.updates_release_notes` | palette | Help: Release Notes |  | done |
| `palette.updates_security_notice` | palette | Updates: Open Security Notice |  | done |
| `palette.updates_copy_command` | palette | Updates: Copy Update Command |  | done |
| `palette.updates_run_in_terminal` | palette | Updates: Run Update Command in a Terminal |  | done |
| `palette.updates_check_now` | palette | Updates: Check for Updates Now |  | done |
| `palette.updates_download` | palette | Updates: Download |  | done |
| `palette.updates_update_now` | palette | Updates: Update Now |  | done |
| `palette.updates_restart` | palette | Updates: Restart to Update |  | done |
| `palette.updates_revert` | palette | Updates: Revert to the Previous Version |  | done |
| `palette.updates_skip` | palette | Updates: Skip This Version |  | done |
| `palette.updates_close_tab` | palette | Release Notes: Close Tab |  | done |
| `palette.jobs_cancel_all` | palette | Jobs: Cancel All That Can Be Canceled |  | done |
| `palette.copy_diagnostics` | palette | View: Copy Diagnostics |  | done |
| `palette.activity_level_toggle_error` | palette | Activity Log: Show or Hide Level Error |  | done |
| `palette.activity_level_toggle_warn` | palette | Activity Log: Show or Hide Level Warning |  | done |
| `palette.activity_level_toggle_info` | palette | Activity Log: Show or Hide Level Info |  | done |
| `palette.activity_level_toggle_debug` | palette | Activity Log: Show or Hide Level Debug |  | done |
| `palette.activity_level_toggle_trace` | palette | Activity Log: Show or Hide Level Trace |  | done |
| `palette.activity_level_all` | palette | Activity Log: Show All Levels |  | done |
| `palette.activity_level_clear` | palette | Activity Log: Show No Level |  | done |
| `palette.activity_level_clear_log` | palette | Activity Log: Clear the Application Log |  | done |
| `palette.activity_level_scope` | palette | Activity Log: Choose the Scope |  | done |
| `palette.activity_level_git_tab` | palette | Activity Log: Git Operations |  | done |
| `palette.activity_level_app_tab` | palette | Activity Log: Application Log |  | done |
| `palette.activity_level_show_operation` | palette | Activity Log: Show the Operation of This Line |  | done |
| `palette.activity_level_next_problem` | palette | Activity Log: Next Failed Operation |  | done |
| `palette.activity_level_prev_problem` | palette | Activity Log: Previous Failed Operation |  | done |
| `palette.copy_last_error` | palette | Activity Log: Copy the Last Error |  | done |
| `palette.run_last_error_remedy` | palette | Activity Log: Run the Suggested Action |  | done |
| `palette.open_last_error` | palette | Activity Log: Open the Last Error |  | done |
| `palette.tab_dir_quit_cd` | palette | Tab: Quit and cd Here |  | terminal only: Only meaningful in a terminal: the shell is left in the repository's folder. |
| `palette.move_repository_tab_false` | palette | Tab: Move Left |  | done |
| `palette.move_repository_tab_true` | palette | Tab: Move Right |  | done |
| `palette.undo_forget` | palette | Edit: Forget Blocked Undo Entry |  | done |
| `palette.reflog_head` | palette | Edit: Reflog... |  | done |
| `palette.lost_commits` | palette | Edit: Recover Lost Commits... |  | done |
| `palette.undo_sequence` | palette | Edit: Undo Whole Sequence |  | done |
| `palette.review_tab_overview` | palette | Review: Show Overview |  | done |
| `palette.review_tab_files` | palette | Review: Show Files |  | done |
| `palette.review_tab_commits` | palette | Review: Show Commits |  | done |
| `palette.review_add_comment` | palette | Review: Comment on Line... | c | done |
| `palette.review_conversation_comment` | palette | Review: Comment on Conversation... | C | done |
| `palette.review_reply` | palette | Review: Reply to Thread... | r | done |
| `palette.review_toggle_resolve` | palette | Review: Resolve or Reopen Thread | x | done |
| `palette.review_back_to_comment` | palette | Review: Back to Comment in Overview | Esc | done |
| `palette.review_toggle_thread` | palette | Review: Fold or Unfold Thread | z | done |
| `palette.review_edit_pending` | palette | Review: Edit Pending Comment... | e | done |
| `palette.review_delete_pending` | palette | Review: Delete Pending Comment | d | done |
| `palette.review_toggle_viewed` | palette | Review: Mark File as Viewed | v | done |
| `palette.review_next_file` | palette | Review: Next File | ] | done |
| `palette.review_prev_file` | palette | Review: Previous File | [ | done |
| `palette.review_finish_review` | palette | Review: Finish Review... | f | done |
| `palette.review_discard_review` | palette | Review: Discard Pending Review... |  | done |
| `palette.review_refresh` | palette | Review: Refresh | F5 | done |
| `palette.review_open_browser` | palette | Review: Open in Browser | o | done |
| `palette.review_checkout` | palette | Review: Check Out Branch | b | done |
| `palette.review_close` | palette | Review: Close | Esc | done |
| `palette.review_edit_assignees` | palette | Review: Edit Assignees... | a | done |
| `palette.review_edit_reviewers` | palette | Review: Edit Reviewers... | p | done |
| `palette.review_edit_labels` | palette | Review: Edit Labels... | l | done |
| `palette.review_set_milestone` | palette | Review: Set Milestone... | m | done |
| `palette.review_pick_patch_set` | palette | Review: Choose Patch Set... | P | done |
| `palette.review_compare_patch_set` | palette | Review: Compare Patch Sets... | D | done |
| `palette.review_submit_change` | palette | Review: Submit Change... | U | done |
| `palette.review_abandon_change` | palette | Review: Abandon Change... | Q | done |
| `palette.review_toggle_layout` | palette | Review: Toggle Inline / Split Layout | V | done |
| `palette.review_toggle_hunks_only` | palette | Review: Toggle Whole File / Only the Hunks | H | done |
| `palette.review_toggle_whitespace` | palette | Review: Show or Hide Whitespace | S | done |
| `palette.review_toggle_ignore_whitespace` | palette | Review: Toggle Ignore Whitespace | I | done |
| `palette.review_toggle_wrap` | palette | Review: Toggle Word Wrap | W | done |
| `palette.review_next_hunk` | palette | Review: Next Hunk | J | done |
| `palette.review_prev_hunk` | palette | Review: Previous Hunk | K | done |
| `palette.review_choose_encoding` | palette | Review: Choose Encoding... | E | done |
| `palette.review_toggle_minimap` | palette | Review: Toggle Minimap | M | done |
| `palette.review_scroll_left` | palette | Review: Scroll Diff Left | Left | done |
| `palette.review_scroll_right` | palette | Review: Scroll Diff Right | Right | done |
| `palette.review_copy_text` | palette | Review: Copy Selected Text or Line | Ctrl+C | done |
| `palette.board_move_to` | palette | Board: Move Card To... | m | done |
| `palette.board_move_left` | palette | Board: Move Card Left |  | done |
| `palette.board_move_right` | palette | Board: Move Card Right |  | done |
| `palette.board_open_card` | palette | Board: Open Card | Enter | done |
| `palette.board_edit_assignees` | palette | Board: Edit Assignees... |  | done |
| `palette.board_edit_labels` | palette | Board: Edit Labels... |  | done |
| `palette.board_set_milestone` | palette | Board: Set Milestone... |  | done |
| `palette.board_new_card` | palette | Board: New Issue in This Column | n | done |
| `palette.board_filter_assignee` | palette | Board: Filter by Assignee... | a | done |
| `palette.board_filter_label` | palette | Board: Filter by Label... | l | done |
| `palette.board_filter_milestone` | palette | Board: Filter by Milestone... | M | done |
| `palette.board_filter_text` | palette | Board: Filter by Text | / | done |
| `palette.board_clear_filters` | palette | Board: Clear Filters | x | done |
| `palette.board_set_column_labels` | palette | Board: Set Column Labels... | c | done |
| `palette.board_refresh` | palette | Board: Refresh | r | done |
| `palette.board_close` | palette | Board: Close | Esc | done |
| `palette.item_back` | palette | Conversation: Back |  | done |
| `palette.item_refresh` | palette | Conversation: Refresh | F5 | done |
| `palette.item_load_older` | palette | Conversation: Load Older Entries | m | done |
| `palette.item_prev_entry` | palette | Conversation: Previous Entry | Up | done |
| `palette.item_next_entry` | palette | Conversation: Next Entry | Down | done |
| `palette.item_next_unread` | palette | Conversation: Next Unread Entry | n | done |
| `palette.item_reply` | palette | Conversation: Reply to Entry | r | done |
| `palette.item_quote` | palette | Conversation: Quote Entry | Q | done |
| `palette.item_new_comment` | palette | Conversation: New Comment | c | done |
| `palette.item_links` | palette | Conversation: Links of Entry... | l | done |
| `palette.item_open_diagram` | palette | Conversation: Open Diagram of Entry | g | done |
| `palette.item_open_code` | palette | Conversation: Open Code of Thread | G | done |
| `palette.item_copy_link` | palette | Conversation: Copy Link of Entry | y | done |
| `palette.item_copy_text` | palette | Conversation: Copy Text | Ctrl+C | done |
| `palette.item_toggle_task` | palette | Conversation: Toggle Task Item | Space | done |
| `palette.item_next_task` | palette | Conversation: Next Task Item | T | done |
| `palette.item_open_browser` | palette | Conversation: Open in Browser | o | done |
| `palette.item_edit` | palette | Conversation: Edit Comment | e | done |
| `palette.item_delete` | palette | Conversation: Delete Comment | d | done |
| `palette.item_toggle_events` | palette | Conversation: Show or Hide Events | v | done |
| `palette.item_toggle_preview` | palette | Conversation: Toggle Write and Preview |  | done |
| `palette.item_toggle_split` | palette | Conversation: Toggle the Split View |  | done |
| `palette.item_send` | palette | Conversation: Send the Comment |  | done |
| `palette.item_toggle_internal` | palette | Conversation: Toggle Internal Note |  | done |
| `palette.item_close` | palette | Conversation: Close | Esc | done |
| `palette.composer_write_with_ai` | palette | Markdown Editor: Write with AI |  | done |
| `palette.composer_refresh_context` | palette | Markdown Editor: Refresh the AI Context |  | done |
| `palette.hosting_open_issue_conversation` | palette | Hosting: Open Issue Conversation... |  | done |
| `palette.review_suggest_review` | palette | Review: ✦ Draft Review... | s | done |
| `palette.review_accept_suggestion` | palette | Review: Accept Suggestion | y | done |
| `palette.review_edit_suggestion` | palette | Review: Edit and Accept Suggestion... | w | done |
| `palette.review_dismiss_suggestion` | palette | Review: Dismiss Suggestion | n | done |
| `palette.review_accept_all_suggestions` | palette | Review: Accept All Suggestions | A | done |
| `palette.review_dismiss_all_suggestions` | palette | Review: Dismiss All Suggestions | N | done |
| `palette.review_use_summary` | palette | Review: Use AI Summary in Review Text | i | done |
| `palette.review_use_draft` | palette | Review: ✦ Use the Draft... | u | done |
| `palette.review_edit_draft_text` | palette | Review: Edit the ✦ Draft Text... | t | done |
| `palette.review_discard_draft` | palette | Review: Discard the ✦ Draft | N | done |
| `palette.safety_undo_to` | palette | Undo History: Undo Up to Here... | u | done |
| `palette.safety_redo_to` | palette | Undo History: Redo Up to Here... | y | done |
| `palette.safety_undo_sequence` | palette | Undo History: Undo Whole Sequence | x | done |
| `palette.safety_restore_only` | palette | Undo History: Restore Only This... | r | done |
| `palette.safety_offer` | palette | Undo History: Restore the Branch to Where It Was... | o | done |
| `palette.safety_history_refresh` | palette | Undo History: Refresh |  | done |
| `palette.safety_close` | palette | Undo History: Close | Esc | done |
| `palette.safety_reflog_show` | palette | Reflog: Show in Log | l | done |
| `palette.safety_reflog_branch` | palette | Reflog: Create Branch Here... | b | done |
| `palette.safety_reflog_tag` | palette | Reflog: Create tag Here... | t | done |
| `palette.safety_reflog_apply` | palette | Reflog: Apply Changes to Working Tree | w | done |
| `palette.safety_reflog_stash` | palette | Reflog: Save Changes as stash | s | done |
| `palette.safety_reflog_restore` | palette | Reflog: Restore to This Position... | r | done |
| `palette.safety_reflog_more` | palette | Reflog: Load More | m | done |
| `palette.safety_reflog_refresh` | palette | Reflog: Refresh |  | done |
| `palette.safety_lost_branch` | palette | Lost Work: Create Branch Here... | b | done |
| `palette.safety_lost_tag` | palette | Lost Work: Create tag Here... | t | done |
| `palette.safety_lost_pick` | palette | Lost Work: Cherry-pick | c | done |
| `palette.safety_lost_apply` | palette | Lost Work: Apply Changes to Working Tree | w | done |
| `palette.safety_lost_stash` | palette | Lost Work: Save Changes as stash | s | done |
| `palette.safety_lost_refresh` | palette | Lost Work: Scan Again |  | done |
| `palette.safety_next_pane` | palette | Reflog / Lost Work: Next Pane | Tab | done |
| `palette.safety_path_tree` | palette | Reflog / Lost Work: Path or Tree File List | v | done |
| `palette.safety_reset_panes` | palette | Reflog / Lost Work: Reset Pane Sizes |  | done |
| `palette.safety_reset_dialog` | palette | Dialog: Reset Position and Size |  | done |
| `palette.refresh_all` | palette | View: Refresh (fetch, pull requests, issues) | F5 | done |
| `palette.toggle_column_ref` | palette | View: Toggle Ref Column |  | done |
| `palette.toggle_column_graph` | palette | View: Toggle Graph Column |  | done |
| `palette.toggle_column_message` | palette | View: Toggle Message Column |  | done |
| `palette.toggle_column_author` | palette | View: Toggle Author Column |  | done |
| `palette.toggle_column_date` | palette | View: Toggle Date Column |  | done |
| `palette.toggle_column_changes` | palette | View: Toggle Changes Column |  | done |
| `palette.toggle_column_sha` | palette | View: Toggle SHA Column |  | done |
| `palette.log_column_chooser` | palette | View: Log: Choose the Columns to Show |  | done |
| `palette.open_diff` | palette | Diff: Open Diff for Selected File | Enter | done |
| `palette.close_diff` | palette | Diff: Close Diff View | Esc | done |
| `palette.next_hunk` | palette | Diff: Next Hunk | n | done |
| `palette.prev_hunk` | palette | Diff: Previous Hunk | p | done |
| `palette.stage_hunk` | palette | Diff: Stage Hunk Under Cursor | Space | done |
| `palette.unstage_hunk` | palette | Diff: Unstage Hunk Under Cursor | Space | done |
| `palette.select_lines` | palette | Diff: Select Lines (or clear the selection) | v | done |
| `palette.stage_lines` | palette | Diff: Stage Selected Lines | Enter | done |
| `palette.unstage_lines` | palette | Diff: Unstage Selected Lines | Enter | done |
| `palette.discard_hunk` | palette | Diff: Discard Hunk Under Cursor... | x | done |
| `palette.discard_lines` | palette | Diff: Discard Selected Lines... | X | done |
| `palette.copy_selected_text` | palette | Copy: Selected Text (drag over the text first) | Ctrl+C | done |
| `palette.copy_line` | palette | Copy: Line Under the Cursor (or the selected lines) | y | done |
| `palette.copy_hunk` | palette | Diff: Copy Hunk Under the Cursor |  | done |
| `palette.diff_mode_inline` | palette | Diff: Layout Inline (+/- in one column) | m | done |
| `palette.diff_mode_split` | palette | Diff: Layout Split (before and after) | m | done |
| `palette.toggle_diff_hunks_only` | palette | Diff: Toggle Hunks Only (whole file / only the changes) | H | done |
| `palette.files_open_menu` | palette | Files: Open Menu of the Row or Selection | . | done |
| `palette.files_select_all` | palette | Files: Select All |  | done |
| `palette.files_clear_selection` | palette | Files: Clear Selection |  | done |
| `palette.files_toggle_selection` | palette | Files: Toggle Selection of the Current Row |  | done |
| `palette.toggle_word_wrap` | palette | Diff: Toggle Word Wrap | w | done |
| `palette.diff_choose_encoding` | palette | Diff: Choose Encoding... | C | done |
| `palette.toggle_minimap` | palette | View: Toggle Minimap | M | done |
| `palette.toggle_diff_intraline` | palette | Diff: Toggle Changed Words Highlight |  | done |
| `palette.commit_column_set_off` | palette | View: Commit Column: Hide |  | done |
| `palette.commit_column_set_file` | palette | View: Commit Column: File History |  | done |
| `palette.commit_column_set_graph` | palette | View: Commit Column: All Commits |  | done |
| `palette.commit_column_focus` | palette | View: Focus the Commit Column |  | done |
| `palette.commit_column_widen` | palette | View: Widen the Commit Column |  | done |
| `palette.commit_column_narrow` | palette | View: Narrow the Commit Column |  | done |
| `palette.commit_column_menu` | palette | View: Commit Column: Menu of the Selected Row |  | done |
| `palette.commit_column_columns_menu` | palette | View: Commit Column: Choose the Columns |  | done |
| `palette.commit_column_toggle_shown_refs` | palette | View: Commit Column: Toggle Ref |  | done |
| `palette.commit_column_toggle_shown_graph` | palette | View: Commit Column: Toggle Graph |  | done |
| `palette.commit_column_toggle_shown_author` | palette | View: Commit Column: Toggle Author |  | done |
| `palette.commit_column_toggle_shown_date` | palette | View: Commit Column: Toggle Date |  | done |
| `palette.commit_column_toggle_shown_changes` | palette | View: Commit Column: Toggle Changes |  | done |
| `palette.commit_column_toggle_shown_sha` | palette | View: Commit Column: Toggle SHA |  | done |
| `palette.commit_column_show_show_in_log` | palette | View: Commit Column: Show the Selected Row in the Log |  | done |
| `palette.commit_column_show_diff` | palette | View: Commit Column: Show the Changes of the File at the Selected Row |  | done |
| `palette.commit_column_show_file` | palette | View: Commit Column: Show the File as It Was at the Selected Row |  | done |
| `palette.commit_column_show_blame` | palette | View: Commit Column: Blame the File at the Selected Row |  | done |
| `palette.editor_toggle_follow_selection` | palette | Editor: Toggle Follow Selection |  | done |
| `palette.image_edit_in` | palette | Image: Edit In... | O | done |
| `palette.image_edit_default` | palette | Image: Edit in Default Editor | o | done |
| `palette.open_with` | palette | File: Open With... | O | done |
| `palette.open_with_default` | palette | File: Open in Default App | o | done |
| `palette.ai_generate_stash_message` | palette | AI: Generate Stash Message |  | done |
| `palette.ai_insert_prompt_variable` | palette | AI: Insert Prompt Variable |  | done |
| `palette.ai_edit_profile` | palette | AI: Edit Profile... |  | done |
| `palette.ai_open_agent` | palette | AI: Open the Agent... |  | done |
| `palette.ai_explain_selected_commit` | palette | AI: Explain Selected Commit | Ctrl+G w | done |
| `palette.ai_split_selected_commit` | palette | AI: Split Selected Commit... |  | done |
| `palette.ai_explain_wip` | palette | AI: Explain Working Changes | Ctrl+G w | done |
| `palette.stage_guard_show_in_file` | palette | Sensitive Files: Show in File | S | done |
| `palette.composer_move_file` | palette | Composer: Move File to Commit... | m | done |
| `palette.blame` | palette | Diff: Blame |  | done |
| `palette.history` | palette | Diff: File History |  | done |
| `palette.file_view` | palette | Diff: File View |  | done |
| `palette.edit_in_working_directory` | palette | File: Edit in Working Directory | e | done |
| `palette.editor_menu_encoding` | palette | Editor: Change Encoding |  | done |
| `palette.editor_menu_reopen` | palette | Editor: Reopen with Encoding |  | done |
| `palette.editor_menu_convert` | palette | Editor: Convert to Encoding |  | done |
| `palette.editor_menu_line_endings` | palette | Editor: Convert Line Endings |  | done |
| `palette.editor_menu_indentation` | palette | Editor: Change Indentation |  | done |
| `palette.sequence_create_ai` | palette | Sequence: Create with AI... |  | done |
| `palette.search_settings` | palette | App: Search Settings... |  | done |
| `palette.keybindings` | palette | App: Keybindings... |  | done |
| `palette.agent_dismiss_pending` | palette | Agent: Dismiss Pending View |  | done |
| `palette.sequence_repo_review` | palette | Sequence: Review This Repository's Sequences |  | done |
| `palette.sequence_repo_trust` | palette | Sequence: Trust This Repository's Sequences |  | done |
| `palette.sequence_repo_ignore` | palette | Sequence: Ignore This Repository's Sequences |  | done |
| `palette.keybindings_reset_all` | palette | Keybindings: Reset All... |  | done |
| `palette.hosting_edit_linked_pr` | palette | Integrations: Edit Linked Pull Request on the Host |  | done |
| `palette.hosting_copy_linked_pr_url` | palette | Integrations: Copy Linked Pull Request URL |  | done |
| `palette.hosting_refresh_hosting` | palette | Integrations: Refresh Pull Requests and Issues |  | done |
| `palette.hosting_checkout_pull_request` | palette | Integrations: Check Out Pull Request... |  | done |
| `palette.hosting_open_commit_reference` | palette | Integrations: Open Commit Reference (#issue / !request)... |  | done |
| `palette.hosting_open_issue` | palette | Integrations: Open Issue... |  | done |
| `palette.hosting_review_pull_request` | palette | Hosting: Review Request... |  | done |
| `palette.hosting_push_for_review` | palette | Hosting: Push for Review... |  | done |
| `palette.hosting_edit_assignees` | palette | Hosting: Edit Assignees... |  | done |
| `palette.hosting_edit_reviewers` | palette | Hosting: Edit Reviewers... |  | done |
| `palette.hosting_edit_labels` | palette | Hosting: Edit Labels... |  | done |
| `palette.hosting_set_milestone` | palette | Hosting: Set Milestone... |  | done |
| `palette.hosting_close_issue` | palette | Local Issues: Close Issue... |  | done |
| `palette.hosting_reopen_issue` | palette | Local Issues: Reopen Issue... |  | done |
| `palette.hosting_open_in_obsidian` | palette | Local Issues: Open in Obsidian... |  | done |
| `palette.hosting_open_board` | palette | Issues: Open Board |  | done |
| `palette.hosting_create_obsidian_base` | palette | Local Issues: Create Obsidian Base |  | done |
| `palette.hosting_create_pull_request` | palette | Pull Requests: Create Pull Request... | n | done |
| `palette.hosting_create_issue` | palette | Hosting: New Issue... | n | done |
| `palette.hosting_search_pull_requests` | palette | Pull Requests: Search |  | done |
| `palette.hosting_choose_pull_request_filter` | palette | Pull Requests: Choose Filter (Open / Merged / All)... | v | done |
| `palette.hosting_choose_pull_provider` | palette | Pull Requests: Choose Provider... |  | done |
| `palette.hosting_choose_pull_repository` | palette | Pull Requests: Choose Repository... |  | done |
| `palette.hosting_unlink_pull_source` | palette | Pull Requests: Unlink Source (None) |  | done |
| `palette.hosting_choose_issue_provider` | palette | Issues: Choose Provider... |  | done |
| `palette.hosting_unlink_issue_source` | palette | Issues: Unlink Source (None) |  | done |
| `palette.hosting_unlink_profile` | palette | Integrations: Unlink Profile (Automatic) |  | done |
| `palette.hosting_choose_issue_repository` | palette | Issues: Choose Repository... |  | done |
| `palette.hosting_search_issues` | palette | Issues: Search |  | done |
| `palette.hosting_choose_issue_filter` | palette | Issues: Choose Filter... | v | done |
| `palette.hosting_edit_issue_query` | palette | Issues: Edit Query / Lists... |  | done |
| `palette.hosting_insert_issue_ref` | palette | Commit: Insert Issue Reference... |  | done |
| `palette.hosting_use_profile` | palette | Integrations: Use Profile for This Repository... |  | done |
| `palette.hosting_integrations_preferences` | palette | Integrations: Manage This Repository's Profile |  | done |
| `palette.hosting_connect_integration` | palette | Integrations: Connect Integration... |  | done |
| `palette.hosting_radar_options` | palette | Settings: Radar Options of a Profile... |  | done |
| `palette.trust_review` | palette | Integrations: Review security check |  | done |
| `palette.theme` | palette | App: Theme... |  | done |
| `palette.conflict_lists` | palette | Conflicts: Edit Base Branch Lists... |  | done |
| `palette.conflict_repo_page` | palette | Conflicts: Base Branches of This Repository... |  | done |
| `palette.launcher_create` | palette | Launcher: Create Shortcut |  | done |
| `palette.launcher_create_desktop` | palette | Launcher: Create Desktop Shortcut |  | done |
| `palette.launcher_remove` | palette | Launcher: Remove Shortcuts |  | done |
| `palette.launcher_alias_create` | palette | Launcher: Create Command Alias |  | done |
| `palette.launcher_alias_remove` | palette | Launcher: Remove Command Alias |  | done |
| `palette.mcp_suggest_port` | palette | MCP: Suggest a free port |  | done |
| `palette.launcher_path_add` | palette | Launcher: Add to PATH |  | done |
| `palette.launcher_path_remove` | palette | Launcher: Remove from PATH |  | done |
| `palette.launcher_folder_menu_install` | palette | Launcher: Install Open in GitPoulpi Menu |  | done |
| `palette.launcher_folder_menu_remove` | palette | Launcher: Remove Open in GitPoulpi Menu |  | done |
| `palette.launcher_become_primary` | palette | Launcher: Become the Primary Installation |  | done |
| `palette.launcher_remove_legacy` | palette | Launcher: Remove Legacy Launchers |  | done |
| `palette.launcher_forget_gone` | palette | Launcher: Forget Gone Installations |  | done |
| `settings.*` | settings | Settings: <setting> |  | done |
| `settings.ui.color_depth` | settings | Settings: ui color depth |  | terminal only: The colour depth of the terminal; a desktop window always has full colour. |
| `settings.ui.kitty_keyboard` | settings | Settings: ui kitty keyboard |  | terminal only: The kitty keyboard protocol is a way for a terminal to report keys. |
| `settings.ui.image_protocol` | settings | Settings: ui image protocol |  | terminal only: Which terminal graphics protocol draws inline images; a desktop window draws them itself. |
| `settings.ui.image_view_text_fallback` | settings | Settings: ui image view text fallback |  | terminal only: The text stand-in for images, for terminals that cannot draw them. |
| `settings.ui.text_cursor` | settings | Settings: ui text cursor |  | terminal only: The shape of the terminal's text cursor. |
| `settings.ui.mouse_enabled` | settings | Settings: ui mouse enabled |  | terminal only: Whether the terminal reports the mouse; a desktop window always has it. |
| `settings.ui.launch_terminal` | settings | Settings: ui launch terminal |  | terminal only: Which terminal the launcher starts the terminal UI in. |
| `settings.ui.relaunch_in_terminal` | settings | Settings: ui relaunch in terminal |  | terminal only: Restarting the terminal UI inside another terminal window. |
| `settings.ui.column_resize` | settings | Settings: ui column resize |  | terminal only: How a column boundary is grabbed in a terminal's character grid; a desktop window always draws a line in the gap. |
| `settings.ui.tab_dir_follow` | settings | Settings: ui tab dir follow |  | terminal only: Following the active tab's folder is the shell wrapper's cd on quit and a terminal pane; a desktop window has neither. |
| `flow.start.*` | flow | Flow: Start <type> |  | done |
| `flow.new_issue.*` | flow | Flow: New issue <type> |  | done |
| `jobs.*` | jobs | Jobs: Cancel <job> |  | done |
| `sequence.*` | sequence | Sequence: <name> |  | done |
