//! The Log's hover tooltips, one per cell like the terminal UI's: Message shows the whole message, Author
//! the name and the email, Date the full timestamp, SHA the whole hash, Changes the full statistic line,
//! Ref the ref's name (one ref) or every ref of the commit (the `+N` chip). The Graph column has none.

use std::cell::{Cell, RefCell};

use gitpoulpi_app::dates::DateSettings;
use gitpoulpi_core::domain::{CommitNode, CommitStat};
use gitpoulpi_i18n::msg::log_draw as m;
use gpui_kit::StatefulInteractiveElement;

/// What each cell of a commit row says when the pointer rests on it.
#[derive(Clone, Default)]
pub struct CellTips {
    pub message: Option<String>,
    pub author: Option<String>,
    pub date: Option<String>,
    pub sha: Option<String>,
    pub changes: Option<String>,
}

/// The tooltips of the cells of `node`.
pub fn for_commit(node: &CommitNode, dates: &DateSettings, stat: Option<&CommitStat>) -> CellTips {
    let non_empty = |s: String| (!s.trim().is_empty()).then_some(s);
    CellTips {
        message: non_empty(node.message.trim_end().to_string()),
        author: non_empty(format!("{} <{}>", node.author_name, node.author_email)),
        date: Some(dates.format_verbose(node.timestamp)),
        sha: Some(node.id.to_hex()),
        changes: stat.map(changes_line),
    }
}

/// `3 files changed, 12 insertions, 4 deletions`.
pub fn changes_line(stat: &CommitStat) -> String {
    m::changes_tooltip(
        m::changes_files(u64::from(stat.files)),
        m::changes_insertions(u64::from(stat.insertions)),
        m::changes_deletions(u64::from(stat.deletions)),
    )
}

thread_local! {
    /// The text of the last tooltip that was asked for (tests read it: a tooltip is built when the pointer
    /// has rested on its cell). Per thread, so per window test: tooltips are built on the thread that runs
    /// the window (the UI thread, or the test's own), and a shared record let a hover test running beside
    /// another in the same binary read the other's tooltip.
    static LAST: RefCell<Option<String>> = const { RefCell::new(None) };
    /// Whether the last author tooltip asked for showed the avatar (tests read it), per thread as [`LAST`].
    static LAST_AVATAR: Cell<Option<bool>> = const { Cell::new(None) };
}

fn set_last(text: &str) {
    LAST.with(|l| *l.borrow_mut() = Some(text.to_string()));
}

/// The last tooltip text shown on this thread.
pub fn last_shown() -> Option<String> {
    LAST.with(|l| l.borrow().clone())
}

/// Forgets the last tooltip text.
pub fn forget_last() {
    LAST.with(|l| *l.borrow_mut() = None);
}

/// Records that a tooltip `text` was asked for (what [`last_shown`] reads).
pub(crate) fn note(text: &str) {
    set_last(text);
}

/// Gives `el` the tooltip `text`.
pub(crate) fn with_tip<E: StatefulInteractiveElement>(el: E, text: String) -> E {
    el.tooltip(move |window, cx| {
        set_last(&text);
        crate::util::tip::guard(
            crate::util::tip::tooltip(text.clone()).build(window, cx),
            window,
            cx,
        )
    })
}

/// The author whose avatar an author tooltip shows (`ui.author_tooltip_avatar`).
pub struct AuthorPic {
    pub name: String,
    pub email: String,
    pub sha: String,
    pub fallback: gitpoulpi_config::AvatarFallback,
    pub pictures: std::sync::Arc<super::pictures::Pictures>,
}

/// Whether the last author tooltip showed the avatar (`None`: none was asked for).
pub fn last_author_avatar() -> Option<bool> {
    LAST_AVATAR.with(Cell::get)
}

/// The author's tooltip: the text alone, or with `pic` the avatar beside it.
pub(crate) fn with_author_tip<E: StatefulInteractiveElement>(
    el: E,
    text: String,
    pic: Option<AuthorPic>,
) -> E {
    let Some(pic) = pic else {
        return with_author_text_tip(el, text);
    };
    let pic = std::rc::Rc::new(pic);
    el.tooltip(move |window, cx| {
        set_last(&text);
        LAST_AVATAR.with(|a| a.set(Some(true)));
        let (text, pic) = (text.clone(), pic.clone());
        let tip = crate::util::tip::element(move |_, cx| {
            use gpui_kit::{ParentElement as _, Styled as _};
            let skin = cx.global::<crate::theme::Skin>().clone();
            gpui_kit::component::h_flex()
                .gap(crate::zoom::zpx(8.0))
                .items_center()
                .child(super::avatar::avatar(
                    &super::avatar::Who {
                        name: &pic.name,
                        email: &pic.email,
                        sha: &pic.sha,
                    },
                    9100,
                    pic.fallback,
                    crate::zoom::scale(32.0),
                    &skin,
                    &pic.pictures,
                ))
                .child(gpui_kit::div().child(text.clone()))
        })
        .build(window, cx);
        crate::util::tip::guard(tip, window, cx)
    })
}

/// [`with_tip`] for the author's text alone, noting that no avatar was shown.
fn with_author_text_tip<E: StatefulInteractiveElement>(el: E, text: String) -> E {
    el.tooltip(move |window, cx| {
        set_last(&text);
        LAST_AVATAR.with(|a| a.set(Some(false)));
        crate::util::tip::guard(
            crate::util::tip::tooltip(text.clone()).build(window, cx),
            window,
            cx,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_core::domain::Oid;

    #[test]
    fn each_cell_says_the_whole_of_what_it_shows() {
        let node = CommitNode {
            id: Oid([0xab; 20]),
            parents: vec![],
            summary: "fix".into(),
            message: "fix\n\nthe long body\n".into(),
            author_name: "Ada".into(),
            author_email: "ada@example.org".into(),
            timestamp: 1_700_000_000,
            refs: vec![],
        };
        let dates = DateSettings::default();
        let stat = CommitStat {
            id: node.id,
            files: 2,
            insertions: 5,
            deletions: 1,
        };
        let tips = for_commit(&node, &dates, Some(&stat));
        assert_eq!(tips.message.as_deref(), Some("fix\n\nthe long body"));
        assert_eq!(tips.author.as_deref(), Some("Ada <ada@example.org>"));
        assert_eq!(tips.sha.as_deref(), Some(node.id.to_hex().as_str()));
        assert_eq!(
            tips.date.as_deref(),
            Some(dates.format_verbose(1_700_000_000).as_str())
        );
        assert_eq!(tips.changes.as_deref(), Some(changes_line(&stat).as_str()));
        assert!(changes_line(&stat).contains("2 files changed"));
        assert!(for_commit(&node, &dates, None).changes.is_none());
    }
}
