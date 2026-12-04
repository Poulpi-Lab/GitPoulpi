//! GitPoulpi's end of the helper's pipe: many git processes over one
//! `wsl.exe`.
//!
//! One writer (a mutex: each frame is written whole) and one reader thread
//! that hands every frame to the process it belongs to. A process's stdout
//! and stderr arrive on channels its reader drains; its exit status after
//! them. When the pipe breaks (the helper or `wsl.exe` died) every waiting
//! process gets an error and the channel is marked dead: the runner starts
//! a new one for the next command (`wsl::WslRunner`).
//!
//! Output is buffered without a limit until the caller reads it: every caller
//! reads to the end or kills (`cat-file --batch` reads each answer before
//! asking the next), as with a local pipe.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::process::ExitStatus;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};

use super::frame;
use crate::runner::{RemoteChild, RemoteProcess};

/// How a process ended, as the reader thread saw it.
enum Ending {
    Exit(frame::Exit),
    /// The program could not start (`git: No such file or directory`).
    SpawnError(String),
    /// The pipe broke before the process ended.
    Lost(String),
}

struct Route {
    stdout: Option<mpsc::Sender<Vec<u8>>>,
    stderr: Option<mpsc::Sender<Vec<u8>>>,
    ending: mpsc::Sender<Ending>,
}

/// One live helper connection.
pub struct Channel {
    writer: Mutex<Box<dyn Write + Send>>,
    routes: Mutex<HashMap<u32, Route>>,
    next: AtomicU32,
    dead: AtomicBool,
    /// Why it died, for the error of the next caller.
    why: Mutex<Option<String>>,
}

impl Channel {
    /// Connects over a helper's pipes: reads its hello line (an error if
    /// it is not [`frame::HELLO_LINE`]: the [`frame::MISSING_LINE`] of a
    /// launcher that found no helper, or anything else), then starts the
    /// reader thread.
    pub fn connect(
        writer: Box<dyn Write + Send>,
        mut reader: Box<dyn Read + Send>,
    ) -> io::Result<Arc<Self>> {
        let hello = frame::read_line(&mut *reader)?;
        if hello != frame::HELLO_LINE {
            return Err(io::Error::new(
                if hello == frame::MISSING_LINE {
                    io::ErrorKind::NotFound
                } else {
                    io::ErrorKind::InvalidData
                },
                format!("unexpected helper greeting: {hello:?}"),
            ));
        }
        let channel = Arc::new(Self {
            writer: Mutex::new(writer),
            routes: Mutex::new(HashMap::new()),
            next: AtomicU32::new(1),
            dead: AtomicBool::new(false),
            why: Mutex::new(None),
        });
        let weak = Arc::downgrade(&channel);
        std::thread::Builder::new()
            .name("gitpoulpi-wsl-reader".into())
            .spawn(move || {
                let reason = loop {
                    match frame::read_frame(&mut *reader) {
                        Ok(Some(f)) => match weak.upgrade() {
                            Some(c) => c.dispatch(f),
                            None => return,
                        },
                        Ok(None) => break "the WSL helper stopped".to_string(),
                        Err(e) => break format!("the WSL helper's output broke: {e}"),
                    }
                };
                if let Some(c) = weak.upgrade() {
                    c.fail(&reason);
                }
            })?;
        Ok(channel)
    }

    /// Whether the pipe broke (a new channel is needed).
    pub fn is_dead(&self) -> bool {
        self.dead.load(Ordering::Acquire)
    }

    fn fail(&self, reason: &str) {
        self.dead.store(true, Ordering::Release);
        *self.why.lock().unwrap_or_else(|e| e.into_inner()) = Some(reason.to_string());
        let routes: Vec<Route> = self
            .routes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain()
            .map(|(_, r)| r)
            .collect();
        for r in routes {
            let _ = r.ending.send(Ending::Lost(reason.to_string()));
        }
    }

    fn dead_error(&self) -> io::Error {
        let why = self
            .why
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
            .unwrap_or_else(|| "the WSL helper stopped".into());
        io::Error::new(io::ErrorKind::BrokenPipe, why)
    }

    fn dispatch(&self, f: frame::Frame) {
        let mut routes = self.routes.lock().unwrap_or_else(|e| e.into_inner());
        match f.kind {
            frame::STDOUT | frame::STDERR => {
                if let Some(route) = routes.get(&f.id) {
                    let tx = if f.kind == frame::STDOUT {
                        &route.stdout
                    } else {
                        &route.stderr
                    };
                    if let Some(tx) = tx {
                        let _ = tx.send(f.payload);
                    }
                }
            }
            frame::EXIT | frame::SPAWN_ERROR => {
                if let Some(route) = routes.remove(&f.id) {
                    let ending = if f.kind == frame::EXIT {
                        match frame::Exit::decode(&f.payload) {
                            Ok(exit) => Ending::Exit(exit),
                            Err(e) => Ending::Lost(e.to_string()),
                        }
                    } else {
                        Ending::SpawnError(String::from_utf8_lossy(&f.payload).into_owned())
                    };
                    // Dropping the output senders ends the readers first.
                    drop(route.stdout);
                    drop(route.stderr);
                    let _ = route.ending.send(ending);
                }
            }
            _ => {}
        }
    }

    fn send(&self, kind: u8, id: u32, payload: &[u8]) -> io::Result<()> {
        if self.is_dead() {
            return Err(self.dead_error());
        }
        let mut w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        frame::write_frame(&mut **w, kind, id, payload).inspect_err(|e| {
            drop(w);
            self.fail(&format!("could not write to the WSL helper: {e}"));
        })
    }

    /// Starts `spawn` (its paths already the distribution's).
    pub fn spawn(self: &Arc<Self>, spawn: &frame::Spawn) -> io::Result<RemoteChild> {
        if self.is_dead() {
            return Err(self.dead_error());
        }
        let id = self.next.fetch_add(1, Ordering::Relaxed);
        let (out_tx, out_rx) = mpsc::channel();
        let (err_tx, err_rx) = mpsc::channel();
        let (end_tx, end_rx) = mpsc::channel();
        self.routes
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .insert(
                id,
                Route {
                    stdout: spawn.stdout.then_some(out_tx),
                    stderr: spawn.stderr.then_some(err_tx),
                    ending: end_tx,
                },
            );
        if let Err(e) = self.send(frame::SPAWN, id, &spawn.encode()) {
            self.routes
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .remove(&id);
            return Err(e);
        }
        let reader = |rx| {
            Box::new(StreamReader {
                rx,
                buf: Vec::new(),
                at: 0,
            }) as Box<dyn Read + Send>
        };
        Ok(RemoteChild {
            stdin: spawn.stdin.then(|| {
                Box::new(ChannelStdin {
                    channel: Arc::clone(self),
                    id,
                }) as Box<dyn Write + Send>
            }),
            stdout: spawn.stdout.then(|| reader(out_rx)),
            stderr: spawn.stderr.then(|| reader(err_rx)),
            process: Box::new(ChannelProcess {
                channel: Arc::clone(self),
                id,
                ending: end_rx,
                status: None,
            }),
        })
    }

    /// Closes the helper's stdin: it kills what still runs and exits.
    pub fn close(&self) {
        let mut w = self.writer.lock().unwrap_or_else(|e| e.into_inner());
        *w = Box::new(io::sink());
    }
}

/// A process's stdin: `STDIN` frames, `STDIN_CLOSE` when dropped.
struct ChannelStdin {
    channel: Arc<Channel>,
    id: u32,
}

impl Write for ChannelStdin {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = buf.len().min(256 * 1024);
        self.channel.send(frame::STDIN, self.id, &buf[..n])?;
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Drop for ChannelStdin {
    fn drop(&mut self) {
        let _ = self.channel.send(frame::STDIN_CLOSE, self.id, &[]);
    }
}

/// A process's stdout or stderr, fed by the reader thread.
struct StreamReader {
    rx: mpsc::Receiver<Vec<u8>>,
    buf: Vec<u8>,
    at: usize,
}

impl Read for StreamReader {
    fn read(&mut self, out: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.buf.len() {
            match self.rx.recv() {
                Ok(chunk) => {
                    self.buf = chunk;
                    self.at = 0;
                }
                // The process ended (or the pipe broke): end of stream.
                Err(_) => return Ok(0),
            }
        }
        let n = out.len().min(self.buf.len() - self.at);
        out[..n].copy_from_slice(&self.buf[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

struct ChannelProcess {
    channel: Arc<Channel>,
    id: u32,
    ending: mpsc::Receiver<Ending>,
    status: Option<ExitStatus>,
}

impl ChannelProcess {
    fn settle(&mut self, ending: Ending) -> io::Result<ExitStatus> {
        match ending {
            Ending::Exit(exit) => {
                let status = crate::exec::exit_status(exit.code, exit.signal);
                self.status = Some(status);
                Ok(status)
            }
            Ending::SpawnError(text) => Err(io::Error::new(io::ErrorKind::NotFound, text)),
            Ending::Lost(text) => Err(io::Error::new(io::ErrorKind::BrokenPipe, text)),
        }
    }
}

impl RemoteProcess for ChannelProcess {
    fn wait(&mut self) -> io::Result<ExitStatus> {
        if let Some(status) = self.status {
            return Ok(status);
        }
        match self.ending.recv() {
            Ok(ending) => self.settle(ending),
            Err(_) => Err(self.channel.dead_error()),
        }
    }

    fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        if let Some(status) = self.status {
            return Ok(Some(status));
        }
        match self.ending.try_recv() {
            Ok(ending) => self.settle(ending).map(Some),
            Err(mpsc::TryRecvError::Empty) => Ok(None),
            Err(mpsc::TryRecvError::Disconnected) => Err(self.channel.dead_error()),
        }
    }

    fn kill(&mut self) -> io::Result<()> {
        if self.status.is_some() {
            return Ok(());
        }
        self.channel.send(frame::KILL, self.id, &[])
    }

    fn killer(&self) -> Box<dyn Fn() + Send + Sync> {
        let channel = Arc::clone(&self.channel);
        let id = self.id;
        Box::new(move || {
            let _ = channel.send(frame::KILL, id, &[]);
        })
    }
}

/// The helper served on a thread of this process over in-memory pipes: the
/// tests' stand-in for `wsl.exe` (Unix only, the helper is Unix code).
#[cfg(unix)]
pub fn in_process() -> io::Result<Arc<Channel>> {
    let (to_helper_r, to_helper_w) = io::pipe()?;
    let (from_helper_r, from_helper_w) = io::pipe()?;
    std::thread::Builder::new()
        .name("gitpoulpi-wsl-helper".into())
        .spawn(move || {
            let _ = super::helper::serve(Box::new(to_helper_r), Box::new(from_helper_w));
        })?;
    Channel::connect(Box::new(to_helper_w), Box::new(from_helper_r))
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn sh(script: &str, stdin: bool) -> frame::Spawn {
        frame::Spawn {
            program: "sh".into(),
            args: vec!["-c".into(), script.into()],
            stdin,
            stdout: true,
            stderr: true,
            ..Default::default()
        }
    }

    fn drain(r: Option<Box<dyn Read + Send>>) -> String {
        let mut s = String::new();
        if let Some(mut r) = r {
            r.read_to_string(&mut s).unwrap();
        }
        s
    }

    #[test]
    fn output_stdin_and_exit_codes_come_back_per_process() {
        let channel = in_process().unwrap();
        let mut a = channel
            .spawn(&sh("cat; echo err >&2; exit 3", true))
            .unwrap();
        let mut b = channel.spawn(&sh("printf 'B\\0B'", false)).unwrap();
        a.stdin
            .as_mut()
            .unwrap()
            .write_all(b"from stdin\n")
            .unwrap();
        drop(a.stdin.take());
        assert_eq!(drain(b.stdout.take()), "B\0B");
        assert_eq!(b.process.wait().unwrap().code(), Some(0));
        assert_eq!(drain(a.stdout.take()), "from stdin\n");
        assert_eq!(drain(a.stderr.take()), "err\n");
        assert_eq!(a.process.wait().unwrap().code(), Some(3));
        // Waiting again answers the same.
        assert_eq!(a.process.wait().unwrap().code(), Some(3));
    }

    #[test]
    fn many_processes_at_once_do_not_mix_their_output() {
        let channel = in_process().unwrap();
        let threads: Vec<_> = (0..12)
            .map(|i| {
                let channel = Arc::clone(&channel);
                std::thread::spawn(move || {
                    let script =
                        format!("i=0; while [ $i -lt 300 ]; do echo {i}-$i; i=$((i+1)); done");
                    let mut child = channel.spawn(&sh(&script, false)).unwrap();
                    let text = drain(child.stdout.take());
                    assert_eq!(child.process.wait().unwrap().code(), Some(0));
                    let want: String = (0..300).map(|n| format!("{i}-{n}\n")).collect();
                    assert_eq!(text, want);
                })
            })
            .collect();
        for t in threads {
            t.join().unwrap();
        }
    }

    #[test]
    fn a_large_binary_stdin_and_stdout_round_trip() {
        let channel = in_process().unwrap();
        let mut child = channel.spawn(&sh("cat", true)).unwrap();
        let data: Vec<u8> = (0..3_000_000u32).map(|i| (i % 251) as u8).collect();
        let mut stdin = child.stdin.take().unwrap();
        let input = data.clone();
        let writer = std::thread::spawn(move || stdin.write_all(&input));
        let mut back = Vec::new();
        child.stdout.take().unwrap().read_to_end(&mut back).unwrap();
        writer.join().unwrap().unwrap();
        assert_eq!(back, data);
        assert!(child.process.wait().unwrap().success());
    }

    #[test]
    fn a_missing_program_and_a_kill_are_reported() {
        let channel = in_process().unwrap();
        let mut missing = channel
            .spawn(&frame::Spawn {
                program: "gitpoulpi-no-such-program".into(),
                ..Default::default()
            })
            .unwrap();
        let err = missing.process.wait().unwrap_err();
        assert_eq!(err.kind(), io::ErrorKind::NotFound);

        // A child of the killed process dies with it (the process group).
        let mut slow = channel.spawn(&sh("sleep 30 & wait", false)).unwrap();
        std::thread::sleep(std::time::Duration::from_millis(200));
        let started = std::time::Instant::now();
        slow.process.kill().unwrap();
        let status = slow.process.wait().unwrap();
        assert!(!status.success());
        assert!(started.elapsed() < std::time::Duration::from_secs(10));
    }

    #[test]
    fn a_broken_pipe_fails_the_waiters_and_marks_the_channel_dead() {
        let (to_r, to_w) = io::pipe().unwrap();
        let (from_r, mut from_w) = io::pipe().unwrap();
        from_w
            .write_all(format!("{}\n", frame::HELLO_LINE).as_bytes())
            .unwrap();
        let channel = Channel::connect(Box::new(to_w), Box::new(from_r)).unwrap();
        let mut child = channel.spawn(&sh("true", false)).unwrap();
        drop(from_w);
        drop(to_r);
        assert!(child.process.wait().is_err());
        assert!(channel.is_dead());
        assert!(channel.spawn(&sh("true", false)).is_err());
    }

    #[test]
    fn a_launcher_that_found_no_helper_is_told_apart() {
        let (_r, w) = io::pipe().unwrap();
        let line = format!("{}\n", frame::MISSING_LINE);
        let err = match Channel::connect(Box::new(w), Box::new(io::Cursor::new(line.into_bytes())))
        {
            Err(e) => e,
            Ok(_) => panic!("connected"),
        };
        assert_eq!(err.kind(), io::ErrorKind::NotFound);
        let err = match Channel::connect(
            Box::new(io::sink()),
            Box::new(io::Cursor::new(b"bash: no\n".to_vec())),
        ) {
            Err(e) => e,
            Ok(_) => panic!("connected"),
        };
        assert_eq!(err.kind(), io::ErrorKind::InvalidData);
    }
}
