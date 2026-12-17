//! A panic leaves the message and the location in the application log (its own test binary: the hook and
//! the log are process-wide).

#[test]
fn a_panic_is_written_to_the_application_log_with_its_location() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("GITPOULPI_CONFIG_DIR", dir.path());
    gitpoulpi_desktop::crash::install_panic_hook();
    let caught = std::panic::catch_unwind(|| {
        let widths: Vec<f32> = Vec::new();
        let _ = widths[std::hint::black_box(3)];
    });
    assert!(caught.is_err());
    let logger = gitpoulpi_log::global().expect("the log runs");
    logger.flush();
    let log_dir = logger.dir().expect("a log directory").to_path_buf();
    let records = gitpoulpi_log::read_records(&log_dir, 50);
    let hit = records
        .iter()
        .find(|r| r.target == "panic" && r.message.starts_with("panic at "))
        .unwrap_or_else(|| panic!("no panic record in {records:?}"));
    assert_eq!(hit.level, gitpoulpi_log::Level::Error);
    assert!(hit.message.contains("crash_hook.rs"), "{}", hit.message);
    assert!(
        hit.message.contains("index out of bounds"),
        "{}",
        hit.message
    );
    assert_eq!(hit.process, "desktop");
}
