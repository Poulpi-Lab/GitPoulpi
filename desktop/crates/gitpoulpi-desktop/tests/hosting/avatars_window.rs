//! Headless tests of the author avatars in the Log: `ui.avatars = graph` puts a picture inside each
//! commit circle (the nodes grow to hold it), `author` puts a round one at the start of the Author
//! column, `both` does the two at once, `off` draws none; every picture fits the row height.

use crate::commit_ops_common;

use commit_ops_common::*;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gitpoulpi_desktop::graph::{AVATAR_NODE_R, CH};
use gitpoulpi_desktop::panels::log::pictures::{AvatarSetup, Shown, IDENTICON_PX};
use gitpoulpi_desktop::panels::log::LogPanel;
use gitpoulpi_link::avatar::testing::{png_of, Canned};
use gitpoulpi_testkit::isolate_process_env;
use gpui_kit::{px, AppContext as _, TestAppContext, VisualTestContext};

fn open_with(
    cx: &mut TestAppContext,
    placement: &str,
    fallback: &str,
) -> (
    gpui_kit::AnyWindowHandle,
    VisualTestContext,
    gitpoulpi_testkit::FixtureRepo,
) {
    let (w, v, _, _, repo) = open_full(cx, placement, fallback, None, "");
    (w, v, repo)
}

/// The window over a canned network (none when `canned` is `None`: every lookup fails) and a temporary
/// picture cache, with `ui.avatar_sources` set when `sources` is not empty. Also gives the Log and the network.
fn open_full(
    cx: &mut TestAppContext,
    placement: &str,
    fallback: &str,
    canned: Option<Arc<Canned>>,
    sources: &str,
) -> (
    gpui_kit::AnyWindowHandle,
    VisualTestContext,
    gpui_kit::Entity<LogPanel>,
    Arc<Canned>,
    gitpoulpi_testkit::FixtureRepo,
) {
    open_repo(cx, repo_with_side(), placement, fallback, canned, sources)
}

/// [`open_full`] on `repo`.
fn open_repo(
    cx: &mut TestAppContext,
    repo: gitpoulpi_testkit::FixtureRepo,
    placement: &str,
    fallback: &str,
    canned: Option<Arc<Canned>>,
    sources: &str,
) -> (
    gpui_kit::AnyWindowHandle,
    VisualTestContext,
    gpui_kit::Entity<LogPanel>,
    Arc<Canned>,
    gitpoulpi_testkit::FixtureRepo,
) {
    isolate_process_env();
    let canned = canned.unwrap_or_default();
    let cache = gitpoulpi_testkit::process_tempdir().unwrap();
    let setup = AvatarSetup {
        fetch: canned.clone(),
        cache_dir: Some(cache.path().to_path_buf()),
    };
    cx.update(|cx| cx.set_global(setup));
    std::mem::forget(cache);
    let prefs = gitpoulpi_testkit::process_tempdir().unwrap();
    let paths = gitpoulpi_config::ConfigPaths::for_dir(prefs.path());
    for (k, v) in [("ui.avatars", placement), ("ui.avatar_fallback", fallback)] {
        gitpoulpi_config::DesktopConfig::set_in_file(&paths, k, v).unwrap();
    }
    if !sources.is_empty() {
        gitpoulpi_config::set_in_file(&paths.config_file(), "ui.avatar_sources", sources).unwrap();
    }
    let (window, ws) = open(cx, repo.root(), prefs.path());
    std::mem::forget(prefs);
    wait_until(cx, "the Log", |cx| {
        ws.read_with(cx, |ws, cx| ws.log.read(cx).row_count()) >= 3
    });
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
    let v = VisualTestContext::from_window(window, cx);
    let log = ws.read_with(cx, |ws, _| ws.log.clone());
    (window, v, log, canned, repo)
}

fn redraw(cx: &mut TestAppContext, window: gpui_kit::AnyWindowHandle) {
    cx.run_until_parked();
    cx.update_window(window, |_, w, cx| {
        w.refresh();
        w.draw(cx).clear(cx);
    })
    .ok();
}

/// Redraws until `sel` is on screen (the lookups answer on their own thread).
fn wait_for_selector(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    v: &mut VisualTestContext,
    sel: &'static str,
) -> gpui_kit::Bounds<gpui_kit::Pixels> {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        redraw(cx, window);
        if let Some(b) = v.debug_bounds(sel) {
            return b;
        }
        assert!(Instant::now() < deadline, "{sel} never appeared");
        std::thread::sleep(Duration::from_millis(25));
    }
}

fn decode(image: &gpui_kit::Image) -> (u32, u32, Vec<u8>) {
    let mut reader = png::Decoder::new(std::io::Cursor::new(image.bytes()))
        .read_info()
        .unwrap();
    let mut buf = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut buf).unwrap();
    buf.truncate(info.buffer_size());
    (info.width, info.height, buf)
}

fn bounds(
    v: &mut VisualTestContext,
    sel: &'static str,
) -> Option<gpui_kit::Bounds<gpui_kit::Pixels>> {
    v.debug_bounds(sel)
}

#[gpui_kit::test]
fn avatars_sit_in_the_commit_circles_with_the_graph_placement(cx: &mut TestAppContext) {
    for fallback in ["identicon", "initials"] {
        let (_w, mut v, _repo) = open_with(cx, "graph", fallback);
        let b = bounds(&mut v, "log-avatar-graph-0").expect("an avatar in the first circle");
        assert!(
            b.size.width > px(8.0) && b.size.width < px(2.0 * AVATAR_NODE_R),
            "inside the ring: {b:?}"
        );
        assert!(b.size.height < px(CH), "fits the row height: {b:?}");
        assert!(
            bounds(&mut v, "log-avatar-author-0").is_none(),
            "none in the Author column"
        );
    }
}

#[gpui_kit::test]
fn the_author_placement_puts_a_round_picture_at_the_start_of_the_column(cx: &mut TestAppContext) {
    let (_w, mut v, _repo) = open_with(cx, "author", "initials");
    let b = bounds(&mut v, "log-avatar-author-0").expect("an avatar in the Author column");
    assert!(b.size.height <= px(CH) && b.size.width == b.size.height);
    assert!(
        bounds(&mut v, "log-avatar-graph-0").is_none(),
        "none in the circles"
    );
}

/// `both`: a picture inside each commit circle and a round one at the start of the Author column, and
/// the Author column is measured with room for it.
///
/// Falsified: `includes_graph` without `Both` loses the circle's picture, `includes_author` without it
/// loses the column's (red either way).
#[gpui_kit::test]
fn the_both_placement_puts_avatars_in_the_circles_and_the_author_column(cx: &mut TestAppContext) {
    let (_w, mut v, _repo) = open_with(cx, "both", "initials");
    let g = bounds(&mut v, "log-avatar-graph-0").expect("an avatar in the first circle");
    assert!(
        g.size.width > px(8.0) && g.size.width < px(2.0 * AVATAR_NODE_R),
        "inside the ring: {g:?}"
    );
    let a = bounds(&mut v, "log-avatar-author-0").expect("an avatar in the Author column");
    assert!(a.size.height <= px(CH) && a.size.width == a.size.height);
}

#[gpui_kit::test]
fn no_avatar_is_drawn_when_they_are_off(cx: &mut TestAppContext) {
    let (_w, mut v, _repo) = open_with(cx, "off", "identicon");
    assert!(bounds(&mut v, "log-avatar-graph-0").is_none());
    assert!(bounds(&mut v, "log-avatar-author-0").is_none());
}

/// A merge has no picture in its circle (nor the author's hover the picture carries): it is a filled
/// dot in its lane's colour, smaller than the avatar circles (`takes_avatar`). The commits around it
/// keep theirs.
///
/// Falsified: letting a merge take an avatar again (`avatarable`) puts a picture in row 0 (red).
#[gpui_kit::test]
fn a_merge_is_a_filled_dot_and_has_no_avatar(cx: &mut TestAppContext) {
    use gitpoulpi_desktop::graph::Mark;
    let repo = repo_with_side();
    repo.git(&["merge", "-q", "--no-ff", "side", "-m", "merge side"]);
    let (window, mut v, log, _, _repo) = open_repo(cx, repo, "graph", "initials", None, "");
    redraw(cx, window);
    let parents = log.read_with(&v, |l, _| l.graph().nodes[0].parents.len());
    assert_eq!(parents, 2, "row 0 is the merge");
    assert!(
        bounds(&mut v, "log-avatar-graph-0").is_none(),
        "no picture in the merge's circle"
    );
    assert!(
        bounds(&mut v, "log-avatar-graph-1").is_some(),
        "the commit under it keeps its picture"
    );
    let marks = |v: &mut VisualTestContext, ix: usize| {
        log.read_with(v, |l, _| {
            l.row_graphic(ix).expect("a graph row").node_marks(true)
        })
    };
    let (merge, commit) = (marks(&mut v, 0), marks(&mut v, 1));
    match merge.as_slice() {
        [Mark::Disc { r: dot }] => {
            let Some(Mark::Ring { r: big, half_w }) = commit.first() else {
                panic!("a commit is a ring: {commit:?}")
            };
            assert!(
                *dot < big + half_w,
                "smaller than an avatar circle: {merge:?} {commit:?}"
            );
        }
        other => panic!("a merge is one filled dot: {other:?}"),
    }
}

const EMAIL: &str = "testkit@gitpoulpi.local";

fn gravatar_red() -> Arc<Canned> {
    Arc::new(Canned::default().on("gravatar", 200, &png_of((200, 10, 10))))
}

fn assert_red(image: &gpui_kit::Image) {
    let (w, h, data) = decode(image);
    let at = ((h / 2 * w + w / 2) * 4) as usize;
    assert_eq!(&data[at..at + 3], &[200, 10, 10], "the canned picture");
}

#[gpui_kit::test]
fn a_found_picture_replaces_the_fallback_in_the_graph_circle(cx: &mut TestAppContext) {
    let (w, mut v, log, canned, _repo) =
        open_full(cx, "graph", "identicon", Some(gravatar_red()), "");
    wait_for_selector(cx, w, &mut v, "log-avatar-picture-0");
    assert!(canned.calls_to("gravatar") >= 1);
    let pictures = log.read_with(cx, |l, _| l.pictures());
    match pictures.shown(EMAIL, "", gitpoulpi_config::AvatarFallback::Identicon) {
        Shown::Picture(image) => assert_red(&image),
        _ => panic!("the author has a picture"),
    }
    assert!(v.debug_bounds("log-avatar-author-0").is_none());
}

#[gpui_kit::test]
fn a_found_picture_replaces_the_fallback_in_the_author_column(cx: &mut TestAppContext) {
    let (w, mut v, _log, _, _repo) = open_full(cx, "author", "initials", Some(gravatar_red()), "");
    let b = wait_for_selector(cx, w, &mut v, "log-avatar-picture-0");
    assert!(b.size.width == b.size.height && b.size.height <= px(CH));
    assert!(v.debug_bounds("log-avatar-initials-0").is_none());
    assert!(v.debug_bounds("log-avatar-author-0").is_some());
}

#[gpui_kit::test]
fn the_identicon_is_the_shared_one_while_no_picture_is_known(cx: &mut TestAppContext) {
    // No rule on the canned network: every lookup fails, the fallback stays.
    let (w, mut v, log, _, _repo) = open_full(cx, "graph", "identicon", None, "");
    wait_for_selector(cx, w, &mut v, "log-avatar-identicon-0");
    let pictures = log.read_with(cx, |l, _| l.pictures());
    let Shown::Identicon(image) =
        pictures.shown(EMAIL, "", gitpoulpi_config::AvatarFallback::Identicon)
    else {
        panic!("the identicon stands in");
    };
    let want = gitpoulpi_app::avatar::identicon::rgba(EMAIL, IDENTICON_PX);
    let (iw, ih, data) = decode(&image);
    assert_eq!((iw, ih), (want.width, want.height));
    assert_eq!(data, want.data, "the same pixels as the terminal UI's");
}

#[gpui_kit::test]
fn sources_without_a_connected_host_ask_nobody_and_show_the_fallback(cx: &mut TestAppContext) {
    // `hosting` only, and no code host is connected: Gravatar is not asked, the picture never comes.
    let (w, mut v, _log, canned, _repo) =
        open_full(cx, "graph", "identicon", Some(gravatar_red()), "hosting");
    wait_for_selector(cx, w, &mut v, "log-avatar-identicon-0");
    for _ in 0..20 {
        redraw(cx, w);
        std::thread::sleep(Duration::from_millis(25));
    }
    assert_eq!(
        canned.calls_to("gravatar"),
        0,
        "{:?}",
        canned.calls.lock().unwrap()
    );
    assert!(v.debug_bounds("log-avatar-picture-0").is_none());
    assert!(v.debug_bounds("log-avatar-identicon-0").is_some());
}

#[gpui_kit::test]
fn off_fetches_nothing(cx: &mut TestAppContext) {
    let (w, mut v, _log, canned, _repo) =
        open_full(cx, "off", "identicon", Some(gravatar_red()), "");
    for _ in 0..10 {
        redraw(cx, w);
        std::thread::sleep(Duration::from_millis(25));
    }
    assert!(canned.calls.lock().unwrap().is_empty());
    assert!(v.debug_bounds("log-avatar-picture-0").is_none());
}

/// Rests the pointer on `sel` until its tooltip shows (the tooltip's delay runs on the test clock, the row it
/// reads may still be on its way from the daemon) and says what the tooltip read; `None` when none came.
fn tip_on(
    cx: &mut TestAppContext,
    window: gpui_kit::AnyWindowHandle,
    v: &mut VisualTestContext,
    sel: &'static str,
) -> Option<String> {
    use gitpoulpi_desktop::panels::log::tips;
    tips::forget_last();
    let at = v
        .debug_bounds(sel)
        .unwrap_or_else(|| panic!("{sel}"))
        .center();
    v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        redraw(cx, window);
        cx.executor().advance_clock(Duration::from_millis(900));
        if let Some(tip) = tips::last_shown() {
            return Some(tip);
        }
        if Instant::now() > deadline {
            return None;
        }
        // The pointer is put back on the avatar (a redraw that moved the rows leaves no hover).
        let at = v.debug_bounds(sel).map(|b| b.center()).unwrap_or(at);
        v.simulate_mouse_move(at, None, gpui_kit::Modifiers::default());
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[gpui_kit::test]
fn the_avatar_in_a_commit_circle_says_its_author_on_hover(cx: &mut TestAppContext) {
    // The pointer resting on the avatar of a commit circle: the author's name and address, as the Author
    // column's avatar says them.
    let (w, mut v, _repo) = open_with(cx, "graph", "initials");
    let tip = tip_on(cx, w, &mut v, "log-avatar-graph-0").expect("a tooltip on the graph avatar");
    assert!(
        tip.contains(EMAIL) && tip.contains('<'),
        "name and email: {tip:?}"
    );
}

#[gpui_kit::test]
fn the_avatar_in_the_author_column_says_its_author_on_hover(cx: &mut TestAppContext) {
    let (w, mut v, _repo) = open_with(cx, "author", "initials");
    let tip = tip_on(cx, w, &mut v, "log-avatar-author-0").expect("a tooltip on the author avatar");
    assert!(
        tip.contains(EMAIL) && tip.contains('<'),
        "name and email: {tip:?}"
    );
}

/// An avatar is made at the device pixels it covers (its logical size times the window's scale factor), from
/// the picture's source and never enlarged: a 2x window gets a picture twice as wide as a 1x one, the
/// identicon is drawn at that size too, and the commit details' avatar is about two text lines high.
///
/// Falsified: with `shown_at` ignoring the side, both widths are the stored 64 px and this is red.
#[gpui_kit::test]
fn an_avatar_is_made_at_the_device_pixels_it_covers(cx: &mut TestAppContext) {
    let (w, mut v, log, _, _repo) = open_full(cx, "graph", "identicon", Some(gravatar_red()), "");
    wait_for_selector(cx, w, &mut v, "log-avatar-picture-0");
    let pictures = log.read_with(cx, |l, _| l.pictures());
    let width = |side: u32| match pictures.shown_at(
        EMAIL,
        "",
        gitpoulpi_config::AvatarFallback::Identicon,
        side,
    ) {
        Shown::Picture(image) => decode(&image).0,
        _ => panic!("the author has a picture"),
    };
    use gitpoulpi_desktop::panels::log::pictures::{device_px, set_device_scale};
    set_device_scale(1.0);
    assert_eq!(device_px(17.0), 17);
    set_device_scale(2.0);
    assert_eq!(device_px(17.0), 34);
    // The canned picture is 8 px wide: scaled down to the side asked, never enlarged past its source.
    assert_eq!(width(6), 6, "made at the device pixels");
    assert_eq!(width(4), 4);
    assert_eq!(width(34), 8, "never enlarged");
    set_device_scale(1.0);
    // The identicon of an author with no picture is drawn at the requested size.
    let (w2, mut v2, log2, _, _repo2) = open_full(cx, "graph", "identicon", None, "");
    wait_for_selector(cx, w2, &mut v2, "log-avatar-identicon-0");
    let pictures = log2.read_with(cx, |l, _| l.pictures());
    let Shown::Identicon(image) =
        pictures.shown_at(EMAIL, "", gitpoulpi_config::AvatarFallback::Identicon, 34)
    else {
        panic!("the identicon stands in");
    };
    assert_eq!(decode(&image).0, 34);
}

/// The commit details draw the author's avatar square, uncropped; the Log's rows keep their round ones.
/// The same `Shape` decides both the corner radius and the element's name (`-square`).
///
/// Falsified: the details drawing a round avatar again (`draw` for `draw_square`) leaves no square one (red).
#[gpui_kit::test]
fn the_commit_details_avatar_is_square_and_the_log_rows_stay_round(cx: &mut TestAppContext) {
    for fallback in ["initials", "identicon"] {
        let (w, mut v, _repo) = open_with(cx, "author", fallback);
        let kind = fallback;
        let square: &'static str = format!("log-avatar-{kind}-9000-square").leak();
        let round_details: &'static str = format!("log-avatar-{kind}-9000").leak();
        let row: &'static str = format!("log-avatar-{kind}-0").leak();
        let row_square: &'static str = format!("log-avatar-{kind}-0-square").leak();
        let b = wait_for_selector(cx, w, &mut v, square);
        assert!(b.size.width == b.size.height, "a square: {b:?}");
        assert!(
            bounds(&mut v, round_details).is_none(),
            "no round crop in the details"
        );
        assert!(
            bounds(&mut v, row).is_some(),
            "the Log's row keeps its round avatar"
        );
        assert!(bounds(&mut v, row_square).is_none());
    }
}
