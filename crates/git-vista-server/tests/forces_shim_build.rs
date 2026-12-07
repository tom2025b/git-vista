//! This file exists so that `cargo test` builds the `gv-sandbox` binary, and
//! so that the one place Cargo *documents* for finding it is asserted.
//!
//! # Do not delete this, and do not "tidy it up" into nothing
//!
//! Measured 2026-07-29: `cargo test` does **not** build a package's `[[bin]]`
//! targets merely because they are declared. It builds them when the
//! invocation's build plan includes an integration-test target — that is, when
//! at least one file exists in `tests/`. Without a file here,
//! `target/<profile>/gv-sandbox` is never produced, and every unit test that
//! resolves the shim relative to the running test binary fails with a bare
//! "not found" that looks like a bug in the resolver rather than a missing
//! build step.
//!
//! # Why this asserts `CARGO_BIN_EXE_gv-sandbox`, and why the unit tests cannot
//!
//! `env!("CARGO_BIN_EXE_<name>")` is Cargo's documented contract for exactly
//! this question — "the absolute path to a binary target's executable … only
//! set when building an integration test or benchmark … binaries are
//! automatically built when the test is built". It is the uplifted path in
//! `target/<profile>/`, so it does not move when Cargo's build-dir layout
//! does. That layout DID move, in Cargo 1.100.0: test binaries left
//! `target/<profile>/deps/` for `target/<profile>/build/<pkg>/<hash>/out/`,
//! and the resolver in `sandbox::shim`, which had hard-coded a one-level
//! step out of `deps`, failed 122 tests on the first CI run under 1.100.1.
//! This file used to replicate that same step-out by hand, so it would have
//! failed identically — asserting the mechanism by re-implementing it.
//!
//! The macro is unavailable inside the `#[cfg(test)] mod` unit tests where the
//! sandbox suite actually lives — a hard compile error in a bin target and a
//! lib target alike (measured) — so the unit tests go through
//! `sandbox::sibling`, which walks out of whatever layout it finds itself in
//! (bounded, test builds only). This file is the trigger that makes the binary
//! exist and the proof that Cargo put it where Cargo says.

use std::path::Path;

/// After `cargo test`, the shim is on disk at the path Cargo publishes for it.
///
/// If this fails, either Cargo stopped building bin targets for integration
/// tests — a documented contract, so unlikely — or the binary did not build.
/// Either way every shim-dependent unit test is about to fail for a reason that
/// will look unrelated; this is the one that names it.
#[test]
fn the_shim_binary_is_built_where_cargo_publishes_it() {
    let shim = Path::new(env!("CARGO_BIN_EXE_gv-sandbox"));
    assert!(
        shim.is_absolute(),
        "CARGO_BIN_EXE_gv-sandbox must be absolute, got {}",
        shim.display()
    );
    assert!(
        shim.is_file(),
        "gv-sandbox was not built by this `cargo test` invocation.\n\
         Cargo says it should be at: {}\n\
         This file (tests/forces_shim_build.rs) exists precisely to pull the \
         binary into the build plan. If it is present and the binary still is \
         not, Cargo's behaviour has changed and `sandbox::sibling` needs a new \
         mechanism.",
        shim.display()
    );
}
