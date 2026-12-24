use super::*;
use ratatui::backend::TestBackend;
use ratatui::Terminal;

fn wrapped(text: &str, width: u16, max_lines: u16) -> (Vec<String>, u16) {
    let mut terminal = Terminal::new(TestBackend::new(width, 6)).unwrap();
    let mut drawn = 0;
    terminal
        .draw(|f| {
            let area = f.area();
            drawn = put_wrapped(
                &mut Canvas::new(f.buffer_mut()),
                area,
                0,
                0,
                text,
                Style::default(),
                max_lines,
            );
        })
        .unwrap();
    let buf = terminal.backend().buffer().clone();
    let rows = (0..buf.area.height)
        .map(|y| {
            (0..buf.area.width)
                .map(|x| buf[(x, y)].symbol())
                .collect::<String>()
                .replace(' ', "")
                .to_string()
        })
        .collect();
    (rows, drawn)
}

#[test]
fn put_wrapped_pins_wrapping_clipping_and_empty_text() {
    let (rows, drawn) = wrapped("aaa bbb ccc", 7, 4);
    assert_eq!((&rows[0][..], &rows[1][..], drawn), ("aaabbb", "ccc", 2));
    let (rows, drawn) = wrapped("aaa bbb ccc", 7, 1);
    assert_eq!(
        (&rows[0][..], &rows[1][..], drawn),
        ("aaabb\u{2026}", "", 1)
    );
    let (rows, drawn) = wrapped("abcdefghij", 4, 4);
    assert_eq!(
        (&rows[0][..], &rows[1][..], &rows[2][..], drawn),
        ("abcd", "efgh", "ij", 3)
    );
    let (_, drawn) = wrapped("", 7, 4);
    assert_eq!(drawn, 1);
    let (rows, drawn) = wrapped("日本 語テ キ", 5, 4);
    assert_eq!(
        (&rows[0][..], &rows[1][..], &rows[2][..], drawn),
        ("日本", "語テ", "キ", 3)
    );
}

#[test]
fn styled_pieces_wrap_as_one_text_and_lose_nothing() {
    let (a, b) = (Style::default(), Style::default().bold());
    let pieces = [
        ("权限范围：".to_string(), a),
        ("repo, read:user".to_string(), b),
        ("，以及更多。".to_string(), a),
    ];
    let lines = super::super::render_forms::wrap_pieces(&pieces, 12);
    let texts: Vec<String> = lines
        .iter()
        .map(|l| l.iter().map(|s| s.content.as_ref()).collect())
        .collect();
    assert!(texts.iter().all(|t| display_width(t) <= 12), "{texts:?}");
    assert_eq!(
        texts.concat().replace(' ', ""),
        "权限范围：repo,read:user，以及更多。"
    );
    for span in lines.iter().flatten() {
        assert_eq!(span.style == b, span.content.is_ascii(), "{span:?}");
    }
}
