//! Locating a helper binary that is built *alongside* the server — `gv-sandbox`
//! and `gv-sandbox-reaper` — without depending on where Cargo chooses to put
//! the executable that is doing the looking.
//!
//! # The rule in production: one directory, no guessing
//!
//! A packaged server has its helpers beside it, and that is the only place a
//! production binary ever looks. `shim.rs` explains why that is a security
//! property and not a convenience: the shim is what applies Landlock and
//! seccomp, so widening where it may be found widens who may supply it.
//! Nothing here changes that — a release build probes exactly one directory,
//! the running executable's own, as it always has.
//!
//! # The exception under `cargo test`: walk up, bounded
//!
//! Under `cargo test` the running executable is the test binary, and Cargo
//! places that wherever its *build-dir* layout says. That layout is documented
//! as "internal to Cargo, and subject to change", and it changed in Cargo
//! 1.100.0. The helpers, by contrast, are *final artifacts*, uplifted into
//! `target/<profile>/` — the half of the layout Cargo does document and keep.
//! Measured, as the two layouts this crate has met so far:
//!
//! ```text
//! cargo < 1.100   target/debug/deps/git_vista_server-<hash>          (1 step below the helpers)
//! cargo >= 1.100  target/debug/build/git-vista-server/<hash>/out/…   (4 steps below the helpers)
//! helpers         target/debug/gv-sandbox, target/debug/gv-sandbox-reaper
//! ```
//!
//! The previous resolver hard-coded the first layout — "if the parent is named
//! `deps`, step out of it once" — and on the first scheduled run after the CI
//! runner moved to 1.100.1 every shim-dependent test failed with "no
//! `gv-sandbox` beside the server binary (looked in
//! target/debug/build/git-vista-server/<hash>/out)": 18 in the sandbox job, 104
//! in the contract job, with no code change on `main`. Encoding the new layout
//! the same way would fail the same way on the next move.
//!
//! So the test build does not know any layout. It probes the executable's own
//! directory first, then each ancestor in turn, and stops after
//! [`MAX_ANCESTORS`] of them. Every layout Cargo has used keeps the test binary
//! *beneath* the profile directory the helpers are uplifted into, so the walk
//! finds them without naming the path in between. The bound is what keeps this
//! a lookup rather than a search: a missing helper in a test build probes a
//! handful of directories inside the target tree and then reports every one of
//! them, by name, in the error.
//!
//! The walk is compiled only into this crate's own test binary
//! (`cfg!(test)`). It is not a runtime switch, so no environment variable and
//! no file on disk can turn it on for a production server.
//!
//! What this deliberately does **not** do is spawn `cargo` to ask it where the
//! artifacts are (Cargo's documented answer for tools that need the build-dir
//! layout is its JSON messages). A policy resolver that executes a build tool
//! from inside the server's own code is the wrong shape for a sandbox chokepoint
//! even in a test build, and integration tests already have the documented
//! `env!("CARGO_BIN_EXE_<name>")` for the same question — see
//! `tests/forces_shim_build.rs`.

use std::path::{Path, PathBuf};

/// How many ancestors above the executable's own directory a test build may
/// probe. The Cargo 1.100 layout needs four (`out` → `<hash>` → `<pkg>` →
/// `build` → the profile directory); the pre-1.100 layout needed one. Eight
/// leaves room for a layout that is deeper again without a test binary in a
/// shallow checkout ever probing a developer's home directory or `/`.
pub(crate) const MAX_ANCESTORS: usize = 8;

/// Whether this build walks ancestors at all. A compile-time fact, not a
/// runtime one: only the crate's own test binary says `true`.
const WALK_ANCESTORS: bool = cfg!(test);

/// Why a helper could not be located.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum NotBeside {
    /// `current_exe()` itself failed, so there is nothing to look beside.
    NoCurrentExe,
    /// The helper was in none of the directories probed, listed in the order
    /// they were probed (the executable's own directory first).
    NotFound { looked_in: Vec<PathBuf> },
}

/// The absolute path of helper binary `name` (without any platform suffix)
/// located relative to the running executable, per the module doc's rule.
pub(crate) fn locate(name: &str) -> Result<PathBuf, NotBeside> {
    let exe = std::env::current_exe().map_err(|_| NotBeside::NoCurrentExe)?;
    let start = exe.parent().ok_or(NotBeside::NoCurrentExe)?;
    let file_name = format!("{name}{}", std::env::consts::EXE_SUFFIX);
    search(start, &file_name, WALK_ANCESTORS, &|p| p.is_file())
}

/// The pure core of [`locate`]: probe `start`, then — only when
/// `walk_ancestors` — at most [`MAX_ANCESTORS`] of its ancestors, nearest
/// first, for a file named `file_name`. `is_file` is injected so the layouts
/// Cargo has used can be asserted on without a filesystem.
pub(crate) fn search(
    start: &Path,
    file_name: &str,
    walk_ancestors: bool,
    is_file: &dyn Fn(&Path) -> bool,
) -> Result<PathBuf, NotBeside> {
    let probes = if walk_ancestors { 1 + MAX_ANCESTORS } else { 1 };
    let mut looked_in = Vec::with_capacity(probes);
    for dir in start.ancestors().take(probes) {
        let candidate = dir.join(file_name);
        looked_in.push(dir.to_path_buf());
        if is_file(&candidate) {
            return Ok(candidate);
        }
    }
    Err(NotBeside::NotFound { looked_in })
}

/// Renders `looked_in` for an error message: one directory per entry, in probe
/// order, so the operator sees exactly what was tried and nothing that was not.
pub(crate) fn describe_looked_in(looked_in: &[PathBuf]) -> String {
    looked_in
        .iter()
        .map(|p| p.display().to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fake filesystem: exactly these files exist. Compared by `Path`
    /// equality, which is component-wise, so `/` and `\` separators agree on
    /// Windows and the fixtures below can be written once.
    fn only(files: &[&str]) -> impl Fn(&Path) -> bool {
        let files: Vec<PathBuf> = files.iter().map(PathBuf::from).collect();
        move |p: &Path| files.iter().any(|f| f == p)
    }

    const SHIM: &str = "gv-sandbox";

    /// The production rule: the helper beside the executable is found.
    #[test]
    fn a_production_binary_finds_the_sibling() {
        let fs = only(&["/opt/gv/gv-sandbox"]);
        assert_eq!(
            search(Path::new("/opt/gv"), SHIM, false, &fs),
            Ok(PathBuf::from("/opt/gv/gv-sandbox"))
        );
    }

    /// The production rule, the other half: a helper in a *parent* directory is
    /// NOT found, and the error names the one directory that was probed. This
    /// is the test that pins "a release build probes exactly one directory" —
    /// widening it is a security change, not a convenience.
    #[test]
    fn a_production_binary_never_walks_up() {
        let fs = only(&["/opt/gv-sandbox", "/gv-sandbox"]);
        assert_eq!(
            search(Path::new("/opt/gv"), SHIM, false, &fs),
            Err(NotBeside::NotFound {
                looked_in: vec![PathBuf::from("/opt/gv")]
            })
        );
    }

    /// The layout every cargo before 1.100 used: the test binary one directory
    /// below the uplifted helpers, in `deps/`.
    #[test]
    fn a_test_binary_under_the_pre_1_100_deps_layout_finds_the_uplifted_helper() {
        let fs = only(&["/w/target/debug/gv-sandbox"]);
        assert_eq!(
            search(Path::new("/w/target/debug/deps"), SHIM, true, &fs),
            Ok(PathBuf::from("/w/target/debug/gv-sandbox"))
        );
    }

    /// The layout cargo 1.100 introduced — the one that turned 122 tests red on
    /// CI: the test binary four directories below the uplifted helpers, under a
    /// per-package `build/<pkg>/<hash>/out/`.
    #[test]
    fn a_test_binary_under_the_1_100_build_dir_layout_finds_the_uplifted_helper() {
        let fs = only(&["/w/target/debug/gv-sandbox"]);
        assert_eq!(
            search(
                Path::new("/w/target/debug/build/git-vista-server/0123abcd/out"),
                SHIM,
                true,
                &fs
            ),
            Ok(PathBuf::from("/w/target/debug/gv-sandbox"))
        );
    }

    /// `--target <triple>` inserts the triple above the profile directory for
    /// test binary and helpers alike; the walk is relative, so it does not care.
    #[test]
    fn a_target_triple_layout_is_handled_without_naming_it() {
        let fs = only(&["/w/target/x86_64-unknown-linux-gnu/release/gv-sandbox"]);
        assert_eq!(
            search(
                Path::new(
                    "/w/target/x86_64-unknown-linux-gnu/release/build/git-vista-server/ff/out"
                ),
                SHIM,
                true,
                &fs
            ),
            Ok(PathBuf::from(
                "/w/target/x86_64-unknown-linux-gnu/release/gv-sandbox"
            ))
        );
    }

    /// Nearest wins. A test build must resolve the helper from *its* profile
    /// directory, never one further up the tree.
    #[test]
    fn the_nearest_helper_wins() {
        let fs = only(&["/w/target/debug/gv-sandbox", "/w/gv-sandbox", "/gv-sandbox"]);
        assert_eq!(
            search(Path::new("/w/target/debug/deps"), SHIM, true, &fs),
            Ok(PathBuf::from("/w/target/debug/gv-sandbox"))
        );
    }

    /// The bound is real: a helper placed above the walk's reach is not found,
    /// and the error lists exactly the start directory plus [`MAX_ANCESTORS`]
    /// ancestors — no more. Remove `.take(probes)` and this goes red.
    #[test]
    fn the_walk_stops_after_max_ancestors_and_reports_every_probe() {
        // 12 components below root; the helper sits at the root, 12 up.
        let start = Path::new("/a/b/c/d/e/f/g/h/i/j/k/l");
        let fs = only(&["/gv-sandbox"]);
        let err = search(start, SHIM, true, &fs).unwrap_err();
        let NotBeside::NotFound { looked_in } = err else {
            panic!("expected NotFound, got {err:?}");
        };
        assert_eq!(looked_in.len(), 1 + MAX_ANCESTORS);
        assert_eq!(looked_in[0], start);
        assert_eq!(looked_in[MAX_ANCESTORS], Path::new("/a/b/c/d"));
    }

    /// The platform suffix is applied: on Windows the helper is `gv-sandbox.exe`.
    /// Not a Windows port of the sandbox — it is what lets the resolver's
    /// end-to-end test in `shim.rs` run on every host that can build the crate.
    #[test]
    fn locate_appends_the_platform_executable_suffix() {
        let expected = format!("gv-sandbox{}", std::env::consts::EXE_SUFFIX);
        match locate("gv-sandbox") {
            Ok(p) => assert_eq!(p.file_name().unwrap().to_str().unwrap(), expected),
            Err(NotBeside::NotFound { looked_in }) => {
                panic!("gv-sandbox was not built beside this test binary; looked in {looked_in:?}")
            }
            Err(NotBeside::NoCurrentExe) => panic!("current_exe() failed"),
        }
    }

    /// On a real filesystem, both measured Cargo layouts resolve to the same
    /// uplifted file, and the production rule still refuses to walk.
    #[test]
    fn both_measured_cargo_layouts_resolve_on_a_real_filesystem() {
        let root = tempfile::tempdir().expect("tempdir");
        let profile = root.path().join("debug");
        let helper = profile.join(SHIM);
        std::fs::create_dir_all(&profile).unwrap();
        std::fs::write(&helper, b"#!/bin/true\n").unwrap();

        let old = profile.join("deps");
        let new = profile
            .join("build")
            .join("git-vista-server")
            .join("0123abcd")
            .join("out");
        std::fs::create_dir_all(&old).unwrap();
        std::fs::create_dir_all(&new).unwrap();

        let real = |p: &Path| p.is_file();
        assert_eq!(search(&old, SHIM, true, &real), Ok(helper.clone()));
        assert_eq!(search(&new, SHIM, true, &real), Ok(helper.clone()));
        assert_eq!(
            search(&new, SHIM, false, &real),
            Err(NotBeside::NotFound {
                looked_in: vec![new.clone()]
            }),
            "a production binary in the 1.100 layout must still probe one directory only"
        );
    }

    /// The error text names every probed directory, in order — the property the
    /// CI failure that motivated this module depended on to be diagnosable.
    #[test]
    fn describe_looked_in_lists_every_probe_in_order() {
        let dirs = vec![PathBuf::from("/w/out"), PathBuf::from("/w")];
        let text = describe_looked_in(&dirs);
        let first = text.find("out").expect("first probe present");
        let second = text.rfind("/w").expect("second probe present");
        assert!(first < second, "{text}");
    }
}
