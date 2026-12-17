//! The version chip of the title bar, the terminal UI's `updates::chip`: the running version between the
//! app name and the repository path. It turns into `v0.2.0 available` in the accent colour when a newer
//! release is known, red for a security notice that names this build, `Restart to update` once a release
//! is staged. A click opens the update panel then (a release announced, an update under way or failed, a
//! notice), else the Release notes tab.

use gitpoulpi_i18n::msg::security_notice as security_msg;
use gitpoulpi_i18n::msg::updates as msg;
use gitpoulpi_link::updates::{self as shared, auto::Phase};
use gpui_kit::{
    div, App, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window,
};

use crate::theme::Skin;
use crate::util::grab::Grab as _;
use crate::zoom::zpx;

/// Whether the chip warns about a security notice for this build.
pub fn is_security() -> bool {
    let snapshot = shared::snapshot();
    !snapshot.advisories.is_empty() && !matches!(snapshot.install.phase, Phase::Ready(_))
}

/// What the chip says now.
pub fn text() -> String {
    let snapshot = shared::snapshot();
    if matches!(snapshot.install.phase, Phase::Ready(_)) {
        return msg::CHIP_RESTART.get().to_string();
    }
    if !snapshot.advisories.is_empty() {
        return security_msg::CHIP.get().to_string();
    }
    match snapshot.available {
        Some(release) => msg::chip_available(&release.version),
        None => crate::app::version_label(),
    }
}

/// Whether the chip announces a newer version.
pub fn is_available() -> bool {
    let snapshot = shared::snapshot();
    snapshot.available.is_some() || matches!(snapshot.install.phase, Phase::Ready(_))
}

/// Whether a click opens the update panel; otherwise it opens the Release notes tab.
pub fn opens_panel() -> bool {
    let snapshot = shared::snapshot();
    snapshot.available.is_some()
        || !snapshot.advisories.is_empty()
        || !matches!(snapshot.install.phase, Phase::Idle)
}

/// What a click on the chip does.
pub fn click(window: &mut Window, cx: &mut App) {
    if opens_panel() {
        super::panel::open(window, cx);
    } else {
        super::notes::open(window, cx);
    }
}

/// The chip as the title bar draws it.
pub fn element(cx: &App) -> impl IntoElement {
    let skin = cx.global::<Skin>();
    // The title bar's hover fill (`app::chrome`), the toolbar buttons' own.
    let (muted, accent, danger, hover) = (skin.muted, skin.accent, skin.danger, skin.tb_bg_hover);
    let (color, bold) = if is_security() {
        (danger, true)
    } else if is_available() {
        (accent, true)
    } else {
        (muted, false)
    };
    let mut chip = div()
        .id("title-version")
        .debug_selector(|| "title-version".into())
        // Out of the window's drag area (the title bar's buttons, `app::chrome`): the hand and the click.
        .occlude()
        .point_hover()
        .px(zpx(4.0))
        .rounded(zpx(3.0))
        .text_color(color)
        .hover(move |d| d.bg(hover))
        .on_mouse_down(gpui_kit::MouseButton::Left, |_, _, cx| {
            cx.stop_propagation()
        })
        .on_click(|_, window, cx| click(window, cx));
    if bold {
        chip = chip.font_weight(gpui_kit::FontWeight::BOLD);
    }
    chip.child(text())
}
