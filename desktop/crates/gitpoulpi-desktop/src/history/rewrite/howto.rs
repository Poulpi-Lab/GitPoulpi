//! The host's branch protection in the workbench (`rewrite.host_howto`, `Alt+H`, the "How to get through"
//! button): what the host protects, and the three ways through when one of those branches blocks a
//! rewrite (lift the protection, push under a new name and switch the default branch, recreate the
//! repository). Instructions only: nothing here changes anything on the host.
//!
//! The host is read by the window (hosting is client side and only a linked repository is asked): it hands
//! the view a [`HostWish`], the answer of the lookup arrives later. What it says reaches the daemon in the
//! recipe's `scope_options.host_protection` (`request_recipe`), where its patterns count as protected names.
//! The words of each way and step restate the terminal UI's `rewrite_view::host` (see the extraction
//! requests).

use crate::zoom::zpx;
use gitpoulpi_i18n::msg;
use std::time::Duration;

use gitpoulpi_core::domain::rewrite::{HostProtection, HowStep, Loss, PushRefStatus, Way};
use gitpoulpi_i18n::msg::rewrite_host as h;
use gitpoulpi_i18n::M;
use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, point, px, AnyElement, ClipboardItem, Context, InteractiveElement as _, IntoElement,
    ParentElement as _, ScrollHandle, StatefulInteractiveElement as _, Styled as _, Window,
};

use super::render::button;
use super::{Notice, RewriteView};
use crate::hosting::state::HostWish;
use crate::theme::Skin;

/// The host side of the workbench.
#[derive(Default)]
pub struct HostState {
    /// The window has handed the host over (or said there is none).
    pub(super) given: bool,
    pub(super) info: Option<HostProtection>,
    /// The lookup is on its way.
    pub(super) looking: bool,
    /// The how-to is open: the link that is picked.
    pub(super) howto: Option<usize>,
    /// The last preview was refused because a protected branch is in its way (the terminal UI's
    /// `HostState::refused`).
    pub(super) refused: bool,
    pub(super) scroll: ScrollHandle,
}

fn way_label(way: Way) -> M {
    match way {
        Way::LiftProtection => h::WAY_LIFT,
        Way::NewBranchName => h::WAY_RENAME,
        Way::Recreate => h::WAY_RECREATE,
    }
}

fn step_label(step: HowStep) -> M {
    match step {
        HowStep::LiftGithub => h::STEP_LIFT_GITHUB,
        HowStep::LiftGitlab => h::STEP_LIFT_GITLAB,
        HowStep::LiftAzure => h::STEP_LIFT_AZURE,
        HowStep::LiftBitbucket => h::STEP_LIFT_BITBUCKET,
        HowStep::LiftOther => h::STEP_LIFT_OTHER,
        HowStep::PushNewName => h::STEP_PUSH_NEW_NAME,
        HowStep::SwitchGithub => h::STEP_SWITCH_GITHUB,
        HowStep::SwitchGitlab => h::STEP_SWITCH_GITLAB,
        HowStep::SwitchAzure => h::STEP_SWITCH_AZURE,
        HowStep::SwitchBitbucket => h::STEP_SWITCH_BITBUCKET,
        HowStep::SwitchOther => h::STEP_SWITCH_OTHER,
        HowStep::Recreate => h::STEP_RECREATE,
    }
}

fn loss_label(loss: Loss) -> M {
    match loss {
        Loss::PullRequests => h::LOSS_PULL_REQUESTS,
        Loss::Issues => h::LOSS_ISSUES,
        Loss::Forks => h::LOSS_FORKS,
        Loss::Stars => h::LOSS_STARS,
        Loss::CiSettings => h::LOSS_CI,
        Loss::Webhooks => h::LOSS_WEBHOOKS,
    }
}

impl RewriteView {
    // ---- the host ------------------------------------------------------------------------------------

    /// The window has not handed the host over yet.
    pub fn wants_host(&self) -> bool {
        !self.host.given
    }

    /// The window's answer: the host (`None`: none can be named) and, for a linked repository, the lookup
    /// on its way. A change of what is protected makes the plan on screen out of date.
    pub fn set_host(&mut self, wish: Option<HostWish>, cx: &mut Context<Self>) {
        self.host.given = true;
        let Some(HostWish { base, ask }) = wish else {
            return;
        };
        self.host.info = Some(base);
        let Some(ask) = ask else {
            return;
        };
        let rx = ask.start();
        self.host.looking = true;
        cx.spawn(async move |this, cx| loop {
            cx.background_executor()
                .timer(Duration::from_millis(50))
                .await;
            match rx.try_recv() {
                Ok(info) => {
                    let _ = this.update(cx, |v, cx| {
                        v.host.looking = false;
                        v.host.info = Some(info);
                        v.touch();
                        cx.notify();
                    });
                    break;
                }
                Err(std::sync::mpsc::TryRecvError::Empty) => {}
                Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                    let _ = this.update(cx, |v, _| v.host.looking = false);
                    break;
                }
            }
        })
        .detach();
    }

    /// What the host protects, once it was asked.
    pub fn host(&self) -> Option<&HostProtection> {
        self.host.info.as_ref()
    }

    /// The branches the host protects that stand in the way: the ones of the preview's protected list, the
    /// ones a push was refused for (the terminal UI's `howto_branches`).
    fn howto_branches(&self) -> Vec<String> {
        let Some(host) = self.host() else {
            return Vec::new();
        };
        let protected = self.protected();
        let refused = self.push.sent.iter().flat_map(|sent| {
            sent.results
                .iter()
                .filter(|r| r.status == PushRefStatus::RejectedProtectedByHost)
                .map(|r| r.name.as_str())
        });
        gitpoulpi_app::rewrite_host::howto_branches(
            host,
            protected.iter().map(|e| e.name.as_str()),
            refused,
        )
    }

    /// Whether the "How to get through" button is offered: a branch the host protects is excluded, a push
    /// was refused by the host, or the preview was refused because a protected branch is in the way.
    pub fn howto_offered(&self) -> bool {
        let Some(host) = self.host() else {
            return false;
        };
        gitpoulpi_app::rewrite_host::howto_offered(host, self.host.refused, &self.howto_branches())
    }

    // ---- the how-to ------------------------------------------------------------------------------------

    pub fn howto_open(&self) -> bool {
        self.host.howto.is_some()
    }

    /// `rewrite.host_howto`: opens the how-to, or says why it cannot.
    pub fn open_howto(&mut self, cx: &mut Context<Self>) {
        if self.host().is_none() {
            return self.say(msg::desktop::HISTORY_NO_HOST.get(), true, cx);
        }
        self.add_menu = None;
        self.load_menu = None;
        self.host.howto = Some(0);
        self.host.scroll.set_offset(point(zpx(0.0), zpx(0.0)));
        cx.notify();
    }

    pub fn close_howto(&mut self, cx: &mut Context<Self>) {
        self.host.howto = None;
        cx.notify();
    }

    /// The links of the how-to, in the order they are listed.
    pub fn howto_links(&self) -> Vec<String> {
        let Some(host) = self.host() else {
            return Vec::new();
        };
        host.howto(&[])
            .ways
            .into_iter()
            .flat_map(|w| w.links)
            .collect()
    }

    /// The picked link.
    pub fn howto_picked(&self) -> Option<usize> {
        self.host.howto
    }

    pub fn howto_pick(&mut self, link: usize, cx: &mut Context<Self>) {
        let count = self.howto_links().len();
        if let Some(open) = &mut self.host.howto {
            *open = link.min(count.saturating_sub(1));
            cx.notify();
        }
    }

    fn picked_link(&self) -> Option<String> {
        let at = self.host.howto?;
        self.howto_links().get(at).cloned()
    }

    pub fn howto_copy(&mut self, cx: &mut Context<Self>) {
        let Some(url) = self.picked_link() else {
            return;
        };
        cx.write_to_clipboard(ClipboardItem::new_string(url));
        self.notice = Some(Notice {
            text: format!("{} ({})", h::BTN_COPY.get(), h::WHAT_LINK.get()),
            error: false,
        });
        cx.notify();
    }

    pub fn howto_open_link(&mut self, cx: &mut Context<Self>) {
        let Some(url) = self.picked_link() else {
            return;
        };
        self.notice = Some(match gitpoulpi_config::browser::open_url(&url) {
            Ok(()) => Notice {
                text: h::OPENED.get().to_string(),
                error: false,
            },
            Err(why) => Notice {
                text: why.to_string(),
                error: true,
            },
        });
        cx.notify();
    }

    fn howto_scroll(&self, delta: f32) {
        let off = self.host.scroll.offset();
        let max: f32 = self.host.scroll.max_offset().y.into();
        let y: f32 = off.y.into();
        self.host
            .scroll
            .set_offset(point(off.x, px((y - delta).clamp(-max, 0.0))));
    }

    /// A key while the how-to is open. `true` when it was used.
    pub fn howto_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Some(at) = self.host.howto else {
            return false;
        };
        let links = self.howto_links().len();
        match key {
            "escape" | "q" => self.close_howto(cx),
            "left" | "up" => self.howto_pick(at.saturating_sub(1), cx),
            "right" | "tab" | "down" => self.howto_pick((at + 1).min(links.saturating_sub(1)), cx),
            "pageup" => self.howto_scroll(-200.0),
            "pagedown" => self.howto_scroll(200.0),
            "home" => self.host.scroll.set_offset(point(zpx(0.0), zpx(0.0))),
            "end" => self.howto_scroll(f32::MAX / 4.0),
            "c" | "enter" => self.howto_copy(cx),
            "o" => self.howto_open_link(cx),
            _ => return false,
        }
        cx.notify();
        true
    }

    // ---- painting ----------------------------------------------------------------------------------------

    /// The how-to panel, in place of the workbench's body.
    pub(super) fn howto_panel(&self, skin: &Skin, cx: &mut Context<Self>) -> AnyElement {
        let Some(host) = self.host() else {
            return div().into_any_element();
        };
        let picked = self.host.howto.unwrap_or(0);
        let mut branches = self.howto_branches();
        if branches.is_empty() {
            branches = host.patterns.clone();
        }
        let names = if branches.is_empty() {
            h::ANY_BRANCH.get().to_string()
        } else {
            branches.join(", ")
        };
        let howto = host.howto(&branches);
        let note = match (&host.unknown, host.asked) {
            (Some(why), true) => Some(h::unknown(why)),
            (None, false) => Some(h::NOT_ASKED.get().to_string()),
            _ => None,
        };
        let (muted, accent, hover, sel) = (skin.muted, skin.accent, skin.hover, skin.selection);
        let mut link = 0usize;
        let mut body = v_flex()
            .id("howto-body")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .track_scroll(&self.host.scroll)
            .p_3()
            .gap_2()
            .child(div().text_sm().child(h::intro(&names, host.provider())))
            .children(note.map(|n| div().text_sm().text_color(muted).child(n)));
        for way in &howto.ways {
            let mut section = v_flex().gap_1().pt_2().child(
                div()
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .child(way_label(way.way).get().to_string()),
            );
            for step in &way.steps {
                section = section.child(
                    div()
                        .pl_3()
                        .text_sm()
                        .child(step_label(*step).get().to_string()),
                );
            }
            for url in &way.links {
                let ix = link;
                link += 1;
                section = section.child(
                    div()
                        .id(("howto-link", ix))
                        .pl_3()
                        .py_0p5()
                        .rounded(zpx(3.0))
                        .text_sm()
                        .text_color(accent)
                        .cursor_pointer()
                        .hover(move |d| d.bg(hover))
                        .when(ix == picked, move |d| d.bg(sel))
                        .child(format!("{}: {url}", h::LINK_LABEL.get()))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.howto_pick(ix, cx);
                            this.howto_copy(cx);
                        })),
                );
            }
            if way.way == Way::Recreate {
                let losses: Vec<&str> = howto.losses.iter().map(|l| loss_label(*l).get()).collect();
                section = section.child(div().pl_3().text_sm().text_color(muted).child(format!(
                    "{}: {}.",
                    h::LOSES.get(),
                    losses.join("; ")
                )));
            }
            body = body.child(section);
        }
        v_flex()
            .id("howto")
            .debug_selector(|| "rewrite-howto".into())
            .flex_1()
            .min_h_0()
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .p_2()
                    .border_b_1()
                    .border_color(skin.border)
                    .child(
                        div()
                            .flex_1()
                            .text_base()
                            .font_weight(gpui_kit::FontWeight::BOLD)
                            .child(h::TITLE.get().to_string()),
                    )
                    .child(
                        button(skin, "howto-close", "\u{00D7}", false)
                            .on_click(cx.listener(|this, _, _, cx| this.close_howto(cx))),
                    ),
            )
            .child(body)
            .child(
                h_flex()
                    .gap_2()
                    .items_center()
                    .flex_wrap()
                    .p_2()
                    .border_t_1()
                    .border_color(skin.border)
                    .child(
                        button(skin, "howto-copy", h::BTN_COPY.get(), false)
                            .on_click(cx.listener(|this, _, _, cx| this.howto_copy(cx))),
                    )
                    .child(
                        button(skin, "howto-open", h::BTN_OPEN.get(), false)
                            .on_click(cx.listener(|this, _, _, cx| this.howto_open_link(cx))),
                    )
                    .child(
                        button(skin, "howto-done", h::BTN_CLOSE.get(), true)
                            .debug_selector(|| "rewrite-howto-done".into())
                            .on_click(cx.listener(|this, _, _, cx| this.close_howto(cx))),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(muted)
                            .child(h::KEYS_HINT.get().to_string()),
                    ),
            )
            .into_any_element()
    }

    /// The "How to get through" button of the footer, offered when a branch the host protects stands in the
    /// way. `Window` is unused here: the click only opens the panel.
    pub(super) fn howto_button(&self, skin: &Skin, cx: &mut Context<Self>) -> Option<AnyElement> {
        self.howto_offered().then(|| {
            button(skin, "rewrite-howto-btn", h::BTN_HOWTO.get(), false)
                .debug_selector(|| "rewrite-howto-btn".into())
                .on_click(cx.listener(|this, _, _: &mut Window, cx| this.open_howto(cx)))
                .into_any_element()
        })
    }
}
