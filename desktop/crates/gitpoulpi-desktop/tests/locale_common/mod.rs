//! Pins the "system" language of a test binary to English before `main`, whatever the machine's display
//! language: the tests compare English text, and the `auto` language follows the OS locale (on Windows the
//! user's locale from the API, which ignores `LANG`). `GITPOULPI_SYSTEM_LOCALE` is the i18n crate's test
//! hook for that locale; a test that wants another language still sets `ui.language` or `GITPOULPI_LANG`.
//!
//! It runs as a pre-`main` initializer (single-threaded, before any test thread reads the environment),
//! like `gitpoulpi_testkit::isolate_binary!`.

const _: () = {
    extern "C" fn init() {
        if std::env::var_os("GITPOULPI_SYSTEM_LOCALE").is_none() {
            std::env::set_var("GITPOULPI_SYSTEM_LOCALE", "en");
        }
    }
    #[used]
    #[cfg_attr(
        any(target_os = "linux", target_os = "android", target_os = "freebsd"),
        link_section = ".init_array"
    )]
    #[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
    #[cfg_attr(windows, link_section = ".CRT$XCU")]
    static INIT: extern "C" fn() = init;
};
