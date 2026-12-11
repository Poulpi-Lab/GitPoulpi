//! The desktop colour (`desktop_logo_color`) and the terminal colour (`logo_color`) of one installation
//! are independent: empty, the desktop wears the terminal colour (an entry from before the split keeps
//! its look); a change of the terminal colour pins the desktop colour first, so neither frontend's pick
//! ever repaints the other, for every kind and for the primary too.

use super::*;

#[test]
fn an_empty_desktop_colour_wears_the_terminal_colour_and_an_own_one_wins() {
    let mut config = Config::default();
    let a = pinned("a");
    with(
        &mut config,
        &a,
        InstallationEntry {
            logo_color: "teal".into(),
            ..new_entry(&a, String::new())
        },
    );
    let eff = effective(&config, &a);
    assert_eq!(eff.desktop_logo_color, "teal");
    config
        .installation
        .settings
        .get_mut(&a.id)
        .unwrap()
        .desktop_logo_color = "magenta".into();
    let eff = effective(&config, &a);
    assert_eq!(
        (eff.logo_color.as_str(), eff.desktop_logo_color.as_str()),
        ("teal", "magenta")
    );
    // The dev default and the primary's `ui.logo_color` are followed the same way.
    let dev = Identity {
        kind: Kind::Dev,
        ..pinned("d")
    };
    assert_eq!(effective(&config, &dev).desktop_logo_color, DEV_LOGO_COLOR);
    config.installation.primary = Some(dev.id.clone());
    config.ui.logo_color = "ocean".into();
    assert_eq!(effective(&config, &dev).desktop_logo_color, "ocean");
}

#[test]
fn pinning_keeps_what_the_desktop_wears_for_every_kind() {
    // An entry wearing its own terminal colour.
    let mut e = InstallationEntry {
        logo_color: "teal".into(),
        ..InstallationEntry::default()
    };
    pin_desktop_logo_color(&mut e, false, "violet");
    assert_eq!(e.desktop_logo_color, "teal");
    // An own desktop colour is never moved.
    e.logo_color = "green".into();
    pin_desktop_logo_color(&mut e, false, "violet");
    assert_eq!(e.desktop_logo_color, "teal");
    // The primary with no entry colour wears `ui.logo_color`.
    let mut e = InstallationEntry::default();
    pin_desktop_logo_color(&mut e, true, "violet");
    assert_eq!(e.desktop_logo_color, "violet");
    // A dev entry with nothing set wears the dev default.
    let mut e = InstallationEntry {
        kind: Kind::Dev,
        ..InstallationEntry::default()
    };
    pin_desktop_logo_color(&mut e, false, "violet");
    assert_eq!(e.desktop_logo_color, DEV_LOGO_COLOR);
    // Nothing set anywhere: the build's default colourway, named so it is not empty (empty follows).
    for kind in [Kind::Install, Kind::Cargo, Kind::Portable, Kind::Pinned] {
        let mut e = InstallationEntry {
            kind,
            ..InstallationEntry::default()
        };
        pin_desktop_logo_color(&mut e, true, "");
        assert_eq!(e.desktop_logo_color, DESKTOP_DEFAULT_LOGO, "{kind:?}");
    }
}

#[test]
fn a_primary_handover_leaves_both_desktop_colours_where_they_were() {
    let (a, b) = (pinned("a"), pinned("b"));
    let mut config = Config::default();
    config.ui.logo_color = "violet".into();
    config.installation.primary = Some(a.id.clone());
    with(&mut config, &a, new_entry(&a, String::new()));
    with(
        &mut config,
        &b,
        InstallationEntry {
            logo_color: "sun".into(),
            ..new_entry(&b, String::new())
        },
    );
    let before_a = effective(&config, &a).desktop_logo_color;
    let before_b = effective(&config, &b).desktop_logo_color;
    assert_eq!((before_a.as_str(), before_b.as_str()), ("violet", "sun"));
    let plan = plan_primary(&config, &b).unwrap();
    let mut after = config.clone();
    after.installation = plan.installation;
    // B now owns `ui.*`, which takes B's terminal colour.
    after.ui.logo_color = plan.ui.unwrap().logo_color;
    assert_eq!(effective(&after, &a).desktop_logo_color, before_a);
    assert_eq!(effective(&after, &b).desktop_logo_color, before_b);
    // B picks another terminal colour as the primary (`ui.logo_color`): B's desktop does not move.
    after.ui.logo_color = "green".into();
    assert_eq!(effective(&after, &b).logo_color, "green");
    assert_eq!(effective(&after, &b).desktop_logo_color, before_b);
    // And back.
    let back = plan_resign(&after, &b.id).unwrap();
    after.installation = back.installation;
    assert_eq!(effective(&after, &b).desktop_logo_color, before_b);
    assert_eq!(effective(&after, &b).logo_color, "green");
}
