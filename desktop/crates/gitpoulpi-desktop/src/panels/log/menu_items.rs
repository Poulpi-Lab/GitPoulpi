//! The rows of a commit's context menu, as plain data: which rows a commit gets, in which order, and
//! which are disabled and why. The terminal UI's `commit_menu_entries` is the model (its rows and order,
//! without the glyphs); each row is a palette command, so a click, the keyboard and the palette end in
//! the same dispatcher.

use gitpoulpi_app::keymap;
use gitpoulpi_app::palette::vocab::log_menu::CommitField;
use gitpoulpi_app::palette::vocab::reword_ui::AmendScope;
use gitpoulpi_app::palette::vocab::rewrite_view::RewriteEntry;
use gitpoulpi_app::palette::{entry_shortcut, unavailable_reason, PaletteCommand, PaletteContext};
use gitpoulpi_core::domain::ResetMode;
use gitpoulpi_i18n::msg::{self, menu_log as m};

use crate::commands::catalog::entry_of;
use crate::commands::refs_ops::RefOp;
use crate::commands::{op_for, Command};
use crate::daemon::commit_ops::{field_label, FIELDS};
use crate::ref_target::RefTarget;

/// What a row does.
#[derive(Clone, Debug)]
pub enum Kind {
    /// Runs a command on the selected commit(s).
    Run(Command),
    /// A drill-in list of rows.
    Sub(Vec<Item>),
    /// A rule between two groups.
    Rule,
    /// One of a ref's own rows (a commit's per-ref submenus), run on that ref.
    Ref(Option<RefOp>, RefTarget),
    /// A checklist row: runs and leaves the menu open (the columns chooser's boxes).
    Keep(KeepFn),
    /// A row of a popup of its own (the columns chooser's fit rows): closes the menu, then runs.
    Call(KeepFn),
}

/// What a checklist row runs.
#[derive(Clone)]
pub struct KeepFn(pub RowRun);

/// What a checklist row runs.
pub type RowRun = std::rc::Rc<dyn Fn(&mut gpui_kit::Window, &mut gpui_kit::App)>;

impl std::fmt::Debug for KeepFn {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("KeepFn")
    }
}

impl Item {
    /// A row that closes the menu and then runs `run`.
    pub fn call(
        label: impl Into<String>,
        dim: bool,
        run: impl Fn(&mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
    ) -> Item {
        Item {
            kind: Kind::Call(KeepFn(std::rc::Rc::new(run))),
            ..Item::keep(label, dim, |_, _| {})
        }
    }

    /// A checklist row (`label` carries its box) that runs `run` and leaves the menu open. A `dim` row is
    /// listed grayed and cannot be picked, with no reason beside it.
    pub fn keep(
        label: impl Into<String>,
        dim: bool,
        run: impl Fn(&mut gpui_kit::Window, &mut gpui_kit::App) + 'static,
    ) -> Item {
        Item {
            label: label.into(),
            kind: Kind::Keep(KeepFn(std::rc::Rc::new(run))),
            danger: false,
            disabled: dim.then(String::new),
            shortcut: String::new(),
        }
    }
}

#[derive(Clone, Debug)]
pub struct Item {
    pub label: String,
    pub kind: Kind,
    /// Drawn in the danger colour (revert, hard reset).
    pub danger: bool,
    /// Why the row cannot run (shown beside it); `None` when it can.
    pub disabled: Option<String>,
    pub shortcut: String,
}

/// What the menu needs to know when it opens, a snapshot: a branch that moves under an open menu must
/// not relabel its rows.
#[derive(Clone, Debug)]
pub struct MenuCtx {
    /// The checked-out branch, or `HEAD` when detached.
    pub head: String,
    pub detached: bool,
    /// How many commits are selected in the Log (above one, only the multi-commit rows are offered).
    pub selected: usize,
    pub merge_commit: bool,
    /// The palette's availability facts, with a commit selected.
    pub palette: PaletteContext,
}

/// A row's text with its leading glyph, the terminal UI's `glyph_label` (the glyph is code, the text a message).
pub fn glyph(glyph: &str, text: impl std::fmt::Display) -> String {
    format!("{glyph} {text}")
}

/// Whether the terminal UI draws the command's binding at the right of its commit-menu row (`Entry::with_key`):
/// only these rows do, however many other commands have a chord.
fn shows_key(command: PaletteCommand) -> bool {
    use PaletteCommand as C;
    matches!(
        command,
        C::CherryPickSelectedCommit
            | C::RevertSelectedCommit
            | C::EditSelectedCommitMessage
            | C::AmendSelectedCommit(AmendScope::All)
            | C::AiExplainSelectedCommit
            | C::CopySelectedAsMermaid
            | C::ResetToSelectedCommit(ResetMode::Mixed)
    )
}

pub(super) fn row(label: impl Into<String>, command: PaletteCommand, ctx: &MenuCtx) -> Item {
    let command = Command::Palette(command);
    let disabled = if op_for(command).is_none() {
        // No log menu lists a terminal-only command (a test walks them all); the row says why if one did.
        Some(crate::commands::exec::why_no_op(command))
    } else {
        match command {
            Command::Palette(c) => unavailable_reason(c, ctx.palette).map(str::to_string),
            Command::Action(_) => None,
        }
    };
    let shortcut = match command {
        Command::Palette(c) if !shows_key(c) => String::new(),
        Command::Palette(c) => entry_of(c)
            .map(|e| entry_shortcut(&keymap::current(), e))
            .map(|s| s.replace(gitpoulpi_app::palette::BADGE_SUFFIX, ""))
            .unwrap_or_default(),
        Command::Action(_) => String::new(),
    };
    Item {
        label: label.into(),
        kind: Kind::Run(command),
        danger: false,
        disabled,
        shortcut,
    }
}

fn danger(mut item: Item) -> Item {
    item.danger = true;
    item
}

fn why(mut item: Item, reason: Option<&str>) -> Item {
    if let Some(r) = reason {
        item.disabled = Some(r.to_string());
    }
    item
}

pub(super) fn sub(label: impl Into<String>, items: Vec<Item>) -> Item {
    Item {
        label: label.into(),
        kind: Kind::Sub(items),
        danger: false,
        disabled: None,
        shortcut: String::new(),
    }
}

pub(super) fn rule() -> Item {
    Item {
        label: String::new(),
        kind: Kind::Rule,
        danger: false,
        disabled: None,
        shortcut: String::new(),
    }
}

/// A ref menu's rows as rows of the commit menu, each running on `target`: the per-ref submenu a commit's
/// menu ends with (the terminal UI's `ref_rows`, without its Reveal row, which the Log is already on).
pub fn ref_rows(items: Vec<crate::ref_menu::Item>, target: &RefTarget) -> Vec<Item> {
    use crate::ref_menu::Item as R;
    // The Log's menus leave out the Reveal row (the Log is already there) and the stash's Show row (the
    // terminal UI's Log menu of a stash is Pop, Apply, Drop), with the rule that followed them.
    let mut items: Vec<R> = items
        .into_iter()
        .filter(|i| {
            !matches!(
                i,
                R::Action {
                    op: Some(RefOp::Reveal | RefOp::StashShow),
                    ..
                }
            )
        })
        .collect();
    while matches!(items.first(), Some(R::Separator)) {
        items.remove(0);
    }
    items
        .into_iter()
        .map(|item| match item {
            R::Action {
                label,
                op,
                disabled,
                danger,
                key,
            } => Item {
                disabled,
                kind: Kind::Ref(op, target.clone()),
                label,
                danger,
                shortcut: key.unwrap_or_default(),
            },
            R::Submenu { label, items } => sub(label, ref_rows(items, target)),
            R::Separator => rule(),
        })
        .collect()
}

/// `items` followed by a rule and one submenu per ref (`refs`: name and the ref's own rows).
pub fn with_ref_submenus(mut items: Vec<Item>, refs: Vec<(String, Vec<Item>)>) -> Vec<Item> {
    if !refs.is_empty() {
        items.push(rule());
        items.extend(refs.into_iter().map(|(name, rows)| sub(name, rows)));
    }
    items
}

/// The commit column's menu: what the file view beside it can do at the commit, then the Log's own rows.
pub fn with_column_rows(items: Vec<Item>, ctx: &MenuCtx) -> Vec<Item> {
    use gitpoulpi_app::palette::vocab::commit_column::ColumnCmd;
    use gitpoulpi_app::palette::vocab::log_menu::ColumnOp;
    let mut out: Vec<Item> = ColumnOp::ALL
        .into_iter()
        .map(|op| {
            row(
                op.label(),
                PaletteCommand::CommitColumn(ColumnCmd::Show(op)),
                ctx,
            )
        })
        .collect();
    out.push(rule());
    out.extend(items);
    out
}

fn copy_label(field: CommitField) -> String {
    let label = field_label(field);
    let mut chars = label.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// The rows for one commit (or for a multi-selection): the terminal UI's `commit_menu_entries`, glyphs, keys and
/// build-feature gates included.
pub fn build(ctx: &MenuCtx) -> Vec<Item> {
    use gitpoulpi_app::features::{HISTORY_REWRITE, MERMAID, WORKTREE};
    use PaletteCommand as C;
    let head = ctx.head.as_str();
    if ctx.selected > 1 {
        let mut many = vec![row(
            glyph("\u{2295}", m::cherry_pick_many(ctx.selected, head)),
            C::CherryPickSelectedCommit,
            ctx,
        )];
        many[0].shortcut.clear();
        if HISTORY_REWRITE {
            many.push(sub(
                glyph("\u{21BB}", m::REWRITE_HISTORY.get()),
                vec![
                    row(
                        m::REWRITE_SELECTED.get(),
                        C::Rewrite(RewriteEntry::SelectedCommits),
                        ctx,
                    ),
                    row(
                        m::REWRITE_WORKBENCH.get(),
                        C::Rewrite(RewriteEntry::Workbench),
                        ctx,
                    ),
                ],
            ));
        }
        if MERMAID {
            many.push(row(
                glyph("\u{2398}", msg::mermaid::MENU_COPY.get()),
                C::CopySelectedAsMermaid,
                ctx,
            ));
        }
        return many;
    }
    let merge = ctx.merge_commit;
    let merge_reason = m::MERGE_NO_PATCH.get();
    let split_reason = msg::split_ui::REFUSE_MERGE_COMMIT.get();
    let mut items = vec![
        row(
            glyph("\u{2295}", m::cherry_pick_onto(head)),
            C::CherryPickSelectedCommit,
            ctx,
        ),
        danger(row(
            glyph("\u{21BA}", m::REVERT.get()),
            C::RevertSelectedCommit,
            ctx,
        )),
        sub(
            glyph("\u{2190}", m::reset_to(head)),
            vec![
                row(
                    m::RESET_SOFT.get(),
                    C::ResetToSelectedCommit(ResetMode::Soft),
                    ctx,
                ),
                row(
                    m::RESET_MIXED.get(),
                    C::ResetToSelectedCommit(ResetMode::Mixed),
                    ctx,
                ),
                danger(row(
                    m::RESET_HARD.get(),
                    C::ResetToSelectedCommit(ResetMode::Hard),
                    ctx,
                )),
            ],
        ),
        row(
            glyph("\u{270E}", m::EDIT_MESSAGE.get()),
            C::EditSelectedCommitMessage,
            ctx,
        ),
        row(
            glyph("\u{2710}", m::AMEND.get()),
            C::AmendSelectedCommit(AmendScope::All),
            ctx,
        ),
        why(
            row(
                glyph("\u{25D1}", m::SPLIT_COMMIT.get()),
                C::SplitSelectedCommit,
                ctx,
            ),
            merge.then_some(split_reason),
        ),
        why(
            row(
                glyph("\u{25C8}", m::REBASE_HERE.get()),
                C::InteractiveRebaseFromSelectedCommit,
                ctx,
            ),
            merge.then_some(merge_reason),
        ),
        rule(),
        row(
            glyph("\u{21B3}", m::CREATE_BRANCH_HERE.get()),
            C::CreateBranchAtSelectedCommit,
            ctx,
        ),
        row(
            glyph("\u{25C7}", m::CREATE_TAG_HERE.get()),
            C::CreateTagAtSelectedCommit,
            ctx,
        ),
        row(
            glyph("\u{25C7}", m::CREATE_ANNOTATED_TAG_HERE.get()),
            C::CreateAnnotatedTagAtSelectedCommit,
            ctx,
        ),
        row(
            glyph("\u{2713}", m::CHECKOUT_COMMIT.get()),
            C::CheckoutSelectedCommit,
            ctx,
        ),
    ];
    if WORKTREE {
        items.push(row(
            glyph("\u{229E}", m::CREATE_WORKTREE_HERE.get()),
            C::CreateWorktreeAtSelectedCommit,
            ctx,
        ));
    }
    items.extend([
        why(
            row(
                m::PATCH_FROM_COMMIT.get(),
                C::CreatePatchAtSelectedCommit,
                ctx,
            ),
            merge.then_some(merge_reason),
        ),
        why(
            row(
                m::patch_to_head(head),
                C::CreatePatchFromSelectedCommitToHead,
                ctx,
            ),
            if merge {
                Some(merge_reason)
            } else if ctx.detached {
                Some(m::HEAD_DETACHED.get())
            } else {
                None
            },
        ),
        rule(),
        row(
            glyph("\u{21BA}", msg::undo_safety::LOST_MENU_ROW.get()),
            C::LostCommits,
            ctx,
        ),
        row(
            glyph("\u{2398}", m::COPY_COMMIT_LINK.get()),
            C::CopySelectedCommitLink,
            ctx,
        ),
        sub(
            glyph("\u{2398}", msg::menu_ref::COPY.get()),
            FIELDS
                .iter()
                .map(|f| row(copy_label(*f), C::CopyCommitField(*f), ctx))
                .chain(MERMAID.then(rule))
                .chain(
                    MERMAID
                        .then(|| row(msg::mermaid::MENU_COPY.get(), C::CopySelectedAsMermaid, ctx)),
                )
                .collect(),
        ),
    ]);
    if HISTORY_REWRITE {
        // Right below Split commit and the rebase row, before the create-at-this-commit group.
        let at = items
            .iter()
            .position(|i| matches!(i.kind, Kind::Rule))
            .unwrap_or(items.len());
        items.insert(
            at,
            sub(
                glyph("\u{21BB}", m::REWRITE_HISTORY.get()),
                vec![
                    row(
                        m::REWRITE_FROM_HERE.get(),
                        C::Rewrite(RewriteEntry::FromSelectedCommit),
                        ctx,
                    ),
                    row(
                        m::REWRITE_WORKBENCH.get(),
                        C::Rewrite(RewriteEntry::Workbench),
                        ctx,
                    ),
                ],
            ),
        );
    }
    if ctx.palette.ai_enabled {
        // After Edit commit message: both are about the commit's story.
        items.insert(
            4,
            row(
                glyph("\u{2726}", m::EXPLAIN_CHANGES_AI.get()),
                C::AiExplainSelectedCommit,
                ctx,
            ),
        );
        items.insert(
            5,
            why(
                row(
                    glyph("\u{2726}", m::SPLIT_COMMIT_AI.get()),
                    C::AiSplitSelectedCommit,
                    ctx,
                ),
                merge.then_some(split_reason),
            ),
        );
    }
    items
}

/// The WIP row's menu: a patch of the working changes, apply a patch, then the whole-tree actions.
pub fn build_wip(ctx: &MenuCtx) -> Vec<Item> {
    use PaletteCommand as C;
    let mut items = vec![
        row(m::WIP_PATCH.get(), C::CreatePatchFromWip, ctx),
        row(m::APPLY_PATCH.get(), C::ApplyPatch, ctx),
        rule(),
        row(m::STASH_ALL.get(), C::StashPush, ctx),
        row(m::STAGE_ALL.get(), C::StageAll, ctx),
        danger(row(m::DISCARD_ALL.get(), C::DiscardAllChanges, ctx)),
    ];
    if ctx.palette.ai_enabled {
        items.insert(
            0,
            row(
                glyph("\u{2726}", m::EXPLAIN_CHANGES_AI.get()),
                C::AiExplainWip,
                ctx,
            ),
        );
        items.insert(
            1,
            row(
                glyph("\u{2726}", m::COMPOSE_COMMITS_AI.get()),
                C::AiComposeCommits,
                ctx,
            ),
        );
    }
    items
}

/// The rows that can be picked (rules left out): what the keyboard walks.
pub fn is_row(item: &Item) -> bool {
    !matches!(item.kind, Kind::Rule)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ctx(selected: usize) -> MenuCtx {
        MenuCtx {
            head: "main".into(),
            detached: false,
            selected,
            merge_commit: false,
            palette: PaletteContext {
                selected_commit: true,
                ..PaletteContext::default()
            },
        }
    }

    fn labels(items: &[Item]) -> Vec<String> {
        items
            .iter()
            .filter(|i| is_row(i))
            .map(|i| i.label.clone())
            .collect()
    }

    #[test]
    fn a_commit_gets_the_terminal_uis_rows_in_its_order() {
        let items = build(&ctx(1));
        let got = labels(&items);
        assert_eq!(got[0], glyph("\u{2295}", m::cherry_pick_onto("main")));
        assert_eq!(got[1], glyph("\u{21BA}", m::REVERT.get()));
        assert_eq!(got[2], glyph("\u{2190}", m::reset_to("main")));
        let create = got
            .iter()
            .position(|l| *l == glyph("\u{21B3}", m::CREATE_BRANCH_HERE.get()))
            .unwrap();
        let checkout = got
            .iter()
            .position(|l| *l == glyph("\u{2713}", m::CHECKOUT_COMMIT.get()))
            .unwrap();
        assert!(create < checkout, "{got:?}");
        assert_eq!(
            got.last().unwrap(),
            &glyph("\u{2398}", msg::menu_ref::COPY.get())
        );
        assert!(items.iter().any(|i| matches!(i.kind, Kind::Rule)));
    }

    #[test]
    fn a_reset_is_a_submenu_of_soft_mixed_and_a_dangerous_hard() {
        let items = build(&ctx(1));
        let Kind::Sub(modes) = &items[2].kind else {
            panic!("reset is a submenu");
        };
        assert_eq!(modes.len(), 3);
        assert!(!modes[0].danger && !modes[1].danger && modes[2].danger);
        assert!(items[1].danger, "revert is dangerous");
    }

    #[test]
    fn several_selected_commits_offer_only_the_multi_commit_rows() {
        let items = build(&ctx(3));
        let got = labels(&items);
        assert_eq!(got[0], glyph("\u{2295}", m::cherry_pick_many(3, "main")));
        assert!(!got.contains(&glyph("\u{21BA}", m::REVERT.get())));
        assert_eq!(got.len(), 3);
    }

    #[test]
    fn a_merge_commit_cannot_become_a_patch() {
        let mut c = ctx(1);
        c.merge_commit = true;
        let items = build(&c);
        let patch = items
            .iter()
            .find(|i| i.label == m::PATCH_FROM_COMMIT.get())
            .unwrap();
        assert_eq!(patch.disabled.as_deref(), Some(m::MERGE_NO_PATCH.get()));
    }
}
