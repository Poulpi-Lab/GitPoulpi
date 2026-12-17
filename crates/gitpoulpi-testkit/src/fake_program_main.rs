// The fake program of `fake_program.rs`, compiled on demand. Std only.
//
// It reads its settings from `<own stem>.fake` next to itself (`key=value` lines) and its answer from
// `<own stem>.answer`, then:
// - `log=PATH` (with `prefix=WORD`): appends one line, the prefix and the arguments joined by spaces;
// - `prompts=1`: keeps all of stdin in the first free `prompt.N` of its folder (N from 1);
// - `sleep=SECONDS`: waits that long;
// - prints the answer as is, and exits with `exit=CODE` (0 by default).

use std::io::{Read, Write};
use std::path::Path;

fn main() {
    let exe = std::env::current_exe().expect("the fake program's own path");
    let dir = exe.parent().expect("the fake program's folder").to_path_buf();
    let stem = exe
        .file_stem()
        .expect("the fake program's name")
        .to_string_lossy()
        .into_owned();
    let settings = std::fs::read_to_string(dir.join(format!("{stem}.fake"))).unwrap_or_default();
    let (mut log, mut prefix, mut prompts, mut sleep, mut code) = (None, String::new(), false, 0, 0);
    for line in settings.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        match key {
            "log" => log = Some(value.to_string()),
            "prefix" => prefix = value.to_string(),
            "prompts" => prompts = value == "1",
            "sleep" => sleep = value.parse().unwrap_or(0),
            "exit" => code = value.parse().unwrap_or(0),
            _ => {}
        }
    }
    if let Some(log) = log {
        let mut line = prefix;
        for arg in std::env::args().skip(1) {
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&arg);
        }
        line.push('\n');
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&log)
            .expect("open the fake program's log");
        file.write_all(line.as_bytes())
            .expect("write the fake program's log");
    }
    if prompts {
        let mut input = Vec::new();
        let _ = std::io::stdin().read_to_end(&mut input);
        keep_prompt(&dir, &input);
    }
    if sleep > 0 {
        std::thread::sleep(std::time::Duration::from_secs(sleep));
    }
    let answer = std::fs::read(dir.join(format!("{stem}.answer"))).unwrap_or_default();
    let mut out = std::io::stdout();
    let _ = out.write_all(&answer);
    let _ = out.flush();
    std::process::exit(code);
}

fn keep_prompt(dir: &Path, input: &[u8]) {
    for n in 1.. {
        let path = dir.join(format!("prompt.{n}"));
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&path)
        {
            Ok(mut file) => {
                file.write_all(input).expect("keep the prompt");
                return;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => panic!("keep the prompt in {}: {e}", path.display()),
        }
    }
}
