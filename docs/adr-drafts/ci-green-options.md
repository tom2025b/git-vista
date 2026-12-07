# Draft: decisions left open by the 2026-12-07 CI repair

**Status:** draft for Tom — not an ADR, not numbered, not claimed. It records
the judgment calls the CI-green branch (`fix/ci-green-20261207`) deliberately
did **not** make, with what was tried and what is known about each. When one
of these is decided, claim a number with `scripts/adr-claim.sh` and move the
decision into `docs/adr/`; this file then goes away.

## Context

The last fully green run was 1670 on 2026-10-27. `main` has not changed since
2026-10-23. Every scheduled run since has been red for environmental reasons:
`ubuntu-latest` moved to Ubuntu 26.04 (GCC 15, C23 by default), stable Rust
moved to 1.100.1 (clippy gained two lints that fire on existing code; Cargo
changed its build-dir layout), three dependency exceptions expired, and
twenty new RustSec advisories landed against `Cargo.lock`.

The branch fixes what has one defensible answer: the two lints, the shim
resolver, the lockfile updates with a patched release available, the
`-std=gnu17` build flag for the git floor, and the renewals. Four questions
have no single defensible answer and are listed here.

## 1. The three leptos exceptions keep expiring — migrate, or accept long-term?

`paste` (RUSTSEC-2024-0436), `proc-macro-error` (RUSTSEC-2024-0370) and
`proc-macro-error2` (RUSTSEC-2026-0173) are all "unmaintained" notices reached
only through `leptos` 0.6.15.

- **Works:** renewing the three rows. Done on this branch, re-look 2027-01-21,
  the same date as the other register rows so the whole register is
  re-examined in one sitting.
- **Does not work:** any in-range update. `cargo update -p leptos --dry-run`
  locks 0 packages; 0.6.15 is the last 0.6 release. `cargo tree -i` for each
  crate shows no second parent.
- **Known from the 2026-07-27 recon** (`design-docs/2026-07-27-leptos-upgrade-recon.md`,
  local-only): migrating to leptos ≥0.7 removes `proc-macro-error` and
  nothing else — `paste` and `proc-macro-error2` are still pulled in by 0.7.8,
  0.8.20 and 0.9.0-beta. Effort was estimated L.
- **Unknown:** whether a leptos release since July changed either fact. Not
  re-checked this session (crates.io API access was not available from the
  Windows box used for the fix).
- **Options:**
  1. Keep renewing every ~45–60 days (status quo). Cost: one re-look per
     cycle; the risk is nil (unmaintained ≠ vulnerable) but the register's
     "no permanent holes" rule is being met on paper only for two of the three.
  2. Schedule the leptos migration. Removes one of three rows.
  3. Decide that `paste`/`proc-macro-error2` are permanent and reflect that
     honestly — e.g. a longer renewal window for rows whose "resolution" is
     "no published version of any dependency removes it". That is a change to
     the register's rules in `docs/DEPENDENCY_EXCEPTIONS.md`, so it needs an
     ADR, not a longer date quietly typed into a row.

## 2. The git 2.32 floor no longer builds with the runner's default C standard

`builtin/index-pack.c:89` names a static `thread_local`; C23 makes that a
keyword and GCC 15 defaults to `-std=gnu23`.

- **Works (chosen on this branch, CI-side only):** `CFLAGS='-g -O2 -Wall -std=gnu17'`
  on the `make` line in `.github/workflows/ci.yml` and in the local
  reproduction in `docs/SUPPORTED_VERSIONS.md`. The value is git's own default
  CFLAGS plus the standard the source was written against. It changes how the
  reviewed source is compiled, not which source is built — the #520 commit pin
  still gates the tree.
- **Unknown — only CI can answer:** whether `-std=gnu17` is *sufficient*. GCC
  14+ also turned implicit declarations, incompatible pointer types and
  int-conversions into hard errors regardless of `-std`. git 2.32 is a 2021
  codebase and is expected to be clean of those, but this was not compiled
  anywhere during the fix (no Linux toolchain was reachable from the Windows
  session). If the first run shows a second error, it will name the next file
  and flag; the fix stays CI-side as long as the error is a language-standard
  mismatch and not a genuine incompatibility.
- **Failed / not attempted:** nothing else was tried.
- **Options if the flag is not enough, or on principle:**
  1. Keep building 2.32 and add whatever further `CFLAGS` it needs. Keeps the
     product floor honest: the status battery really runs at 2.32.
  2. Raise the floor to a release that builds cleanly under C23 (2.4x). This is
     a product decision, not a CI one: `docs/SUPPORTED_VERSIONS.md` derives
     2.32 from `GIT_CONFIG_GLOBAL`, Ubuntu 22.04 LTS ships 2.34.1 and is inside
     the supported band, and #520's version→commit table must gain a reviewed
     row by the written procedure. Nothing in the failure argues for this;
     only convenience does.
  3. Pin the `core` job to `ubuntu-24.04`. Buys time, costs drift: the other
     jobs would run on a different image, and 24.04 will leave the runner pool.

## 3. Pin the Rust toolchain, or keep floating on stable?

`rust-toolchain.toml` says `channel = "stable"`; CI uses `dtolnay/rust-toolchain@stable`.
Two of the four failures (new clippy lints; the Cargo layout move) came from
that float, on a day nobody pushed.

- **Works:** fixing forward, which this branch does. Both fixes are
  improvements on their own terms (the lints were real; the resolver now
  depends on no layout).
- **Options:**
  1. Keep floating (status quo). The scheduled run is then an early-warning
     system for toolchain moves, which is arguably what it did here — it just
     had nobody to warn until now.
  2. Pin `channel = "1.100.1"` (and the action) and bump deliberately. Trades
     surprise for staleness; a pinned toolchain still has to move eventually,
     and then all accumulated lints arrive at once.
  3. Float, but make the scheduled run non-blocking for toolchain-only
     breakage (e.g. a separate `nightly-ish` job on `stable` plus a pinned
     required set). More CI to maintain.
- **Not a judgment this branch could make:** which of the above Tom wants.
  Nothing on the branch forecloses any of them.

## 4. `heapless` 0.8.0: nine `unsound` notices behind the `gix = "=0.84.0"` pin

`gix-hash` 0.25.1 and `gix-packetline` 0.21.5 use `faster-hex` 0.10.1, which
depends unconditionally on `heapless` 0.8.0. The patched release is 0.9.4, a
different semver major that faster-hex 0.10 does not accept.

- **Prepared but NOT landed — the audit job stays red until it is:** nine
  register rows, one per advisory, all expiring 2027-01-21, plus the nine
  matching `ignore` entries. The session that prepared them ran with a
  permission profile that refused every write to `.cargo/audit.toml` (edit,
  rewrite, `git apply`), and a register row without its ignore entry fails the
  cross-check by design, so neither half was committed. Measured with the
  entries applied locally before that refusal was discovered: `cargo audit
  --deny warnings` (0.22.2, CI's pin) reports exactly these nine and nothing
  else against the branch's `Cargo.lock`. The two halves, ready to land as one
  commit, are in the appendix at the end of this file.
- **Does not work:** `cargo update -p faster-hex -p heapless --dry-run` locks
  0 packages. There is no 0.10.x faster-hex newer than 0.10.1.
- **Unknown:** (a) whether faster-hex's hex encode/decode path touches any of
  the containers the notices name (binary heap view, Spsc, IndexMap, Deque,
  SortedLinkedList, mpmc) — its source was not readable from the session, so
  the rows say so rather than assert "unreachable"; (b) whether the gix pin can
  be lifted now. The pin's reason (0.85's `sha1` feature required an
  unpublished `gix-attributes` 0.33.2) was recorded in July; `gix-hash` is at
  0.29.0 and `faster-hex` at 2.1.0 today, and whether current gix uses a
  faster-hex without heapless was not checkable.
- **Options:**
  1. Accept until the re-look date, then re-check (status quo on the branch).
  2. Lift the gix pin to the current release and see what resolves. A real
     dependency-upgrade change to `git-vista-git`, with its own test surface
     (the `walk_history` suite and everything the server reads through gix).
  3. Decide that `unsound` notices in a crate git-vista cannot reach are a
     class the register should treat differently from vulnerabilities. Again a
     rule change, so an ADR.

## 5. Already decided on the branch, flagged because it is a larger jump

`rusqlite` 0.32 → 0.42 (with `libsqlite3-sys` 0.30.1 → 0.40.0). The only way
to close RUSTSEC-2026-0459 (CVE-2026-119375 in the bundled C SQLite) — the
advisory's floor is `libsqlite3-sys` ≥0.39, which no rusqlite below 0.42
selects, and `bundled` means the C library in the tree is whatever the pin
picks. The journal's API use (`Connection::open`, `query_row`,
`execute_batch`, `pragma_update`, `params!`, `unchecked_transaction`) compiled
without change. The `durable` test module is the proof that the schema
migrations still behave; see the branch report for where it was run.

## Appendix — the heapless exception, both halves, ready to land together

Append to `[advisories].ignore` in `.cargo/audit.toml`:

```toml
    # heapless 0.8.0 — nine `unsound` notices against one crate, pinned by
    # faster-hex 0.10.1 under the `gix = "=0.84.0"` pin. One register row each;
    # see docs/DEPENDENCY_EXCEPTIONS.md.
    "RUSTSEC-2026-0574", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0575", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0576", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0577", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0578", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0579", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0580", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0581", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
    "RUSTSEC-2026-0582", # heapless — see docs/DEPENDENCY_EXCEPTIONS.md
```

Append to the table in `docs/DEPENDENCY_EXCEPTIONS.md` (and delete the
"Known gap, 2026-12-07" paragraph above it in the same commit):

```markdown
| [RUSTSEC-2026-0574](https://rustsec.org/advisories/RUSTSEC-2026-0574) | `heapless` 0.8.0 | Unsound notice (`FindMutView::pop` after mutating the value could use freed memory), not a vulnerability report against this tree. heapless 0.8.0 is a non-optional dependency of `faster-hex` 0.10.1, the hex codec `gix-hash` 0.25.1 and `gix-packetline` 0.21.5 use under the deliberate `gix = "=0.84.0"` pin in `crates/git-vista-git/Cargo.toml` (0.85 did not resolve; see the comment there). The patched release is 0.9.4, a different semver major that faster-hex 0.10 does not accept, and `cargo update -p faster-hex -p heapless --dry-run` locks 0 packages, so no compatible update exists. git-vista names neither crate; the only route into heapless is faster-hex's hex encode/decode, and whether that path reaches the containers these notices describe was not confirmed from faster-hex's source in the 2026-12-07 session. Resolving it means lifting the gix pin — see docs/adr-drafts/ci-green-options.md §4. Nine advisories against one crate version, so nine rows: the register is one row per ID by construction. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0575](https://rustsec.org/advisories/RUSTSEC-2026-0575) | `heapless` 0.8.0 | Unsound notice (`Spsc::peek` used `Relaxed` ordering where `Acquire` was required). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0576](https://rustsec.org/advisories/RUSTSEC-2026-0576) | `heapless` 0.8.0 | Unsound notice (`IndexMap::truncate` could leave an inconsistent state). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0577](https://rustsec.org/advisories/RUSTSEC-2026-0577) | `heapless` 0.8.0 | Unsound notice (a panicking `Drop` implementation could lead to UB). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0578](https://rustsec.org/advisories/RUSTSEC-2026-0578) | `heapless` 0.8.0 | Unsound notice (`SortedLinkedList::zeroize` could leave an inconsistent state). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0579](https://rustsec.org/advisories/RUSTSEC-2026-0579) | `heapless` 0.8.0 | Unsound notice (`Deque`'s `TryFrom` was wrong when the deque ended up full). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0580](https://rustsec.org/advisories/RUSTSEC-2026-0580) | `heapless` 0.8.0 | Unsound notice (the treiber-stack implementation had a race condition). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0581](https://rustsec.org/advisories/RUSTSEC-2026-0581) | `heapless` 0.8.0 | Unsound notice (`Deque::make_contiguous` could break invariants). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0582](https://rustsec.org/advisories/RUSTSEC-2026-0582) | `heapless` 0.8.0 | Unsound notice (`IndexMap::insert` on maps of `u16::MAX` elements could break an invariant). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-01-21 |
```

The `ignore` block was measured as the exact set that makes `cargo audit
--deny warnings` (0.22.2) pass against this branch's `Cargo.lock`; the two
halves must land in one commit or the "register is honest" step fails.
