//! A crash leaves a trace: the panic hook writes the message, the location and the backtrace to the
//! application log before the default hook prints them, so a window started from a launcher (no terminal)
//! still says why it went away.

use std::panic::PanicHookInfo;

use gitpoulpi_log::Level;

/// The one line a panic is logged as: where, then what.
pub fn panic_line(info: &PanicHookInfo<'_>) -> String {
    let payload = info.payload();
    let text = payload
        .downcast_ref::<&str>()
        .map(|s| s.to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "(no message)".to_string());
    let at = info
        .location()
        .map_or_else(|| "unknown location".to_string(), |l| l.to_string());
    let thread = std::thread::current();
    format!(
        "panic at {at} in thread '{}': {text}",
        thread.name().unwrap_or("unnamed")
    )
}

/// Starts the application log (the first start wins) and installs the hook. Call once, first thing.
pub fn install_panic_hook() {
    gitpoulpi_log::init_from_settings("desktop");
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if let Some(logger) = gitpoulpi_log::global() {
            logger.emit(Level::Error, "panic", &panic_line(info));
            let backtrace = std::backtrace::Backtrace::force_capture();
            logger.emit(Level::Error, "panic", &format!("backtrace:\n{backtrace}"));
            // The process may be gone a moment later: wait until the lines are on disk.
            logger.flush();
        }
        previous(info);
    }));
}
