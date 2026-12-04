//! The wire between GitPoulpi and its WSL helper: binary frames over the
//! helper's stdin and stdout, several git processes at once.
//!
//! Standard library only: this file is also compiled into the helper itself
//! (`helper_main.rs`, built for `x86_64-unknown-linux-musl` by `build.rs`).
//!
//! The helper first prints one text line, [`HELLO_LINE`] (the launcher
//! prints [`MISSING_LINE`] instead when the helper is not installed yet), then
//! only frames:
//!
//! ```text
//! u32 LE  length of what follows (5 + payload)
//! u8      kind
//! u32 LE  process id (chosen by GitPoulpi; 0 for none)
//! ...     payload
//! ```
//!
//! GitPoulpi sends `SPAWN` (a [`Spawn`]), `STDIN` (bytes), `STDIN_CLOSE` and
//! `KILL`; the helper answers `STDOUT` and `STDERR` (bytes, as they come),
//! then one `EXIT` ([`Exit`]) after the last output of that process, or
//! `SPAWN_ERROR` (a message) when the program could not start. Frames of
//! different processes interleave freely; one process's frames keep their
//! order.

use std::io::{self, Read, Write};

/// The first line of a helper that speaks this version of the protocol.
pub const HELLO_LINE: &str = "GITPOULPI-WSL-HELPER 1";
/// What the launcher prints when the helper is not installed in the
/// distribution yet.
pub const MISSING_LINE: &str = "GITPOULPI-WSL-HELPER-MISSING";

pub const SPAWN: u8 = 1;
pub const STDIN: u8 = 2;
pub const STDIN_CLOSE: u8 = 3;
pub const KILL: u8 = 4;
pub const STDOUT: u8 = 11;
pub const STDERR: u8 = 12;
pub const EXIT: u8 = 13;
pub const SPAWN_ERROR: u8 = 14;

/// A frame larger than this is a broken stream, not data (outputs are sent
/// in chunks far smaller).
pub const MAX_FRAME: u32 = 64 * 1024 * 1024;

/// One frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Frame {
    pub kind: u8,
    pub id: u32,
    pub payload: Vec<u8>,
}

/// Writes `frame` whole (the caller holds the writer's lock for it).
pub fn write_frame(w: &mut dyn Write, kind: u8, id: u32, payload: &[u8]) -> io::Result<()> {
    let len = 5u32
        .checked_add(u32::try_from(payload.len()).map_err(|_| io::Error::other("frame too large"))?)
        .ok_or_else(|| io::Error::other("frame too large"))?;
    let mut head = [0u8; 9];
    head[..4].copy_from_slice(&len.to_le_bytes());
    head[4] = kind;
    head[5..9].copy_from_slice(&id.to_le_bytes());
    w.write_all(&head)?;
    w.write_all(payload)?;
    w.flush()
}

/// Reads one frame; `None` at a clean end of the stream (between frames).
pub fn read_frame(r: &mut dyn Read) -> io::Result<Option<Frame>> {
    let mut len = [0u8; 4];
    let mut got = 0;
    while got < 4 {
        match r.read(&mut len[got..]) {
            Ok(0) if got == 0 => return Ok(None),
            Ok(0) => return Err(io::ErrorKind::UnexpectedEof.into()),
            Ok(n) => got += n,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    let len = u32::from_le_bytes(len);
    if !(5..=MAX_FRAME).contains(&len) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("bad frame length {len}"),
        ));
    }
    let mut body = vec![0u8; len as usize];
    r.read_exact(&mut body)?;
    let kind = body[0];
    let id = u32::from_le_bytes([body[1], body[2], body[3], body[4]]);
    body.drain(..5);
    Ok(Some(Frame {
        kind,
        id,
        payload: body,
    }))
}

/// Reads the first text line (up to `\n`, at most 256 bytes) byte by byte,
/// so nothing after it is consumed.
pub fn read_line(r: &mut dyn Read) -> io::Result<String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match r.read(&mut byte) {
            Ok(0) => break,
            Ok(_) if byte[0] == b'\n' => break,
            Ok(_) => {
                line.push(byte[0]);
                if line.len() > 256 {
                    break;
                }
            }
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    Ok(String::from_utf8_lossy(&line)
        .trim_end_matches('\r')
        .to_string())
}

fn put_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
    out.extend_from_slice(&(bytes.len() as u32).to_le_bytes());
    out.extend_from_slice(bytes);
}

struct Cursor<'a> {
    rest: &'a [u8],
}

impl<'a> Cursor<'a> {
    fn bytes(&mut self) -> io::Result<&'a [u8]> {
        let bad = || io::Error::new(io::ErrorKind::InvalidData, "truncated spawn frame");
        if self.rest.len() < 4 {
            return Err(bad());
        }
        let n =
            u32::from_le_bytes([self.rest[0], self.rest[1], self.rest[2], self.rest[3]]) as usize;
        let rest = &self.rest[4..];
        if rest.len() < n {
            return Err(bad());
        }
        let (bytes, rest) = rest.split_at(n);
        self.rest = rest;
        Ok(bytes)
    }

    fn string(&mut self) -> io::Result<String> {
        String::from_utf8(self.bytes()?.to_vec())
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "not UTF-8"))
    }

    fn count(&mut self) -> io::Result<usize> {
        let b = self.bytes()?;
        if b.len() != 4 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad count"));
        }
        Ok(u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize)
    }
}

/// What a `SPAWN` frame asks for. Paths are the helper's own (Linux) ones.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Spawn {
    /// The program (`git`, `wslpath`), looked up on the helper's `PATH`.
    pub program: String,
    pub args: Vec<String>,
    pub cwd: String,
    pub env: Vec<(String, String)>,
    pub env_remove: Vec<String>,
    pub stdin: bool,
    pub stdout: bool,
    pub stderr: bool,
}

impl Spawn {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::new();
        put_bytes(&mut out, self.program.as_bytes());
        put_bytes(&mut out, self.cwd.as_bytes());
        put_bytes(&mut out, &(self.args.len() as u32).to_le_bytes());
        for a in &self.args {
            put_bytes(&mut out, a.as_bytes());
        }
        put_bytes(&mut out, &(self.env.len() as u32).to_le_bytes());
        for (k, v) in &self.env {
            put_bytes(&mut out, k.as_bytes());
            put_bytes(&mut out, v.as_bytes());
        }
        put_bytes(&mut out, &(self.env_remove.len() as u32).to_le_bytes());
        for k in &self.env_remove {
            put_bytes(&mut out, k.as_bytes());
        }
        let flags =
            u8::from(self.stdin) | (u8::from(self.stdout) << 1) | (u8::from(self.stderr) << 2);
        put_bytes(&mut out, &[flags]);
        out
    }

    pub fn decode(payload: &[u8]) -> io::Result<Self> {
        let mut c = Cursor { rest: payload };
        let program = c.string()?;
        let cwd = c.string()?;
        let mut args = Vec::new();
        for _ in 0..c.count()? {
            args.push(c.string()?);
        }
        let mut env = Vec::new();
        for _ in 0..c.count()? {
            env.push((c.string()?, c.string()?));
        }
        let mut env_remove = Vec::new();
        for _ in 0..c.count()? {
            env_remove.push(c.string()?);
        }
        let flags = c.bytes()?.first().copied().unwrap_or(0);
        Ok(Self {
            program,
            args,
            cwd,
            env,
            env_remove,
            stdin: flags & 1 != 0,
            stdout: flags & 2 != 0,
            stderr: flags & 4 != 0,
        })
    }
}

/// How a process ended: its exit code, or the signal that killed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Exit {
    pub code: Option<i32>,
    pub signal: Option<i32>,
}

impl Exit {
    pub fn encode(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(8);
        out.extend_from_slice(&self.code.unwrap_or(i32::MIN).to_le_bytes());
        out.extend_from_slice(&self.signal.unwrap_or(i32::MIN).to_le_bytes());
        out
    }

    pub fn decode(payload: &[u8]) -> io::Result<Self> {
        if payload.len() != 8 {
            return Err(io::Error::new(io::ErrorKind::InvalidData, "bad exit frame"));
        }
        let word = |i: usize| {
            let v =
                i32::from_le_bytes([payload[i], payload[i + 1], payload[i + 2], payload[i + 3]]);
            (v != i32::MIN).then_some(v)
        };
        Ok(Self {
            code: word(0),
            signal: word(4),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_round_trip_back_to_back_and_end_cleanly() {
        let mut wire = Vec::new();
        write_frame(&mut wire, STDOUT, 7, b"hello\0world").unwrap();
        write_frame(
            &mut wire,
            EXIT,
            7,
            &Exit {
                code: Some(0),
                signal: None,
            }
            .encode(),
        )
        .unwrap();
        write_frame(&mut wire, STDIN_CLOSE, 3, b"").unwrap();
        let mut r: &[u8] = &wire;
        let a = read_frame(&mut r).unwrap().unwrap();
        assert_eq!(
            (a.kind, a.id, a.payload.as_slice()),
            (STDOUT, 7, &b"hello\0world"[..])
        );
        let b = read_frame(&mut r).unwrap().unwrap();
        assert_eq!(
            Exit::decode(&b.payload).unwrap(),
            Exit {
                code: Some(0),
                signal: None
            }
        );
        let c = read_frame(&mut r).unwrap().unwrap();
        assert_eq!((c.kind, c.id, c.payload.len()), (STDIN_CLOSE, 3, 0));
        assert!(read_frame(&mut r).unwrap().is_none());
    }

    #[test]
    fn a_cut_or_absurd_frame_is_an_error_not_a_hang() {
        let mut wire = Vec::new();
        write_frame(&mut wire, STDOUT, 1, b"abcdef").unwrap();
        let mut cut: &[u8] = &wire[..wire.len() - 2];
        assert!(read_frame(&mut cut).is_err());
        let mut half_header: &[u8] = &wire[..2];
        assert!(read_frame(&mut half_header).is_err());
        let huge = (MAX_FRAME + 1).to_le_bytes();
        let mut r: &[u8] = &huge;
        assert!(read_frame(&mut r).is_err());
        let tiny = 2u32.to_le_bytes();
        let mut r: &[u8] = &tiny;
        assert!(read_frame(&mut r).is_err());
    }

    #[test]
    fn a_spawn_request_round_trips_with_spaces_and_non_ascii() {
        let spawn = Spawn {
            program: "git".into(),
            args: vec![
                "-c".into(),
                "core.quotepath=false".into(),
                "commit".into(),
                "-m".into(),
                "été\nline 2".into(),
                String::new(),
            ],
            cwd: "/mnt/c/My Repos/x".into(),
            env: vec![
                ("LC_ALL".into(), "C".into()),
                ("GIT_INDEX_FILE".into(), "/tmp/i x".into()),
            ],
            env_remove: vec!["GIT_DIR".into()],
            stdin: true,
            stdout: true,
            stderr: false,
        };
        assert_eq!(Spawn::decode(&spawn.encode()).unwrap(), spawn);
        assert!(Spawn::decode(&spawn.encode()[..10]).is_err());
        let exit = Exit {
            code: None,
            signal: Some(9),
        };
        assert_eq!(Exit::decode(&exit.encode()).unwrap(), exit);
        assert!(Exit::decode(b"123").is_err());
    }

    #[test]
    fn the_first_line_is_read_without_eating_the_frames_after_it() {
        let mut wire = format!("{HELLO_LINE}\r\n").into_bytes();
        write_frame(&mut wire, STDERR, 2, b"x").unwrap();
        let mut r: &[u8] = &wire;
        assert_eq!(read_line(&mut r).unwrap(), HELLO_LINE);
        assert_eq!(read_frame(&mut r).unwrap().unwrap().payload, b"x");
    }
}
