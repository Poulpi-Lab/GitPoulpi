//! Host-driven flows: New issue and Pick up.

use gitpoulpi_app::palette::vocab::flow::FlowCmd;
use gpui_kit::{Context, Window};

use crate::app::Workspace;

pub fn open(
    _ws: &mut Workspace,
    _cmd: FlowCmd,
    _window: &mut Window,
    _cx: &mut Context<Workspace>,
) {
}
