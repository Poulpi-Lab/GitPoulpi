//! The action the Radar carried to this repository's tab: it waits here until the refs or the host's lists
//! are in, runs once, and is dropped when it is older than [`FRESH_FOR`] (the tab it was meant for never
//! came). Checking a request out and revealing a row are done here; the worktree form and the new-branch
//! prompt are the window's, so they go up as [`HostingEvent::Carried`].

use std::time::{Duration, Instant};

use gitpoulpi_i18n::msg;
use gitpoulpi_link::hosting_rows::HostingList;
use gitpoulpi_link::radar::pending::Pending;
use gpui_kit::Context;

use super::{HostingEvent, HostingSections};
use crate::hosting::carry::{needs, Needs, Reveal};

/// A carried action older than this is dropped.
pub const FRESH_FOR: Duration = Duration::from_secs(20);

impl HostingSections {
    /// Takes an action of the Radar; it runs now when what it needs is in, else on the answer that brings it.
    pub fn carry(&mut self, action: Pending, cx: &mut Context<Self>) {
        self.carried = Some((action, Instant::now()));
        self.run_carried(cx);
    }

    /// Whether an action still waits.
    pub fn carrying(&self) -> bool {
        self.carried.is_some()
    }

    pub(super) fn run_carried(&mut self, cx: &mut Context<Self>) {
        let Some((action, at)) = self.carried.clone() else {
            return;
        };
        if at.elapsed() > FRESH_FOR {
            self.carried = None;
            return;
        }
        if !self.ui.ready_for(&action) {
            return;
        }
        self.carried = None;
        match action {
            Pending::CheckoutPr { number } => {
                let refs = self.ui.refs().to_vec();
                let effect = self.ui.checkout_pr(number, &refs);
                cx.emit(HostingEvent::Effect(effect));
            }
            Pending::Review { number, .. } => {
                let effect = self.ui.review_effect(number);
                cx.emit(HostingEvent::Effect(effect));
            }
            Pending::Show { pr, number } => {
                let list = if pr {
                    HostingList::Pulls
                } else {
                    HostingList::Issues
                };
                match self.ui.reveal(list, number) {
                    Reveal::Row(row) => self.select(list, row, cx),
                    Reveal::NotLinked | Reveal::NotListed => {
                        cx.emit(HostingEvent::Say(msg::radar::msg_not_listed(format!(
                            "#{number}"
                        ))));
                    }
                }
            }
            other if needs(&other) == Needs::Refs => cx.emit(HostingEvent::Carried(other)),
            _ => {}
        }
        cx.notify();
    }
}
