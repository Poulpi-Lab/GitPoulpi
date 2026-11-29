//! The logo colorway table (`logo_colors`), filtered by a custom build's
//! `GITPOULPI_LOGO_COLORS` / `GITPOULPI_LOGO_DEFAULT` (see `gitpoulpi-logo-build`).

fn main() {
    gitpoulpi_logo_build::script::run(true, false);
}
