//! The workflow report of the tab on screen. The palette's families are plain function pointers with no
//! window to ask, so the active tab's report lives in a store they can read. Everything of the desktop runs
//! on the main thread, so the store is thread-local (which also keeps parallel tests apart).

use std::cell::{Cell, RefCell};
use std::sync::Arc;

use gitpoulpi_app::flow::view::FlowView;

thread_local! {
    static VIEW: RefCell<Option<Arc<FlowView>>> = const { RefCell::new(None) };
    static PLAIN: Cell<bool> = const { Cell::new(false) };
    static VERSION: Cell<u64> = const { Cell::new(0) };
}

/// The report of the tab on screen, if one arrived.
pub fn current() -> Option<Arc<FlowView>> {
    VIEW.with(|v| v.borrow().clone())
}

/// The report when a workflow is configured (the menu and the palette rows need exactly that).
pub fn configured() -> Option<Arc<FlowView>> {
    current().filter(|v| v.configured())
}

/// Makes `view` the report of the tab on screen.
pub fn install(view: Option<Arc<FlowView>>) {
    VIEW.with(|v| *v.borrow_mut() = view);
    VERSION.with(|v| v.set(v.get() + 1));
}

/// Changes whenever a report is installed or cleared.
pub fn version() -> u64 {
    VERSION.with(Cell::get)
}

/// The sidebar shows the plain LOCAL / REMOTE trees instead of the groups.
pub fn plain() -> bool {
    PLAIN.with(Cell::get)
}

pub fn set_plain(on: bool) {
    PLAIN.with(|p| p.set(on));
}

/// The report that groups the sidebar's branches: a configured workflow, unless the plain lists were asked for.
pub fn grouping() -> Option<Arc<FlowView>> {
    configured().filter(|_| !plain())
}
