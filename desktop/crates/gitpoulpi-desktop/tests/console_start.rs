//! How the program meets a console: on Windows it is a GUI-subsystem program (a start from a shortcut opens
//! no console window), and still writes its command-line errors where the caller reads them.

const EXE: &str = env!("CARGO_BIN_EXE_gitpoulpi-desktop");

/// The `Subsystem` field of a PE image's optional header (2: Windows GUI, 3: console).
#[cfg(windows)]
fn pe_subsystem(bytes: &[u8]) -> u16 {
    let at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let pe = at(0x3c);
    assert_eq!(&bytes[pe..pe + 4], b"PE\0\0", "a PE image");
    // Signature (4) + file header (20), then the optional header: Subsystem sits at offset 68 in both
    // the 32-bit and the 64-bit layout.
    let field = pe + 4 + 20 + 68;
    u16::from_le_bytes([bytes[field], bytes[field + 1]])
}

#[cfg(windows)]
#[test]
fn the_window_program_is_built_for_the_gui_subsystem() {
    let bytes = std::fs::read(EXE).unwrap();
    assert_eq!(
        pe_subsystem(&bytes),
        2,
        "a console-subsystem exe opens a console window when a shortcut starts it"
    );
}

#[test]
fn a_bad_option_is_reported_on_the_error_stream() {
    let out = std::process::Command::new(EXE)
        .arg("--no-such-option")
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("unknown option: --no-such-option"), "{err}");
}
