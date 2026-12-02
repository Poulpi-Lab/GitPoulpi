//! The Kanban board in the window: opening it from the ISSUES section, what its events do (a card's
//! conversation, the New issue form in a column, the status line) and the commands of the `Board:` palette
//! rows. The board stays parked while one of its cards is read, and Back returns to it.

use gitpoulpi_app::palette::vocab::board::{BoardAvail, BoardCmd};
use gitpoulpi_i18n::msg;
use gpui_kit::{AppContext as _, Context, Entity, Focusable as _, Window};

use super::{Center, Workspace};
use crate::hosting::board::BoardTarget;
use crate::panels::board::{BoardEvent, BoardView};

impl Workspace {
    /// Opens the board of the ISSUES source in the centre, in place of the Log.
    pub fn open_board(&mut self, target: BoardTarget, window: &mut Window, cx: &mut Context<Self>) {
        if self.view_open() {
            // The merge view or the editor may hold unsaved work: it is closed on purpose, never hidden.
            self.say(msg::desktop::CLOSE_THE_VIEW_FIRST.get(), cx);
            return;
        }
        let factory = self.refs.read(cx).hosting().read(cx).ui().factory();
        let view = cx.new(|cx| BoardView::new(target, factory, window, cx));
        let sub = cx.subscribe_in(
            &view,
            window,
            |this, _, ev: &BoardEvent, window, cx| match ev {
                BoardEvent::Close => this.close_board(window, cx),
                BoardEvent::Say(text) => this.say(text.clone(), cx),
                BoardEvent::Item(target) => {
                    // What `#7` means in the card's text: the repository's linked sources (the terminal's
                    // `token_bases`).
                    let mut target = (**target).clone();
                    target.bases = this.refs.read(cx).hosting().read(cx).ui().ref_context();
                    this.open_item(target, window, cx)
                }
                BoardEvent::NewIssue(seed, at) => {
                    let (seed, at) = ((**seed).clone(), at.clone());
                    let board = this.board.as_ref().map(|(v, _)| v.downgrade());
                    let hosting = this.refs.read(cx).hosting().clone();
                    hosting.update(cx, |h, cx| {
                        h.create_issue_in(
                            seed,
                            at,
                            std::rc::Rc::new(move |cx| {
                                if let Some(board) = &board {
                                    let _ = board.update(cx, |b, cx| b.refresh(cx));
                                }
                            }),
                            window,
                            cx,
                        )
                    });
                }
            },
        );
        let focus = view.read(cx).focus_handle(cx);
        self.item = None;
        self.review = None;
        self.board = Some((view, sub));
        self.center = Center::Board;
        window.defer(cx, move |window, cx| focus.focus(window, cx));
        cx.notify();
    }

    /// Closes the board and goes back to the Log.
    pub fn close_board(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.board.take().is_some() {
            self.item = None;
            self.review = None;
            self.center = Center::Log;
            self.log.read(cx).focus_handle(cx).focus(window, cx);
            cx.notify();
        }
    }

    /// The open board, for tests and the window.
    pub fn board(&self) -> Option<&Entity<BoardView>> {
        self.board.as_ref().map(|(view, _)| view)
    }

    /// The board is on screen.
    pub fn board_is_open(&self) -> bool {
        self.center == Center::Board
    }

    /// What the palette needs to know about the open board (`None`: none is on screen).
    pub(crate) fn board_facts(&self, cx: &gpui_kit::App) -> Option<BoardAvail> {
        self.board
            .as_ref()
            .filter(|_| self.center == Center::Board)
            .map(|(v, _)| v.read(cx).avail())
    }

    pub(crate) fn run_board_cmd(
        &mut self,
        cmd: BoardCmd,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.board.as_ref().map(|(v, _)| v.clone()) {
            Some(view) if self.center == Center::Board => {
                view.update(cx, |v, cx| v.run_cmd(cmd, window, cx));
            }
            _ => self.say(msg::board::WHY_NO_VIEW.get(), cx),
        }
    }
}
