//! The WSL helper's work: read frames (`frame.rs`) from GitPoulpi, run the
//! programs they ask for, stream their output back.
//!
//! Standard library only, Unix only: compiled into the helper binary
//! (`helper_main.rs`) and, on Linux and macOS, into this crate so the tests
//! drive the real helper loop in process over pipes (`wsl::channel`'s tests
//! and the contract suite in `tests/contract_wsl.rs`).
//!
//! Each process gets its own process group, so `KILL` reaches git and what
//! it started (ssh, a hook, a credential helper): SIGTERM first (git removes
//! its lock files), SIGKILL two seconds later. When GitPoulpi goes away its
//! end of the pipe closes, the read loop ends and every process still
//! running is killed: nothing outlives the daemon.

use std::collections::HashMap;
use std::io::{self, Read, Write};
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::process::{Command, Stdio};
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::frame;

extern "C" {
    fn kill(pid: i32, sig: i32) -> i32;
    fn setsid() -> i32;
}

const SIGTERM: i32 = 15;
const SIGKILL: i32 = 9;
/// Output is sent in pieces of at most this size.
const CHUNK: usize = 64 * 1024;

type Out = Arc<Mutex<Box<dyn Write + Send>>>;

struct Entry {
    /// Feeds the process's stdin from its own thread (`None` closes it).
    stdin: Option<mpsc::Sender<Vec<u8>>>,
    pid: i32,
}

type Table = Arc<Mutex<HashMap<u32, Entry>>>;

fn send(out: &Out, kind: u8, id: u32, payload: &[u8]) {
    let mut w = out.lock().unwrap_or_else(|e| e.into_inner());
    // A failed write means GitPoulpi is gone; the read loop ends on its own.
    let _ = frame::write_frame(&mut **w, kind, id, payload);
}

fn signal_group(pid: i32, sig: i32) {
    if pid > 0 {
        // SAFETY: plain syscall on a process group we created.
        unsafe {
            kill(-pid, sig);
        }
    }
}

/// Serves until `input` ends. `output` gets the hello line, then frames.
pub fn serve(mut input: Box<dyn Read + Send>, output: Box<dyn Write + Send>) -> io::Result<()> {
    let out: Out = Arc::new(Mutex::new(output));
    {
        let mut w = out.lock().unwrap_or_else(|e| e.into_inner());
        w.write_all(frame::HELLO_LINE.as_bytes())?;
        w.write_all(b"\n")?;
        w.flush()?;
    }
    let table: Table = Arc::new(Mutex::new(HashMap::new()));
    let result = loop {
        let frame = match frame::read_frame(&mut *input) {
            Ok(Some(f)) => f,
            Ok(None) => break Ok(()),
            Err(e) => break Err(e),
        };
        match frame.kind {
            frame::SPAWN => match frame::Spawn::decode(&frame.payload) {
                Ok(req) => start(&out, &table, frame.id, req),
                Err(e) => send(&out, frame::SPAWN_ERROR, frame.id, e.to_string().as_bytes()),
            },
            frame::STDIN => {
                let table = table.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(tx) = table.get(&frame.id).and_then(|e| e.stdin.as_ref()) {
                    let _ = tx.send(frame.payload);
                }
            }
            frame::STDIN_CLOSE => {
                let mut table = table.lock().unwrap_or_else(|e| e.into_inner());
                if let Some(entry) = table.get_mut(&frame.id) {
                    entry.stdin = None;
                }
            }
            frame::KILL => {
                let pid = table
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .get(&frame.id)
                    .map(|e| e.pid);
                if let Some(pid) = pid {
                    signal_group(pid, SIGTERM);
                    let table = Arc::clone(&table);
                    let id = frame.id;
                    std::thread::spawn(move || {
                        std::thread::sleep(Duration::from_secs(2));
                        let alive = table
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .get(&id)
                            .is_some_and(|e| e.pid == pid);
                        if alive {
                            signal_group(pid, SIGKILL);
                        }
                    });
                }
            }
            _ => {}
        }
    };
    // GitPoulpi is gone: nothing it started may keep running.
    let pids: Vec<i32> = table
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .values()
        .map(|e| e.pid)
        .collect();
    for pid in pids {
        signal_group(pid, SIGKILL);
    }
    result
}

fn pump(
    mut from: impl Read + Send + 'static,
    out: Out,
    kind: u8,
    id: u32,
) -> std::thread::JoinHandle<()> {
    std::thread::spawn(move || {
        let mut buf = vec![0u8; CHUNK];
        loop {
            match from.read(&mut buf) {
                Ok(0) => break,
                Ok(n) => send(&out, kind, id, &buf[..n]),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
    })
}

fn start(out: &Out, table: &Table, id: u32, req: frame::Spawn) {
    let pipe = |on: bool| if on { Stdio::piped() } else { Stdio::null() };
    let mut cmd = Command::new(&req.program);
    cmd.args(&req.args)
        .stdin(pipe(req.stdin))
        .stdout(pipe(req.stdout))
        .stderr(pipe(req.stderr));
    // Its own session: it leads a process group (`signal_group` stops the
    // whole tree) and has no controlling terminal, so a credential or
    // host-key prompt fails at once instead of waiting on a terminal
    // nobody reads (a background group reading it is stopped forever).
    // SAFETY: `setsid` is async-signal-safe, the only call between fork
    // and exec.
    unsafe {
        cmd.pre_exec(|| {
            if setsid() < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(())
        });
    }
    if !req.cwd.is_empty() {
        cmd.current_dir(&req.cwd);
    }
    for key in &req.env_remove {
        cmd.env_remove(key);
    }
    for (key, value) in &req.env {
        cmd.env(key, value);
    }
    let mut child = match cmd.spawn() {
        Ok(child) => child,
        Err(e) => {
            let text = format!("{}: {e}", req.program);
            send(out, frame::SPAWN_ERROR, id, text.as_bytes());
            return;
        }
    };
    let pid = child.id() as i32;
    let stdin = child.stdin.take().map(|mut pipe| {
        let (tx, rx) = mpsc::channel::<Vec<u8>>();
        std::thread::spawn(move || {
            for chunk in rx {
                if pipe.write_all(&chunk).and_then(|()| pipe.flush()).is_err() {
                    break;
                }
            }
            // The sender is gone (STDIN_CLOSE): dropping the pipe closes it.
        });
        tx
    });
    table
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(id, Entry { stdin, pid });
    let pumps: Vec<_> = [
        child
            .stdout
            .take()
            .map(|p| pump(p, Arc::clone(out), frame::STDOUT, id)),
        child
            .stderr
            .take()
            .map(|p| pump(p, Arc::clone(out), frame::STDERR, id)),
    ]
    .into_iter()
    .flatten()
    .collect();
    let out = Arc::clone(out);
    let table = Arc::clone(table);
    std::thread::spawn(move || {
        // EXIT comes after the last output of the process.
        for p in pumps {
            let _ = p.join();
        }
        let exit = match child.wait() {
            Ok(status) => frame::Exit {
                code: status.code(),
                signal: status.signal(),
            },
            Err(_) => frame::Exit {
                code: None,
                signal: None,
            },
        };
        table.lock().unwrap_or_else(|e| e.into_inner()).remove(&id);
        send(&out, frame::EXIT, id, &exit.encode());
    });
}
