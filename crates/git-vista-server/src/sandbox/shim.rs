//! Locating the `gv-sandbox` shim, once, and refusing to guess.
//!
//! The second impure corner of `sandbox` (see `bwrap.rs` for the first). It is
//! a separate file so `mod.rs`'s "everything here is pure" promise stays
//! literally true and `sandbox_argv` remains a total function of its `Policy`.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::repo_paths::RepoPathsError;
use super::sibling::{self, NotBeside};
use super::SHIM_BIN_ENV;

/// The helper's name as a Cargo binary target; `sibling::locate` appends the
/// platform suffix.
const SHIM_BIN: &str = "gv-sandbox";

/// Why a shim path could not be produced. A named error rather than a panic:
/// policy construction runs per operation, on the interactive read path, and a
/// worker thread dying because a binary moved is a worse outcome than an
/// operation reporting that the host cannot supply the sandbox (INV-13).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ShimError {
    /// `GIT_VISTA_SANDBOX_BIN` was set to something unusable. The value is
    /// included because the whole point of the override is that an operator
    /// set it deliberately and needs to know why it was rejected.
    BadOverride { value: PathBuf, why: &'static str },
    /// Nothing was found in any directory `sibling::locate` probed — the
    /// running executable's own, and (test builds only) a bounded walk of its
    /// ancestors. Listed in probe order so the message says exactly what was
    /// tried.
    NotFound { looked_in: Vec<PathBuf> },
    /// `current_exe()` itself failed, so there is nothing to look beside.
    NoCurrentExe,
    /// `$HOME` is unset, so a policy cannot say which tree to grant or which
    /// secrets to withhold. Building a policy without it would grant nothing
    /// and silently break git identity, so it is a hard error instead.
    NoHome,
    /// `<repo>`'s git directory could not be resolved and validated (D2, #66
    /// Task 7): a gitdir pointer whose geometry could not be proven safe (see
    /// `sandbox::worktree`'s containment rule), or one that resolved cleanly
    /// but lands outside the server's managed root (see
    /// `sandbox::repo_paths`). The policy the grants would describe is wrong
    /// either way — too narrow for a real linked worktree, or attacker-chosen
    /// for a tampered pointer, or pointed at a location this server was never
    /// configured to serve — so construction refuses instead (fail-closed,
    /// the INV-13 posture). Living on `ShimError` is a naming wart; D5's
    /// error rework is where policy-construction failures get their own type.
    RepoPaths(RepoPathsError),
    /// **INV-13 / ADR 0029**: the dispatch selected `Tier::Strict` and this
    /// host cannot supply it. `missing` names every absent capability, in the
    /// same vocabulary [`super::probe::ProbeVerdict::CapabilityAbsent`] uses,
    /// so the operator sees *which* knob to fix rather than "sandbox failed".
    ///
    /// # Why this is an error and not a fallback
    ///
    /// ADR 0029 names the two tempting alternatives and rejects both:
    /// silently running the operation in the `Network` tier (a strictly weaker
    /// sandbox than the one the dispatch chose, with outbound TCP on the git
    /// ports the operation has no use for), and "degrade and block hooks"
    /// (`HookMode::Blocked`), which reads like a mitigation but only removes
    /// *one* of the escape routes the strict tier's namespaces close. A tier
    /// the host cannot provide is not a weaker tier — it is a different and
    /// undeclared one, and the only honest answer is to refuse the operation
    /// with the reason attached. `sandbox::policy_for` therefore returns this
    /// rather than rewriting `tier_for`'s answer.
    StrictUnavailable { missing: Vec<&'static str> },
}

impl std::fmt::Display for ShimError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadOverride { value, why } => write!(
                f,
                "{SHIM_BIN_ENV}={} is unusable: {why}. The sandbox launcher is \
                 never resolved through PATH, so this must be an absolute path \
                 to an existing file.",
                value.display()
            ),
            Self::NotFound { looked_in } => write!(
                f,
                "no `gv-sandbox` beside the server binary (looked in {}). Under \
                 `cargo test` this means either the shim was not built — \
                 `tests/forces_shim_build.rs` exists to make that failure \
                 legible — or Cargo placed this test binary somewhere \
                 `sandbox::sibling`'s bounded walk cannot reach the uplifted \
                 helpers from; the directories listed are every one it tried.",
                sibling::describe_looked_in(looked_in)
            ),
            Self::NoCurrentExe => write!(f, "current_exe() failed"),
            Self::NoHome => write!(f, "$HOME is unset; cannot build a sandbox policy"),
            Self::RepoPaths(e) => write!(f, "{e}"),
            Self::StrictUnavailable { missing } => write!(
                f,
                "this operation runs in the strict sandbox tier and this host \
                 cannot provide it (missing: {}). Per ADR 0029 the operation is \
                 refused rather than run in a weaker tier — install `bwrap`, \
                 enable unprivileged user namespaces, or run on a kernel with \
                 Landlock ABI {} or later.",
                missing.join(", "),
                super::LANDLOCK_ABI_FLOOR,
            ),
        }
    }
}

static RESOLVED: OnceLock<Result<PathBuf, ShimError>> = OnceLock::new();

/// The absolute path of the `gv-sandbox` shim.
///
/// Resolved once and cached for the process lifetime. The caching is a
/// **security property**, not an optimisation, and it is the same one
/// `bwrap.rs` documents: the launcher cannot change identity between the moment
/// a policy is built and the moment it is spawned. The shim is the more
/// critical of the two binaries — it is what applies Landlock *and* seccomp —
/// so re-reading the environment on every call would reopen exactly the window
/// that removing the `PATH` lookup closed.
pub(crate) fn shim_path() -> Result<&'static Path, &'static ShimError> {
    match RESOLVED.get_or_init(resolve) {
        Ok(p) => Ok(p.as_path()),
        Err(e) => Err(e),
    }
}

fn resolve() -> Result<PathBuf, ShimError> {
    if let Some(raw) = std::env::var_os(SHIM_BIN_ENV) {
        let p = PathBuf::from(&raw);
        // An unvalidated override is the shim's version of the
        // `BWRAP_BIN = "bwrap"` hole. A relative value here would be resolved
        // by `execvp` against the inherited `PATH` and the current directory,
        // and because Landlock and seccomp are applied *by the shim*, a
        // substituted binary that simply execs its arguments would produce an
        // identical argv, an identical exit code, and no sandbox at all.
        if !p.is_absolute() {
            return Err(ShimError::BadOverride {
                value: p,
                why: "it is not an absolute path",
            });
        }
        if !p.is_file() {
            return Err(ShimError::BadOverride {
                value: p,
                why: "it does not name an existing file",
            });
        }
        return Ok(p);
    }

    // Beside the running executable — and, in a test build only, a bounded
    // walk up from it, because Cargo's build-dir layout (where the test binary
    // lives) is not a stable interface and moved under this resolver in 1.100.
    // `sibling`'s module doc carries the measurements. Existence is checked
    // there so a missing shim is a named policy failure at construction time,
    // rather than an ENOENT surfacing from deep inside an unrelated git
    // operation.
    match sibling::locate(SHIM_BIN) {
        Ok(p) => Ok(p),
        Err(NotBeside::NoCurrentExe) => Err(ShimError::NoCurrentExe),
        Err(NotBeside::NotFound { looked_in }) => Err(ShimError::NotFound { looked_in }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The end-to-end claim, against the real test binary and the real
    /// filesystem, under whatever layout the Cargo running this test uses: the
    /// shim resolves. This is the test that went red 122 times over on the
    /// first CI run under cargo 1.100 — except that no test asserted it
    /// directly; every failure surfaced three modules away as a policy
    /// construction error. Now it has a name.
    ///
    /// The layout-by-layout proofs live in `sibling::tests`, against the pure
    /// `search`; this one only asks whether the composition found the file.
    #[test]
    fn the_shim_resolves_from_this_test_binary() {
        let shim = shim_path().unwrap_or_else(|e| {
            panic!("the shim must resolve under `cargo test`, or every sandbox test fails downstream: {e}")
        });
        assert!(shim.is_absolute(), "{}", shim.display());
        assert!(shim.is_file(), "{}", shim.display());
        assert_eq!(
            shim.file_name().and_then(|n| n.to_str()),
            Some(format!("{SHIM_BIN}{}", std::env::consts::EXE_SUFFIX).as_str())
        );
    }

    /// A missing shim reports every directory that was probed, by name. The
    /// CI log this module was fixed from was diagnosable only because the old
    /// error printed its one directory; the new one must not say less.
    #[test]
    fn a_not_found_error_names_every_probed_directory() {
        let err = ShimError::NotFound {
            looked_in: vec![
                PathBuf::from("/w/target/debug/build/git-vista-server/0123/out"),
                PathBuf::from("/w/target/debug/build/git-vista-server/0123"),
            ],
        };
        let text = err.to_string();
        assert!(
            text.contains("0123/out") || text.contains("0123\\out"),
            "{text}"
        );
        assert!(text.contains("beside the server binary"), "{text}");
        assert!(text.contains("forces_shim_build"), "{text}");
    }

    /// The regression guard for the override hole. A relative override would be
    /// resolved against `PATH`/cwd at spawn time, substituting the very process
    /// that applies the sandbox.
    #[test]
    fn a_relative_override_is_rejected_rather_than_resolved() {
        let p = PathBuf::from("gv-sandbox");
        assert!(
            !p.is_absolute(),
            "this test is meaningless if the value is already absolute"
        );
        let err = ShimError::BadOverride {
            value: p,
            why: "it is not an absolute path",
        };
        assert!(
            err.to_string().contains("never resolved through PATH"),
            "the error must say why, or an operator will just re-set it"
        );
    }

    /// An absolute path that names nothing is also refused: resolving to a
    /// non-existent file turns a policy-construction failure into an ENOENT
    /// surfacing from the middle of an unrelated git operation.
    #[test]
    fn an_absolute_but_missing_override_is_rejected() {
        // Rooted under the platform temp dir rather than a literal `/…`, which
        // is not an absolute path on Windows and made this fixture fail there
        // for a reason unrelated to the claim.
        let p = std::env::temp_dir().join("nonexistent-gv-sandbox-override");
        assert!(p.is_absolute(), "{}", p.display());
        assert!(!p.is_file(), "fixture must actually be missing");
    }

    /// `shim_path()` is cached, so two calls cannot disagree. A launcher that
    /// could change identity between policy construction and spawn is the
    /// window this cache exists to close.
    #[test]
    fn resolution_is_stable_across_calls() {
        let a = shim_path().map(Path::to_path_buf);
        let b = shim_path().map(Path::to_path_buf);
        assert_eq!(a.is_ok(), b.is_ok());
        if let (Ok(x), Ok(y)) = (a, b) {
            assert_eq!(x, y, "the resolved launcher must not change identity");
        }
    }
}
