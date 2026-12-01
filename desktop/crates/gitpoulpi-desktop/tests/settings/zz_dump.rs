use gitpoulpi_app::settings::Control;
use gitpoulpi_desktop::prefs::{Overrides, PrefsStore};
use gitpoulpi_desktop::settings::model;

fn kind(c: &Control) -> &'static str {
    match c {
        Control::Toggle(_) => "toggle",
        Control::Choice { .. } => "choice",
        Control::Combo { .. } => "combo",
        Control::Number { .. } => "number",
        Control::Text(_) => "text",
        Control::Area(_) => "area",
        Control::Quantity { .. } => "quantity",
        Control::Heading => "HEADING",
        Control::Info(_) => "info",
        Control::Buttons(_) => "buttons",
        Control::Chips(_) => "chips",
        Control::Swatches(_) => "swatches",
        _ => "other",
    }
}

#[test]
fn dump() {
    let store = PrefsStore::open(None, Overrides::default());
    let mut out = String::new();
    for p in model::pages(&store) {
        out += &format!("## {:?} list_at={:?}\n", p.page, p.list.as_ref().map(|l| l.1));
        for (i, it) in p.items.iter().enumerate() {
            out += &format!("  {i:2} {} | {} | {:?}\n", kind(&it.row.control), it.row.label, it.key);
        }
    }
    std::fs::write("/tmp/claude-1000/-data-Projects-gitpoulpi/4741a990-baec-4d58-9036-b49f113acb0d/scratchpad/dump.txt", out).unwrap();
}
