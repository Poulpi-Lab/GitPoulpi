//! What an edit of a Settings row writes: the key and the text for it, checked against the limits the
//! shared row states. Pure, so the rules are tested without a window.

use gitpoulpi_app::settings::{desktop_key, Control};
use gitpoulpi_config::split::{home_of, Home};
use gitpoulpi_i18n::msg::settings_screen as screen;

use super::model::Item;

/// A change the person made to a row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// A switch flipped to this.
    Toggle(bool),
    /// The option at this index of a choice.
    Index(usize),
    /// The unit at this index of a quantity.
    Unit(usize),
    /// A typed or picked text (a number's digits, a combo's value).
    Text(String),
    /// The variable chip at this index of a chips row.
    Chip(usize),
}

/// One key and its new text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Write {
    pub key: String,
    pub value: String,
}

fn bool_text(on: bool) -> String {
    on.to_string()
}

/// The key the desktop writes for the shared key `key` (a per-interface key goes to `desktop.toml`).
pub fn stored_key(key: &str) -> String {
    // The launcher name and octopus colour rows are the desktop's own name and colour here.
    if let Some(own) = gitpoulpi_app::settings::desktop_only::desktop_key_of(key) {
        return own.to_string();
    }
    if home_of(key) == Home::PerInterface {
        desktop_key(key)
    } else {
        key.to_string()
    }
}

/// The writes `edit` makes on `item`, or the message that says why it is refused.
pub fn plan(item: &Item, edit: &Edit) -> Result<Vec<Write>, String> {
    let key = item
        .key
        .clone()
        .ok_or_else(|| screen::NONE.get().to_string())?;
    let one = |value: String| {
        Ok(vec![Write {
            key: key.clone(),
            value,
        }])
    };
    // The key the person knows it by in messages (`ui.minimap`, not `desktop.ui.minimap`).
    let shown = key.strip_prefix("desktop.").unwrap_or(&key).to_string();
    match (&item.row.control, edit) {
        (Control::Toggle(_), Edit::Toggle(on)) => one(bool_text(*on)),
        // The checkbox before a number box writes its own key; the number is kept.
        (
            Control::Number {
                switch: Some(switch),
                ..
            },
            Edit::Toggle(on),
        ) => Ok(vec![Write {
            key: switch.key.to_string(),
            value: bool_text(*on),
        }]),
        // The language row lists display names (endonyms); what is stored is the language's code.
        (Control::Choice { options, .. }, Edit::Index(i)) if shown == "ui.language" => {
            match language_code(options, *i) {
                Some(code) => one(code.to_string()),
                None => Err(screen::NONE.get().to_string()),
            }
        }
        (Control::Choice { options, .. }, Edit::Index(i)) => match options.get(*i) {
            Some(o) => one(o.clone()),
            None => Err(screen::NONE.get().to_string()),
        },
        // A custom input colour is a strict `#rrggbb`, as in the terminal UI.
        (Control::Text(_), Edit::Text(text))
            if shown == "ui.input_color_custom"
                && gitpoulpi_app::diff::Rgb::from_hex(text.trim()).is_none() =>
        {
            Err(screen::not_hex_color(&shown, format!("{:?}", text.trim())))
        }
        (Control::Combo { .. } | Control::Text(_) | Control::Area(_), Edit::Text(text)) => {
            one(text.trim().to_string())
        }
        (Control::Number { min, max, .. }, Edit::Text(text)) => {
            let n = whole(&shown, text)?;
            if n < *min || n > *max {
                return Err(screen::value_outside(&shown, n, *min, *max));
            }
            one(n.to_string())
        }
        (
            Control::Quantity {
                value,
                unit,
                units,
                max_total,
                allow_zero,
                unit_key,
            },
            edit,
        ) => {
            let (number, unit_ix) = match edit {
                Edit::Text(text) => (whole(&shown, text)?, *unit),
                Edit::Unit(i) => (*value, *i),
                _ => return Err(screen::NONE.get().to_string()),
            };
            let Some(u) = units.get(unit_ix) else {
                return Err(screen::NONE.get().to_string());
            };
            let total = number.saturating_mul(u.weight);
            let floor = i64::from(!*allow_zero);
            if number < floor || total > *max_total {
                let top = max_total / u.weight.max(1);
                return Err(screen::value_outside(&shown, number, floor, top));
            }
            Ok(vec![
                Write {
                    key: key.clone(),
                    value: total.to_string(),
                },
                Write {
                    key: stored_key(unit_key),
                    value: u.key.to_string(),
                },
            ])
        }
        _ => Err(screen::NONE.get().to_string()),
    }
}

/// The code of the `index`th language option: the options are `language_options(current)` for some
/// current language, whose `language_choices` order they follow.
fn language_code(options: &[String], index: usize) -> Option<&'static str> {
    use gitpoulpi_app::settings::{language_choices, language_options};
    gitpoulpi_config::UiLanguage::ALL
        .iter()
        .find(|current| language_options(**current) == options)
        .and_then(|current| language_choices(*current).get(index).map(|l| l.as_str()))
}

fn whole(key: &str, text: &str) -> Result<i64, String> {
    text.trim()
        .parse::<i64>()
        .map_err(|_| screen::not_whole_number(key, format!("{:?}", text.trim())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use gitpoulpi_app::settings::{Row, Target};

    fn item(key: &str, control: Control) -> Item {
        Item {
            row: Row::plain("x", control, Target::None),
            key: Some(key.to_string()),
        }
    }

    #[test]
    fn a_number_outside_its_limits_is_refused() {
        let it = item(
            "general.undo_depth",
            Control::Number {
                value: 5,
                min: 1,
                max: 100,
                switch: None,
            },
        );
        assert!(plan(&it, &Edit::Text("500".into())).is_err());
        assert!(plan(&it, &Edit::Text("abc".into())).is_err());
        assert_eq!(
            plan(&it, &Edit::Text(" 20 ".into())).unwrap(),
            vec![Write {
                key: "general.undo_depth".into(),
                value: "20".into()
            }]
        );
    }

    #[test]
    fn a_choice_writes_the_stored_word() {
        let it = item(
            "ui.diff_layout",
            Control::Choice {
                options: vec!["inline".into(), "split".into()],
                index: 0,
            },
        );
        assert_eq!(plan(&it, &Edit::Index(1)).unwrap()[0].value, "split");
        assert!(plan(&it, &Edit::Index(9)).is_err());
    }

    #[test]
    fn a_per_interface_unit_key_goes_to_the_desktop_file() {
        assert_eq!(stored_key("ui.minimap"), "desktop.ui.minimap");
        assert_eq!(stored_key("general.undo_depth"), "general.undo_depth");
    }

    #[test]
    fn the_launcher_name_and_colour_are_the_desktops_own() {
        assert_eq!(stored_key("installation.name"), "installation.desktop_name");
        assert_eq!(
            stored_key("installation.logo_color"),
            "installation.desktop_logo_color"
        );
        assert_eq!(
            stored_key("installation.name_with_version"),
            "installation.name_with_version"
        );
    }
}
