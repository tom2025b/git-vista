//! Companion to `forces_shim_build.rs` for `gv-sandbox-reaper` (#728).
//!
//! Cargo already builds every `[[bin]]`/autodiscovered `src/bin/*` target once
//! any file exists under `tests/` — `forces_shim_build.rs`'s own module doc
//! measured that. This file's only job is to assert the *reaper* binary
//! specifically landed where Cargo publishes it, the same way
//! `forces_shim_build.rs` already does for `gv-sandbox` — one assertion per
//! binary, so a broken build of either is caught by name rather than by a bare
//! "not found" three modules away that looks unrelated.
//!
//! `env!("CARGO_BIN_EXE_gv-sandbox-reaper")` rather than a hand-rolled path
//! relative to `current_exe()`, for the reason that file explains: the
//! build-dir layout a test binary lives in is not a stable Cargo interface
//! and moved in 1.100; the uplifted path this macro names is.

use std::path::Path;

/// Mirrors `forces_shim_build.rs::the_shim_binary_is_built_where_cargo_publishes_it`.
#[test]
fn the_reaper_binary_is_built_where_cargo_publishes_it() {
    let reaper = Path::new(env!("CARGO_BIN_EXE_gv-sandbox-reaper"));
    assert!(
        reaper.is_file(),
        "gv-sandbox-reaper was not built by this `cargo test` invocation.\n\
         Cargo says it should be at: {}\n\
         This file (tests/forces_reaper_build.rs) exists precisely to make that \
         failure legible. If a file already exists under tests/ (it does — this \
         one) and the binary still is not built, Cargo's autobins behaviour has \
         changed and `sandbox::sibling` needs a new mechanism.",
        reaper.display()
    );
}
