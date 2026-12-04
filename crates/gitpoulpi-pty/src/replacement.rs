//! Keeps U+FFFD (the replacement character) on the cell grid.
//!
//! A terminal draws `\u{fffd}` like any other one-column character, and the
//! TUI prints it wherever a lossy decode met bytes it could not read. `vt100`
//! (since 0.16) hands it to `Callbacks::unhandled_char` instead and does not
//! move the cursor, so the grid disagrees with every real terminal: the
//! character vanishes, the rest of the line shifts left, and a later frame
//! that overwrites only that cell lands on its neighbour (`naïve` read back
//! as `naïe`). The callback gets no way to draw the character.
//!
//! So the character is swapped for a stand-in on the way in (a code point
//! from the last private-use plane, which nothing the TUI draws uses), and
//! swapped back wherever text is read off the grid ([`restore`]).

/// U+FFFD in UTF-8.
const FFFD: &[u8] = "\u{fffd}".as_bytes();

/// What the parser is given in place of U+FFFD: one column wide, drawn like
/// any other character.
pub const STAND_IN: char = '\u{10fffd}';

#[derive(Default)]
pub struct ReplacementKeeper {
    /// The start of a U+FFFD whose last bytes have not arrived yet.
    held: Vec<u8>,
}

impl ReplacementKeeper {
    /// `chunk` with every U+FFFD replaced by [`STAND_IN`].
    pub fn feed(&mut self, chunk: &[u8]) -> Vec<u8> {
        let mut bytes = std::mem::take(&mut self.held);
        bytes.extend_from_slice(chunk);
        let mut stand_in = [0u8; 4];
        let stand_in = STAND_IN.encode_utf8(&mut stand_in).as_bytes();
        let mut out = Vec::with_capacity(bytes.len());
        let mut i = 0;
        while i < bytes.len() {
            let rest = &bytes[i..];
            if rest.starts_with(FFFD) {
                out.extend_from_slice(stand_in);
                i += FFFD.len();
            } else if rest.len() < FFFD.len() && FFFD.starts_with(rest) {
                self.held = rest.to_vec();
                break;
            } else {
                out.push(bytes[i]);
                i += 1;
            }
        }
        out
    }
}

/// `text` read off the grid, with U+FFFD back where the stand-in is.
pub fn restore(text: String) -> String {
    if text.contains(STAND_IN) {
        text.replace(STAND_IN, "\u{fffd}")
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_replacement_character_becomes_the_stand_in() {
        let mut keeper = ReplacementKeeper::default();
        let out = keeper.feed("na\u{fffd}ve".as_bytes());
        assert_eq!(String::from_utf8(out).unwrap(), "na\u{10fffd}ve");
    }

    #[test]
    fn a_replacement_character_split_across_reads_is_still_swapped() {
        let mut keeper = ReplacementKeeper::default();
        let mut out = keeper.feed(b"na\xef");
        out.extend(keeper.feed(b"\xbf"));
        out.extend(keeper.feed(b"\xbdve"));
        assert_eq!(String::from_utf8(out).unwrap(), "na\u{10fffd}ve");
    }

    #[test]
    fn other_text_passes_through() {
        let mut keeper = ReplacementKeeper::default();
        let text = "caf\u{e9} \u{ef}\u{bf} \x1b[1;3H\u{2500}";
        assert_eq!(keeper.feed(text.as_bytes()), text.as_bytes());
    }

    #[test]
    fn the_grid_keeps_the_column_and_restore_gives_the_character_back() {
        let mut keeper = ReplacementKeeper::default();
        let size = std::num::NonZeroU16::new(20).unwrap();
        let mut parser = vt100::Parser::new(size, size, 0);
        // The second frame rewrites only the third cell, as ratatui does.
        parser.process(&keeper.feed("na\u{fffd}ve\x1b[1;3H".as_bytes()));
        assert_eq!(restore(parser.screen().contents()), "na\u{fffd}ve");
        parser.process(&keeper.feed("\u{ef}".as_bytes()));
        assert_eq!(restore(parser.screen().contents()), "na\u{ef}ve");
    }
}
