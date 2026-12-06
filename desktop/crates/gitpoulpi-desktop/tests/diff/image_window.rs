//! Headless tests of the image view on the real main window: the before and after of an image diff (the
//! working changes' two halves and a new file), the File View of a picture, zoom / fit / 1:1 on the shared
//! viewport, split and inline with Tab and the divider keys, the default program and the editor list, and
//! closing. Fixture repositories with small generated PNG files and a temporary config directory.

use crate::commit_ops_common;

use std::sync::Mutex;

use commit_ops_common::*;
use gitpoulpi_app::image_view::viewport::Zoom;
use gitpoulpi_desktop::app::Workspace;
use gitpoulpi_desktop::commands::file_ops;
use gitpoulpi_desktop::panels::file_views::image::ImagePanel;
use gitpoulpi_desktop::ref_target::FileSide;
use gitpoulpi_testkit::{isolate_process_env, FixtureRepo, FixtureRepoBuilder};
use gpui_kit::{AnyWindowHandle, AppContext as _, Entity, TestAppContext};

static SPAWNED: Mutex<Vec<Vec<String>>> = Mutex::new(Vec::new());

/// A PNG of `w` x `h` pixels of one colour, written with stored deflate blocks (no compression library).
#[allow(clippy::same_item_push)]
pub fn png(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
    fn crc32(bytes: &[u8]) -> u32 {
        let mut crc = 0xffff_ffffu32;
        for &b in bytes {
            crc ^= u32::from(b);
            for _ in 0..8 {
                crc = if crc & 1 == 1 {
                    (crc >> 1) ^ 0xedb8_8320
                } else {
                    crc >> 1
                };
            }
        }
        !crc
    }
    fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
        out.extend((data.len() as u32).to_be_bytes());
        let mut body = kind.to_vec();
        body.extend(data);
        out.extend(&body);
        out.extend(crc32(&body).to_be_bytes());
    }
    let mut raw = Vec::new();
    for _ in 0..h {
        raw.push(0);
        for _ in 0..w {
            raw.extend(rgb);
        }
    }
    // zlib: header, one stored block per 60000 bytes, adler32.
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(60000).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend((b.len() as u16).to_le_bytes());
        z.extend((!(b.len() as u16)).to_le_bytes());
        z.extend(*b);
    }
    let (mut a, mut b) = (1u32, 0u32);
    for &x in &raw {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    z.extend(((b << 16) | a).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend(w.to_be_bytes());
    ihdr.extend(h.to_be_bytes());
    ihdr.extend([8, 2, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

fn write(repo: &FixtureRepo, name: &str, bytes: &[u8]) {
    std::fs::write(repo.root().join(name), bytes).unwrap();
}

/// pic.png is committed 4x4 red; the working copy is 8x6 blue.
fn image_repo() -> FixtureRepo {
    isolate_process_env();
    let repo = FixtureRepoBuilder::new()
        .unwrap()
        .with_initial()
        .unwrap()
        .build();
    write(&repo, "pic.png", &png(4, 4, [200, 20, 20]));
    repo.git(&["add", "pic.png"]);
    repo.git(&["commit", "-q", "-m", "add pic"]);
    write(&repo, "pic.png", &png(8, 6, [20, 20, 200]));
    repo
}

fn record_spawns() {
    file_ops::set_spawner(|argv, _| {
        SPAWNED
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(argv.to_vec());
        Ok(())
    });
}

/// Whether an argument of a recorded start contains `needle`, either separator matching the other
/// (Windows paths have `\`).
fn spawned_with(needle: &str) -> bool {
    let needle = needle.replace('\\', "/");
    SPAWNED
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .iter()
        .any(|argv| argv.iter().any(|a| a.replace('\\', "/").contains(&needle)))
}

fn paint(cx: &mut TestAppContext, window: AnyWindowHandle) {
    for _ in 0..3 {
        cx.update_window(window, |_, w, cx| {
            w.refresh();
            w.draw(cx).clear(cx);
        })
        .ok();
        cx.run_until_parked();
    }
}

/// The WIP row, its file selected, the diff opened by the dispatcher.
fn open_wip_diff(
    cx: &mut TestAppContext,
    repo: &FixtureRepo,
    side: FileSide,
    file: &str,
) -> (AnyWindowHandle, Entity<Workspace>, Entity<ImagePanel>) {
    record_spawns();
    let (window, ws) = open_log(cx, repo, 2);
    ws.update(cx, |ws, cx| ws.log.update(cx, |l, cx| l.select(0, cx)));
    wait_until(cx, "the file in the working changes", |cx| {
        ws.update(cx, |ws, cx| {
            ws.right.update(cx, |r, cx| r.select_file(file, side, cx));
            ws.right
                .read(cx)
                .current_file()
                .is_some_and(|(p, _)| p == file)
        })
    });
    run(cx, window, "status.open_diff");
    wait_until(cx, "the image view", |cx| {
        ws.read_with(cx, |ws, _| ws.image_view().is_some())
    });
    let panel = ws.read_with(cx, |ws, _| ws.image_view().cloned()).unwrap();
    wait_until(cx, "the pictures", |cx| {
        panel.read_with(cx, |p, _| {
            let both = p.pic(1).is_some() && (p.pic(0).is_some() || p.spec().before.is_none());
            both
        })
    });
    paint(cx, window);
    (window, ws, panel)
}

fn zoom(cx: &mut TestAppContext, panel: &Entity<ImagePanel>) -> Zoom {
    panel.read_with(cx, |p, _| p.viewport().zoom)
}

#[gpui_kit::test]
fn the_unstaged_diff_of_a_picture_shows_the_index_and_the_disk_side_by_side(
    cx: &mut TestAppContext,
) {
    let repo = image_repo();
    let (window, ws, panel) = open_wip_diff(cx, &repo, FileSide::Unstaged, "pic.png");
    panel.read_with(cx, |p, _| {
        assert!(p.is_diff());
        // Before: the committed 4x4 (the index); after: the 8x6 on disk.
        let (before, after) = (p.pic(0).unwrap(), p.pic(1).unwrap());
        assert_eq!((before.info.width, before.info.height), (4, 4));
        assert_eq!((after.info.width, after.info.height), (8, 6));
        assert!(p.info_line().contains("4\u{d7}4") && p.info_line().contains("8\u{d7}6"));
    });
    assert!(ws.read_with(cx, |ws, _| ws.view_open() && !ws.diff_is_open()));

    // Zoom: `+` leaves Fit, `0` goes back, `1` is actual size, `-` zooms out.
    assert_eq!(zoom(cx, &panel), Zoom::Fit);
    press(cx, window, "+");
    let Zoom::Scale(zoomed) = zoom(cx, &panel) else {
        panic!("zoomed in");
    };
    press(cx, window, "-");
    let Zoom::Scale(back) = zoom(cx, &panel) else {
        panic!("still scaled");
    };
    assert!(back < zoomed);
    press(cx, window, "0");
    assert_eq!(zoom(cx, &panel), Zoom::Fit);
    press(cx, window, "1");
    assert_eq!(zoom(cx, &panel), Zoom::Scale(1.0));
    press(cx, window, "0");

    // The divider moves with Alt+Right / Alt+Left and returns with Alt+0.
    assert_eq!(panel.read_with(cx, |p, _| p.divider_pct()), 50);
    press(cx, window, "alt-right");
    assert_eq!(panel.read_with(cx, |p, _| p.divider_pct()), 55);
    press(cx, window, "alt-left alt-left");
    assert_eq!(panel.read_with(cx, |p, _| p.divider_pct()), 45);
    press(cx, window, "alt-0");
    assert_eq!(panel.read_with(cx, |p, _| p.divider_pct()), 50);

    // Split (the palette's row) then Inline (`m`): Tab shows the other picture.
    run(cx, window, "palette.diff_mode_split");
    assert!(panel.read_with(cx, |p, _| p.is_split()));
    press(cx, window, "m");
    assert!(!panel.read_with(cx, |p, _| p.is_split()));
    assert_eq!(panel.read_with(cx, |p, _| p.shown_inline_side()), 1);
    // Inline, one viewport serves both sides in the after's units (the terminal UI's `synced`): the 4x4
    // before flipped in at the 8x6 after's 1:1 is drawn at the same size, 200%.
    press(cx, window, "1");
    paint(cx, window);
    let pct = |cx: &mut TestAppContext| panel.read_with(cx, |p, _| p.zoom_text());
    assert_eq!(pct(cx), "100%");
    press(cx, window, "tab");
    assert_eq!(panel.read_with(cx, |p, _| p.shown_inline_side()), 0);
    paint(cx, window);
    assert_eq!(pct(cx), "200%");
    press(cx, window, "0");
    // The palette's Split row sets the layout while the view is open.
    run(cx, window, "palette.diff_mode_split");
    assert!(panel.read_with(cx, |p, _| p.is_split()));

    // `o` opens the file on disk in the default program: the real file, not a copy.
    press(cx, window, "o");
    let on_disk = repo.root().join("pic.png").to_string_lossy().into_owned();
    assert!(
        spawned_with(&on_disk),
        "{:?}",
        SPAWNED.lock().unwrap_or_else(|e| e.into_inner())
    );
    // Shift+O lists the editors; an answer runs one.
    press(cx, window, "shift-o");
    assert!(dialog_open(cx, window), "the editor list opens");
    answer(cx, window, 0);
    assert!(
        spawned_with(&on_disk),
        "{:?}",
        SPAWNED.lock().unwrap_or_else(|e| e.into_inner())
    );

    // Esc closes the view.
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.image_view().is_none() && !ws.view_open()));
}

#[gpui_kit::test]
fn a_new_picture_has_one_pane_and_the_staged_half_reads_head_and_the_index(
    cx: &mut TestAppContext,
) {
    let repo = image_repo();
    write(&repo, "new.png", &png(3, 3, [10, 200, 10]));
    let (window, ws, panel) = open_wip_diff(cx, &repo, FileSide::Unstaged, "new.png");
    panel.read_with(cx, |p, _| {
        assert!(p.spec().before.is_none() && !p.is_diff());
        assert_eq!(p.pic(1).unwrap().info.width, 3);
    });
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.image_view().is_none()));

    // Stage pic.png: the Staged half compares HEAD (4x4) with the index (8x6).
    repo.git(&["add", "pic.png"]);
    let (window, ws, panel) = open_wip_diff(cx, &repo, FileSide::Staged, "pic.png");
    panel.read_with(cx, |p, _| {
        assert!(p.is_diff());
        assert_eq!(p.pic(0).unwrap().info.width, 4);
        assert_eq!(p.pic(1).unwrap().info.width, 8);
    });
    // The temporary copy of a version that is not on disk is read-only and outside the repository.
    press(cx, window, "o");
    assert!(
        spawned_with("/index/pic.png"),
        "{:?}",
        SPAWNED.lock().unwrap_or_else(|e| e.into_inner())
    );
    let _ = ws;
}

#[gpui_kit::test]
fn the_file_view_of_a_picture_is_one_pane_at_the_revision(cx: &mut TestAppContext) {
    let repo = image_repo();
    record_spawns();
    let (window, ws) = open_log(cx, &repo, 2);
    // The committed version: select the commit, its file, then the palette's File View.
    let head = oid_of_head(&repo);
    select(cx, &ws, head);
    ws.update(cx, |ws, cx| {
        ws.right
            .update(cx, |r, cx| r.select_file("pic.png", FileSide::Commit, cx))
    });
    run(cx, window, "palette.file_view");
    wait_until(cx, "the picture", |cx| {
        ws.read_with(cx, |ws, cx| {
            ws.image_view().is_some_and(|i| i.read(cx).pic(1).is_some())
        })
    });
    let panel = ws.read_with(cx, |ws, _| ws.image_view().cloned()).unwrap();
    panel.read_with(cx, |p, _| {
        assert!(!p.is_diff());
        assert_eq!(p.pic(1).unwrap().info.width, 4);
    });
    // The commit's version is not the file on disk: the editor gets a read-only copy.
    press(cx, window, "o");
    let rev = gitpoulpi_core::domain::short(head);
    assert!(
        spawned_with(&format!("/{rev}/pic.png")),
        "{:?}",
        SPAWNED.lock().unwrap_or_else(|e| e.into_inner())
    );
    press(cx, window, "escape");
    assert!(ws.read_with(cx, |ws, _| ws.image_view().is_none()));
}
