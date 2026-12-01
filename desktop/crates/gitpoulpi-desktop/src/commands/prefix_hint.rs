//! The hint a prefix chord (`Ctrl+G`, `Ctrl+N`) puts in the status line while it waits for its second key:
//! every following key with its short name, in the terminal UI's order and wording. The text is built by
//! `gitpoulpi_app::prefix_hint` (the terminal UI's footer uses the same function), so the two cannot drift:
//! the Ctrl+N row names the `<badge>` that focuses a sub-pane, then the keys, then `Esc` to cancel.

pub use gitpoulpi_app::prefix_hint::{
    assign_navigation_badges, nav_help_item, nav_hint_items as nav_items, nav_hint_rows,
    prefix_hint, prefix_hint_rows, wrap_hint, MAX_HINT_ROWS,
};
