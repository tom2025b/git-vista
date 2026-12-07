//! Locating the `gv-sandbox-reaper` binary, once, and degrading quietly if it
//! is absent (#728).
//!
//! Unlike `shim.rs`/`bwrap.rs`, absence here is **not** a policy-construction
//! failure. The reaper is defence in depth over a process-lifetime property —
//! "if my parent dies abruptly, tear down what it started" — layered on top of
//! Landlock, seccomp and (for `Tier::Strict`) the bwrap namespaces, never a
//! substitute for any of them. A host that cannot supply it still gets the
//! exact sandbox it got before #728: no capability is lost, only the extra
//! reaping guarantee. That is why this returns `Option`, not a named error
//! that would need threading through every `Policy` constructor the way
//! `ShimError::StrictUnavailable` does for a capability INV-13 actually
//! depends on.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::sibling;

/// The helper's name as a Cargo binary target; `sibling::locate` appends the
/// platform suffix.
const REAPER_BIN: &str = "gv-sandbox-reaper";

static RESOLVED: OnceLock<Option<PathBuf>> = OnceLock::new();

/// The absolute path of the `gv-sandbox-reaper` binary beside the running
/// executable, or `None` if it is not there.
///
/// Resolved once and cached for the process lifetime, the same reason
/// `shim::shim_path` and `bwrap::bwrap_path` cache: the launcher must not be
/// able to change identity between the moment a spawn is composed and the
/// moment it runs.
pub(crate) fn reaper_path() -> Option<&'static Path> {
    RESOLVED.get_or_init(resolve).as_deref()
}

fn resolve() -> Option<PathBuf> {
    // Same rule as `shim::resolve`, same reason: beside the running executable,
    // plus — in a test build only — `sibling`'s bounded walk out of whatever
    // build-dir layout the running Cargo put the test binary in.
    sibling::locate(REAPER_BIN).ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// End to end, under the real layout this test binary runs in: the reaper
    /// resolves. `sibling::tests` proves each layout against the pure search;
    /// this asks whether the composition found the file. A `None` here is what
    /// `wrap_with_reaper` would silently turn into "no reaper on this host".
    #[test]
    fn the_reaper_resolves_from_this_test_binary() {
        let reaper = reaper_path().unwrap_or_else(|| {
            panic!(
                "gv-sandbox-reaper must resolve under `cargo test` — see \
                 tests/forces_reaper_build.rs for the build side and \
                 sandbox::sibling for the lookup side"
            )
        });
        assert!(reaper.is_file(), "{}", reaper.display());
        assert_eq!(
            reaper.file_name().and_then(|n| n.to_str()),
            Some(format!("{REAPER_BIN}{}", std::env::consts::EXE_SUFFIX).as_str())
        );
    }

    /// Resolution is stable across calls, same invariant `shim_path` pins:
    /// a launcher that could change identity mid-process is the window the
    /// cache exists to close.
    #[test]
    fn resolution_is_stable_across_calls() {
        let a = reaper_path().map(Path::to_path_buf);
        let b = reaper_path().map(Path::to_path_buf);
        assert_eq!(a, b, "the resolved reaper must not change identity");
    }
}
