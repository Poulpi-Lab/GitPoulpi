//! Drawing the right-hand view of the Integrations page as the terminal UI draws it
//! (`integrations_page/render*.rs`): the strip of profile chips with `+ Add profile`, the connected
//! account card (the account, its host, token and authentication, then Edit / Disconnect / Remove), the SSH
//! key block (the attached key's lines, or the three radios and the fields of the picked way) and the Radar
//! block (inline checkboxes, then the Namespaces field and the review mode choice stacked under their
//! labels). The rows are the page model's ([`super::rows`]); a row only gets another look here.

use crate::check::Checkbox;
use gitpoulpi_app::settings::{Btn, Control};
use gitpoulpi_config::{Integration, SshMode};
use gitpoulpi_i18n::msg::{integrations as msg, integrations_page as msg2, local_issues as lmsg};
use gpui_kit::component::{
    h_flex,
    input::{Input, Textarea},
    v_flex,
};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::{
    div, AnyElement, InteractiveElement as _, IntoElement, ParentElement as _, SharedString,
    StatefulInteractiveElement as _, Styled as _, WeakEntity, Window,
};

use super::rows::{self, ADD_KEY, GIT_HTTPS_KEY, HEAD_KEY, PROFILE_KEY, RADAR_KEY, SSH_KEY};
use crate::settings::edit::Edit;
use crate::settings::layout::{cells, Geo, HELP_CAP};
use crate::settings::model::Item;
use crate::settings::view::SettingsView;
use crate::theme::Skin;
use crate::zoom::zpx;

/// The chip of a profile holds at most this many cells of its label.
const CHIP_CELLS: usize = 22;
/// The width of the key title and key path fields (cells), at most.
const FIELD_CELLS: usize = 44;
/// The review mode choice's width (cells).
const MODE_CELLS: usize = 28;

/// `text` shortened to `max` cells with an ellipsis, as the terminal's `fit`.
fn fit(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut out: String = text.chars().take(max.saturating_sub(1)).collect();
    out.push('\u{2026}');
    out
}

fn kv(key: &str, value: String, skin: &Skin) -> AnyElement {
    h_flex()
        .text_sm()
        .child(
            div()
                .w(cells(7))
                .flex_none()
                .text_color(skin.muted)
                .child(SharedString::from(key.to_string())),
        )
        .child(div().text_color(skin.text).child(SharedString::from(value)))
        .into_any_element()
}

fn muted_text(text: String, skin: &Skin, geo: &Geo) -> AnyElement {
    div()
        .text_sm()
        .text_color(skin.muted)
        .max_w(cells(geo.width.min(HELP_CAP)))
        .child(SharedString::from(text))
        .into_any_element()
}

impl SettingsView {
    /// A row of the Integrations page that is drawn as the terminal draws it, or `None` for a row the
    /// generic layout draws.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::settings) fn integration_line(
        &self,
        ix: usize,
        item: &Item,
        selected: bool,
        geo: &Geo,
        skin: &Skin,
        me: &WeakEntity<Self>,
        profiles: &[Integration],
    ) -> Option<AnyElement> {
        let key = item.key.as_deref()?;
        let row = &item.row;
        let select = {
            let me = me.clone();
            move |_: &gpui_kit::ClickEvent, _: &mut Window, cx: &mut gpui_kit::App| {
                let _ = me.update(cx, |v, cx| v.select_row(ix, cx));
            }
        };
        let line = || {
            div()
                .id(("set-row", ix))
                .debug_selector(move || format!("set-row-{ix}"))
                .w_full()
                .px(cells(1))
                .py(zpx(2.0))
                .text_sm()
                .text_color(skin.text)
        };
        let id_of = |prefix: &str| key.strip_prefix(prefix).map(str::to_string);

        if key.starts_with(HEAD_KEY) {
            return Some(
                div()
                    .px(cells(1))
                    .pt(zpx(14.0))
                    .pb(zpx(2.0))
                    .text_sm()
                    .font_weight(gpui_kit::FontWeight::BOLD)
                    .text_color(skin.accent)
                    .child(SharedString::from(row.label.clone()))
                    .into_any_element(),
            );
        }
        if key.starts_with(ADD_KEY) && row.label == msg::ADD_PROFILE.get() {
            return Some(
                line()
                    .child(self.profile_strip(ix, key, selected, skin, me, profiles))
                    .on_click(select)
                    .into_any_element(),
            );
        }
        if key.starts_with(ADD_KEY) {
            // The empty state's Connect: at the start of the view, under its two lines, as the terminal's.
            let Control::Buttons(buttons) = &row.control else {
                return None;
            };
            return Some(
                line()
                    .debug_selector(|| "int-connect".into())
                    .pt(zpx(8.0))
                    .child(h_flex().child(self.buttons_control(ix, key, buttons, skin, me)))
                    .when(selected, |d| d.bg(skin.selection))
                    .on_click(select)
                    .into_any_element(),
            );
        }
        if let Some(id) = id_of(PROFILE_KEY) {
            let e = profiles.iter().find(|p| p.id == id)?;
            return Some(
                line()
                    .py(zpx(6.0))
                    .child(self.account_card(ix, key, e, row, selected, geo, skin, me))
                    .on_click(select)
                    .into_any_element(),
            );
        }
        if let Some(id) = id_of(SSH_KEY) {
            let e = profiles.iter().find(|p| p.id == id)?;
            return Some(
                line()
                    .child(self.ssh_block(ix, key, e, row, selected, geo, skin, me))
                    .on_click(select)
                    .into_any_element(),
            );
        }
        if key.starts_with(rows::MARKUP_KEY) {
            // The terminal UI's control: the accent text a press acts on, its help under it.
            let (me, k) = (me.clone(), key.to_string());
            return Some(
                line()
                    .child(
                        v_flex()
                            .gap(zpx(2.0))
                            // In a row of its own, the label is as wide as its words (the terminal lights
                            // only those).
                            .child(
                                h_flex().child(
                                    div()
                                        .id(("int-markup", ix))
                                        .debug_selector(|| "int-markup".into())
                                        .text_color(skin.accent)
                                        .cursor_pointer()
                                        .when(selected, |d| {
                                            d.bg(skin.selection)
                                                .text_color(skin.text)
                                                .font_weight(gpui_kit::FontWeight::BOLD)
                                        })
                                        .child(SharedString::from(row.label.clone()))
                                        .on_click(move |_, window, cx| {
                                            let _ = me.update(cx, |v, cx| {
                                                v.select_row(ix, cx);
                                                v.integration_press_key(
                                                    &k,
                                                    rows::MARKUP,
                                                    window,
                                                    cx,
                                                );
                                            });
                                        }),
                                ),
                            )
                            .children(row.help.clone().map(|h| muted_text(h, skin, geo))),
                    )
                    .pb(zpx(6.0))
                    .into_any_element(),
            );
        }
        if key.starts_with(rows::SSH_JOB_KEY) {
            return Some(
                line()
                    .text_color(skin.warning)
                    .child(SharedString::from(row.label.clone()))
                    .on_click(select)
                    .into_any_element(),
            );
        }
        if key.starts_with(rows::SSH_TITLE_KEY) || key.starts_with(rows::SSH_PATH_KEY) {
            let input = self.inputs.get(key)?;
            return Some(
                line()
                    .child(
                        v_flex()
                            .gap(zpx(2.0))
                            .child(
                                div()
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .when(selected, |d| d.bg(skin.selection))
                                    .child(SharedString::from(row.label.clone())),
                            )
                            .child(
                                div()
                                    .w(cells(FIELD_CELLS.min(geo.width.max(8))))
                                    .h(zpx(22.0))
                                    .bg(skin.input_bg)
                                    .child(Input::new(input).appearance(false).bordered(false)),
                            ),
                    )
                    .on_click(select)
                    .into_any_element(),
            );
        }
        if key.starts_with(rows::SSH_GO_KEY) || key.starts_with(rows::SSH_USE_KEY) {
            let Control::Buttons(buttons) = &row.control else {
                return None;
            };
            return Some(
                line()
                    .child(self.buttons_control(ix, key, buttons, skin, me))
                    .on_click(select)
                    .into_any_element(),
            );
        }
        // The inline checkboxes: the generated key's upload and the Radar switches.
        if let (Control::Toggle(on), true) = (
            &row.control,
            key.starts_with(rows::SSH_UPLOAD_KEY)
                || key.starts_with(RADAR_KEY)
                || key.starts_with(GIT_HTTPS_KEY),
        ) {
            let (me, k, on) = (me.clone(), key.to_string(), *on);
            let git_https = key.starts_with(GIT_HTTPS_KEY);
            let field = if git_https {
                "git-https".to_string()
            } else {
                key.rsplit(':').next().unwrap_or("").to_string()
            };
            // The git over HTTPS row carries its help, and the reason of a refusal in the danger colour.
            let help = git_https.then(|| row.help.clone()).flatten();
            let refusal = row.warning.clone().filter(|_| git_https);
            let check = Checkbox::new(("set-toggle", ix))
                .checked(on)
                .label(row.label.clone())
                .on_click(move |_, window, cx| {
                    let k = k.clone();
                    let _ = me.update(cx, |v, cx| {
                        // The click puts the keyboard on the row (Space then turns it back).
                        if git_https {
                            v.select_row(ix, cx);
                        }
                        v.edit(&k, Edit::Toggle(!on), window, cx)
                    });
                });
            if !git_https {
                return Some(
                    line()
                        .debug_selector(move || format!("int-check-{field}"))
                        .child(check)
                        .when(selected, |d| d.bg(skin.selection))
                        .into_any_element(),
                );
            }
            // The git over HTTPS row: the box (the target of a click), then its help and, when turning it
            // on was refused, the reason in the danger colour.
            return Some(
                line()
                    .child(
                        h_flex().child(
                            div()
                                .flex_none()
                                .debug_selector(move || format!("int-check-{field}"))
                                .child(check),
                        ),
                    )
                    .children(help.map(|h| {
                        div()
                            .debug_selector(|| "int-git-https-help".into())
                            .child(muted_text(h, skin, geo))
                    }))
                    .children(refusal.map(|why| {
                        div()
                            .debug_selector(|| "int-git-https-refusal".into())
                            .text_sm()
                            .text_color(skin.danger)
                            .max_w(cells(geo.width.min(HELP_CAP)))
                            .child(SharedString::from(format!("\u{26A0} {why}")))
                    }))
                    .when(selected, |d| d.bg(skin.selection))
                    .into_any_element(),
            );
        }
        if key.starts_with(RADAR_KEY) {
            // The Namespaces area and the review mode: a bold label, then (help and) the control under it.
            let field = key.rsplit(':').next().unwrap_or("");
            let control = match &row.control {
                Control::Area(_) => {
                    let area = self.areas.get(key)?;
                    div()
                        .w(cells(geo.width.saturating_sub(2).clamp(8, 80)))
                        .bg(skin.input_bg)
                        .child(Textarea::new(area).appearance(false).bordered(false))
                        .into_any_element()
                }
                Control::Choice { options, index } => {
                    let text = options.get(*index).cloned().unwrap_or_default();
                    self.dropdown_band(ix, key, text, MODE_CELLS, skin, me)
                }
                _ => return None,
            };
            let selector = format!("int-field-{field}");
            return Some(
                line()
                    .debug_selector(move || selector.clone())
                    .child(
                        v_flex()
                            .gap(zpx(2.0))
                            .child(
                                div()
                                    .font_weight(gpui_kit::FontWeight::BOLD)
                                    .when(selected, |d| d.bg(skin.selection))
                                    .child(SharedString::from(row.label.clone())),
                            )
                            .children(row.help.clone().map(|h| muted_text(h, skin, geo)))
                            .child(control),
                    )
                    .on_click(select)
                    .into_any_element(),
            );
        }
        None
    }

    /// The strip: a chip per profile of the product, the one in focus lit, then `+ Add profile`.
    fn profile_strip(
        &self,
        ix: usize,
        key: &str,
        selected: bool,
        skin: &Skin,
        me: &WeakEntity<Self>,
        profiles: &[Integration],
    ) -> AnyElement {
        let kind = rows::kind_of_add_key(key).unwrap_or_else(|| self.integration_kind());
        let focus = rows::focus_in(profiles, &self.extras.integrations, kind).map(|i| i.id.clone());
        let mut strip = h_flex()
            .debug_selector(|| "int-strip".into())
            .gap(cells(1))
            .flex_wrap();
        for (n, e) in profiles.iter().filter(|p| p.kind == kind).enumerate() {
            let on = focus.as_deref() == Some(e.id.as_str());
            let (me, id) = (me.clone(), e.id.clone());
            strip = strip.child(
                div()
                    .id(("int-chip", n))
                    .debug_selector(move || format!("int-chip-{n}"))
                    .px(cells(1))
                    .cursor_pointer()
                    .text_color(if on { skin.text } else { skin.muted })
                    .when(on && selected, |d| d.bg(skin.selection))
                    .when(on && !selected, |d| d.bg(skin.hover))
                    .hover(|d| d.bg(skin.hover).text_color(skin.text))
                    .child(SharedString::from(fit(
                        &gitpoulpi_app::settings::integrations::profile_label(e),
                        CHIP_CELLS,
                    )))
                    .on_click(move |_, _, cx| {
                        let id = id.clone();
                        let _ = me.update(cx, |v, cx| {
                            v.select_row(ix, cx);
                            v.select_profile(&id, cx);
                        });
                    }),
            );
        }
        let (me, k) = (me.clone(), key.to_string());
        strip
            .child(
                div()
                    .id("int-add-chip")
                    .debug_selector(|| "int-add-chip".into())
                    .px(cells(1))
                    .cursor_pointer()
                    .text_color(skin.accent)
                    .hover(|d| d.bg(skin.hover))
                    .child(msg::ADD_PROFILE.get())
                    .on_click(move |_, window, cx| {
                        let k = k.clone();
                        let _ = me.update(cx, |v, cx| {
                            v.select_row(ix, cx);
                            v.press_key(&k, 0, window, cx)
                        });
                    }),
            )
            .into_any_element()
    }

    /// The account card of a profile: who, host, token, authentication, then its buttons.
    #[allow(clippy::too_many_arguments)]
    fn account_card(
        &self,
        ix: usize,
        key: &str,
        e: &Integration,
        row: &gitpoulpi_app::settings::Row,
        selected: bool,
        geo: &Geo,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let mut card = v_flex().debug_selector(|| "int-card".into()).gap(zpx(1.0));
        let local = e.kind.capabilities().local_folder;
        let who = match &e.user {
            Some(u) if !local => {
                if u.name.is_empty() {
                    format!("@{}", u.login)
                } else {
                    format!("{} (@{})", u.name, u.login)
                }
            }
            _ => e.display_name().to_string(),
        };
        let connected = e.user.is_some() || local;
        card = card.child(
            h_flex()
                .debug_selector(|| "int-card-who".into())
                .child(
                    div()
                        .text_color(if connected { skin.local } else { skin.muted })
                        .child(if connected { "\u{25CF} " } else { "\u{25CB} " }),
                )
                .child(
                    div()
                        .font_weight(gpui_kit::FontWeight::BOLD)
                        .when(selected, |d| d.bg(skin.selection))
                        .child(SharedString::from(who)),
                )
                .when(connected && !local, |d| {
                    d.child(
                        div()
                            .text_color(skin.local)
                            .child(SharedString::from(format!("  {}", msg::CONNECTED.get()))),
                    )
                }),
        );
        if local {
            card = card.child(kv(lmsg::KV_FOLDER.get(), e.url.clone(), skin));
            card = card.child(div().h(zpx(8.0)));
            card = card.child(muted_text(lmsg::LOCAL_NOTE.get().to_string(), skin, geo));
        } else {
            card = card.child(kv(msg::KV_HOST.get(), e.host().unwrap_or_default(), skin));
            if let Some(org) = e.azure_org() {
                card = card.child(kv(msg2::KV_ORG.get(), org, skin));
            }
            if !e.account.is_empty() {
                card = card.child(kv(msg2::KV_ACCOUNT.get(), e.account.clone(), skin));
            }
            let token = match self.extras.integrations.presence.get(&e.token_ref) {
                Some(true) => format!(
                    "\u{2022}\u{2022}\u{2022}\u{2022}\u{2022}\u{2022} {}",
                    msg::TOKEN_STORED.get()
                ),
                Some(false) => msg::TOKEN_MISSING.get().to_string(),
                None => msg::TOKEN_CHECKING.get().to_string(),
            };
            card = card.child(kv(msg::KV_TOKEN.get(), token, skin));
            card = card.child(kv(
                msg::KV_AUTH.get(),
                msg::AUTH_PAT.get().to_string(),
                skin,
            ));
            if let Some(warning) = &row.warning {
                card = card.child(
                    div()
                        .text_color(skin.danger)
                        .child(SharedString::from(format!("\u{26A0} {warning}"))),
                );
            }
        }
        if let Control::Buttons(buttons) = &row.control {
            card = card
                .child(div().h(zpx(8.0)))
                .child(self.card_buttons(ix, key, buttons, skin, me));
        }
        card.into_any_element()
    }

    /// The card's buttons, each with a name a test can find (`int-card-btn-<n>`).
    fn card_buttons(
        &self,
        ix: usize,
        key: &str,
        buttons: &[Btn],
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let mut group = h_flex().gap(cells(2));
        for (j, btn) in buttons.iter().enumerate() {
            let (me, key, enabled) = (me.clone(), key.to_string(), btn.enabled);
            let selector = format!("int-card-btn-{j}");
            group = group.child(
                crate::settings::render::button(
                    ("int-card-btn", ix * 100 + j),
                    btn.label.clone(),
                    false,
                    skin,
                )
                .debug_selector(move || selector.clone())
                .when(!enabled, |d| d.opacity(0.4).cursor_default())
                .on_click(move |_, window, cx| {
                    if enabled {
                        let _ = me.update(cx, |v, cx| v.press_key(&key, j, window, cx));
                    }
                }),
            );
        }
        group.into_any_element()
    }

    /// The SSH key line of a profile: the attached key and its two buttons, or the three radios.
    #[allow(clippy::too_many_arguments)]
    fn ssh_block(
        &self,
        ix: usize,
        key: &str,
        e: &Integration,
        row: &gitpoulpi_app::settings::Row,
        selected: bool,
        geo: &Geo,
        skin: &Skin,
        me: &WeakEntity<Self>,
    ) -> AnyElement {
        let Control::Buttons(buttons) = &row.control else {
            return div().into_any_element();
        };
        let host = e.host().unwrap_or_default();
        let attached = e
            .ssh
            .as_ref()
            .filter(|s| s.mode != SshMode::Default && s.private_key_path.is_some());
        let Some(ssh) = attached else {
            // No key: the radios, the picked one filled.
            let mode = self
                .extras
                .integrations
                .ssh_mode
                .get(&e.id)
                .copied()
                .unwrap_or(SshMode::Default);
            let modes = [SshMode::Default, SshMode::Generated, SshMode::Custom];
            let mut group = h_flex()
                .debug_selector(|| "int-radios".into())
                .gap(cells(2));
            for (j, btn) in buttons.iter().enumerate() {
                let (me, key) = (me.clone(), key.to_string());
                let on = modes.get(j) == Some(&mode);
                group = group.child(
                    div()
                        .id(("int-radio", ix * 10 + j))
                        .debug_selector(move || format!("int-radio-{j}"))
                        .cursor_pointer()
                        .hover(|d| d.bg(skin.hover))
                        .when(on && selected, |d| d.bg(skin.selection))
                        .child(SharedString::from(format!(
                            "{} {}",
                            if on { "\u{25CF}" } else { "\u{25CB}" },
                            btn.label
                        )))
                        .on_click(move |_, window, cx| {
                            let key = key.clone();
                            let _ = me.update(cx, |v, cx| v.press_key(&key, j, window, cx));
                        }),
                );
            }
            return group.into_any_element();
        };
        let private = ssh.private_key_path.clone().unwrap_or_default();
        let title = ssh.title.clone().unwrap_or_else(|| {
            std::path::Path::new(&private)
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        });
        let line = match self.extras.integrations.fingerprints.get(&e.id) {
            Some(fp) => format!("{title} ({fp})"),
            None => title,
        };
        let kind = match ssh.mode {
            SshMode::Custom => msg::SSH_CUSTOM_KEY.get(),
            _ => msg::SSH_GENERATED_KEY.get(),
        };
        let remote = match &ssh.remote_key_id {
            Some(id) => msg::key_added_to(&host, id),
            None => msg::key_not_added(&host),
        };
        v_flex()
            .debug_selector(|| "int-ssh-key".into())
            .gap(zpx(1.0))
            .child(
                h_flex()
                    .child(
                        div()
                            .text_color(skin.muted)
                            .child(SharedString::from(format!("{kind}  "))),
                    )
                    .child(
                        div()
                            .when(selected, |d| d.bg(skin.selection))
                            .child(SharedString::from(line)),
                    ),
            )
            .child(muted_text(private, skin, geo))
            .child(muted_text(remote, skin, geo))
            .child(div().h(zpx(8.0)))
            .child(self.buttons_control(ix, key, buttons, skin, me))
            .child(muted_text(
                msg::KEY_BUTTONS_NOTE.get().to_string(),
                skin,
                geo,
            ))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::fit;

    #[test]
    fn a_long_label_is_cut_with_an_ellipsis() {
        assert_eq!(fit("short", 22), "short");
        assert_eq!(fit("abcdefghijklmnopqrstuvwxyz", 5), "abcd\u{2026}");
    }

    #[test]
    fn a_radar_heading_is_not_a_radar_row() {
        // `@int-head:radar:<id>` must not be taken for a Radar field.
        assert!(!"@int-head:radar:a".starts_with(super::RADAR_KEY));
    }
}
