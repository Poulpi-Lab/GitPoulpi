//! A ref pill's menu: the ref's rows and the pointed commit's rows in one list, grouped by kind, and a
//! submenu per other ref on the commit (the terminal UI's `pill_menu`). The ref rows come from the ref menu
//! (`Kind::Ref`, run on the ref), the commit rows from the commit menu, so a row means the same thing in
//! both places.

use gitpoulpi_app::palette::vocab::log_menu::CommitField;
use gitpoulpi_app::palette::vocab::ref_menu::RefField;
use gitpoulpi_app::palette::PaletteCommand as C;
use gitpoulpi_i18n::msg::{menu_log, menu_pill as m, menu_ref};

use super::menu_items::{build, g, ref_rows, row, rule, sub, Item, Kind, MenuCtx};
use crate::commands::refs_ops::RefOp;
use crate::commands::repo_ops::RepoOp;
use crate::commands::Command;
use crate::ref_target::RefTarget;

fn take_ref(rows: &mut Vec<Item>, want: impl Fn(RefOp) -> bool) -> Option<Item> {
    let at = rows
        .iter()
        .position(|i| matches!(i.kind, Kind::Ref(Some(op), _) if want(op)))?;
    Some(rows.remove(at))
}

/// Like [`take_ref`], and a grayed row (no op, a reason) whose label contains `hint` counts too: the
/// terminal UI's `take(.., disabled_hint)`, so a fast-forward or pull request row that cannot run keeps
/// its place in the menu with its reason.
fn take_ref_or_off(rows: &mut Vec<Item>, want: impl Fn(RefOp) -> bool, hint: &str) -> Option<Item> {
    let at = rows.iter().position(|i| match i.kind {
        Kind::Ref(Some(op), _) => want(op),
        Kind::Ref(None, _) => i.disabled.is_some() && i.label.contains(hint),
        _ => false,
    })?;
    Some(rows.remove(at))
}

fn take_cmd(rows: &mut Vec<Item>, want: C) -> Option<Item> {
    let at = rows
        .iter()
        .position(|i| matches!(i.kind, Kind::Run(Command::Palette(c)) if c == want))?;
    Some(rows.remove(at))
}

fn take_sub(rows: &mut Vec<Item>, label: &str) -> Option<Vec<Item>> {
    let at = rows
        .iter()
        .position(|i| matches!(i.kind, Kind::Sub(_)) && i.label.contains(label))?;
    match rows.remove(at).kind {
        Kind::Sub(items) => Some(items),
        _ => None,
    }
}

/// Pushes the rows that exist, then a rule (when any did).
fn group(out: &mut Vec<Item>, rows: Vec<Option<Item>>) {
    let rows: Vec<Item> = rows.into_iter().flatten().collect();
    if !rows.is_empty() {
        out.extend(rows);
        out.push(rule());
    }
}

/// A submenu of the rows that exist, then a rule; nothing when none did.
fn group_sub(out: &mut Vec<Item>, label: String, rows: Vec<Option<Item>>) {
    let rows: Vec<Item> = rows.into_iter().flatten().collect();
    if !rows.is_empty() {
        out.push(sub(label, rows));
        out.push(rule());
    }
}

fn is_rule(item: &Item) -> bool {
    matches!(item.kind, Kind::Rule)
}

/// The menu of the pill of `target` on the commit `ctx` describes. `ref_items` are the ref's own rows
/// (`ref_menu::items_for`), `others` the other refs of the commit, one submenu each.
pub fn build_pill(
    ctx: &MenuCtx,
    target: &RefTarget,
    ref_items: Vec<crate::ref_menu::Item>,
    others: Vec<(String, Vec<Item>)>,
) -> Vec<Item> {
    let head = ctx.head.as_str();
    let mut r: Vec<Item> = ref_rows(ref_items, target)
        .into_iter()
        .filter(|i| !is_rule(i))
        .collect();
    let mut c: Vec<Item> = build(&MenuCtx {
        selected: 1,
        ..ctx.clone()
    })
    .into_iter()
    .filter(|i| !is_rule(i))
    .collect();
    let rr = |op: RefOp| move |o: RefOp| o == op;
    let mut out: Vec<Item> = Vec::new();

    // Sync.
    group(
        &mut out,
        vec![
            take_ref(&mut r, rr(RefOp::Repo(RepoOp::BranchPull))),
            take_ref(&mut r, rr(RefOp::Repo(RepoOp::BranchPush))),
            take_ref(&mut r, rr(RefOp::SetUpstream)),
            take_ref(&mut r, rr(RefOp::Repo(RepoOp::BranchFetch))),
        ],
    );
    // Check out: the ref, and the commit itself.
    group_sub(
        &mut out,
        m::CHECKOUT.get().to_string(),
        vec![
            take_ref(&mut r, rr(RefOp::Checkout)),
            take_cmd(&mut c, C::CheckoutSelectedCommit),
        ],
    );
    // Merge, rebase, fast-forward.
    group(
        &mut out,
        vec![
            take_ref(&mut r, rr(RefOp::Merge)),
            take_ref(&mut r, rr(RefOp::Rebase)),
            take_ref_or_off(
                &mut r,
                rr(RefOp::FastForwardToCurrent),
                m::HINT_FAST_FORWARD.get(),
            ),
            take_ref_or_off(
                &mut r,
                rr(RefOp::FastForwardCurrentToThis),
                m::HINT_FAST_FORWARD.get(),
            ),
        ],
    );
    // Worktree from this ref / this commit.
    group_sub(
        &mut out,
        m::WORKTREE_FROM.get().to_string(),
        vec![
            take_ref(&mut r, rr(RefOp::Repo(RepoOp::WorktreeFromRef))),
            take_cmd(&mut c, C::CreateWorktreeAtSelectedCommit),
        ],
    );
    // The commit's history rows.
    let reset = take_sub(&mut c, &menu_log::reset_to(head)).map(|items| {
        let mut it = sub(menu_log::reset_to(head), items);
        it.disabled = None;
        it
    });
    group(
        &mut out,
        vec![
            take_cmd(&mut c, C::CreateBranchAtSelectedCommit),
            reset,
            take_cmd(&mut c, C::EditSelectedCommitMessage),
            take_cmd(
                &mut c,
                C::AmendSelectedCommit(gitpoulpi_app::palette::vocab::reword_ui::AmendScope::All),
            ),
            take_cmd(&mut c, C::RevertSelectedCommit),
            take_cmd(&mut c, C::CherryPickSelectedCommit),
            take_cmd(&mut c, C::InteractiveRebaseFromSelectedCommit),
        ],
    );
    // AI (only offered while AI is on).
    group(
        &mut out,
        vec![
            take_cmd(&mut c, C::AiExplainSelectedCommit),
            take_cmd(&mut c, C::AiSplitSelectedCommit),
        ],
    );
    // Start a pull request.
    group(
        &mut out,
        vec![take_ref_or_off(
            &mut r,
            rr(RefOp::StartPullRequest),
            m::HINT_START_PR.get(),
        )],
    );
    group(
        &mut out,
        vec![Some(row(menu_log::APPLY_PATCH.get(), C::ApplyPatch, ctx))],
    );
    // Rename / delete, and what else is specific to this kind of ref (a tag's push, annotate, delete).
    let rename = take_ref(&mut r, rr(RefOp::Rename));
    let delete = take_ref(&mut r, rr(RefOp::DeleteSelected));
    let delete_remote = take_ref(&mut r, rr(RefOp::DeleteRemoteBranch));
    let delete_both = take_ref(&mut r, rr(RefOp::DeleteBranchAndRemote));
    let hide = take_ref(&mut r, rr(RefOp::ToggleHide));
    let solo = take_ref(&mut r, rr(RefOp::ToggleSolo));
    // The ref menu's Copy submenu carries its glyph in its label: matched as the terminal UI's
    // `take_submenu` does, by what the label contains.
    let copy_name = take_sub(&mut r, menu_ref::COPY.get());
    let branch_link = take_ref(&mut r, rr(RefOp::CopyBranchLink));
    let mut edits = vec![rename, delete, delete_remote, delete_both];
    edits.extend(std::mem::take(&mut r).into_iter().map(Some));
    group(&mut out, edits);
    // Copy rows, links, patches.
    let mut copies = copy_name.unwrap_or_default();
    copies.push(rule());
    copies.extend(take_sub(&mut c, menu_ref::COPY.get()).unwrap_or_default());
    group(
        &mut out,
        vec![
            Some(g(
                "\u{2398}",
                Item {
                    kind: Kind::Ref(Some(RefOp::Copy(RefField::Name)), target.clone()),
                    ..plain(m::COPY_BRANCH_NAME.get())
                },
            )),
            Some(g(
                "\u{2398}",
                row(
                    m::COPY_COMMIT_SHA.get(),
                    C::CopyCommitField(CommitField::LongSha),
                    ctx,
                ),
            )),
            branch_link,
            take_cmd(&mut c, C::CopySelectedCommitLink),
            take_cmd(&mut c, C::CreatePatchAtSelectedCommit),
            take_cmd(&mut c, C::CreatePatchFromSelectedCommitToHead),
            Some(g("\u{2398}", sub(m::COPY_MORE.get().to_string(), copies))),
        ],
    );
    group(&mut out, vec![hide, solo]);
    group(
        &mut out,
        vec![
            take_cmd(&mut c, C::CreateTagAtSelectedCommit),
            take_cmd(&mut c, C::CreateAnnotatedTagAtSelectedCommit),
        ],
    );
    // The other refs of the commit, one submenu each.
    if !others.is_empty() {
        out.extend(others.into_iter().map(|(name, rows)| sub(name, rows)));
    }
    // No rule leads, trails or doubles.
    let mut clean: Vec<Item> = Vec::new();
    for item in out {
        if is_rule(&item) && clean.last().is_none_or(is_rule) {
            continue;
        }
        clean.push(item);
    }
    while clean.last().is_some_and(is_rule) {
        clean.pop();
    }
    clean
}

/// A bare row to build on.
fn plain(label: &str) -> Item {
    Item {
        label: label.to_string(),
        kind: Kind::Rule,
        danger: false,
        disabled: None,
        shortcut: String::new(),
        glyph: None,
    }
}
