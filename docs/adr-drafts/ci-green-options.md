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
had no single defensible answer and are listed here; §4 was decided by Tom on
2026-12-07 and is kept below with the decision recorded.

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
     cycle. The risk is low rather than nil: these are unmaintained-crate
     notices, not vulnerability reports, so the evidence says "nobody will fix
     a future defect", not "there is no defect". The register's "no permanent
     holes" rule is being met on paper only for two of the three.
  2. Schedule the leptos migration. Removes one of three rows.
  3. Decide that `paste`/`proc-macro-error2` are permanent and reflect that
     honestly — e.g. a longer renewal window for rows whose "resolution" is
     "no published version of any dependency removes it". That is a change to
     the register's rules in `docs/DEPENDENCY_EXCEPTIONS.md`, so it needs an
     ADR, not a longer date quietly typed into a row.

## 2. The git 2.32 floor no longer builds with the runner's default C standard

`builtin/index-pack.c:89` uses `thread_local` as a struct tag
(`struct thread_local`); C23 makes that identifier a keyword and GCC 15
defaults to `-std=gnu23`, so the 2021 source no longer parses.

- **Works (chosen on this branch, CI-side only):** `CFLAGS='-g -O2 -Wall -std=gnu17'`
  on the `make` line in `.github/workflows/ci.yml` and in the local
  reproduction in `docs/SUPPORTED_VERSIONS.md`. The value is git's own default
  CFLAGS plus the standard the source was written against. It changes how the
  reviewed source is compiled, not which source is built — the #520 commit pin
  still gates the tree.
- **Confirmed by CI, 2026-12-07:** `-std=gnu17` is *sufficient*. The open
  worry was that GCC 14+ also turned implicit declarations, incompatible
  pointer types and int-conversions into hard errors regardless of `-std`, and
  nothing had compiled git 2.32 under GCC 15 before the branch was pushed (no
  Linux toolchain was reachable from the Windows session). The Core job's
  first run on the branch built the 2.32 floor with the flag and passed, so no
  second flag is needed.
- **Failed / not attempted:** nothing else was tried; nothing else was needed.
- **Options on principle (the flag works, so none is forced):**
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

## 4. `heapless` 0.8.0: nine `unsound` notices behind the `gix = "=0.84.0"` pin — decided 2026-12-07

**Decision (Tom, 2026-12-07) — option C:** accept the nine advisories as
60-day exceptions now, expiring **2027-02-05**, and open a follow-up issue for
the gix 0.84.0 → 0.91.0 upgrade. The upgrade must land before that expiry so
the rows are removed rather than renewed. The bump is *not* done on this
branch because it needs source changes in `git-vista-git`, not just pins (see
below). The issue is to be opened after the branch's exception commit lands.

### Where heapless comes from — corrected

`gix` is pinned `=0.84.0` in `crates/git-vista-git/Cargo.toml:25` and as a
`git-vista-server` dev-dependency. Under that pin, `gix-hash` 0.25.1 and
`gix-packetline` 0.21.5 use `faster-hex` 0.10.1, and faster-hex 0.10.1 lists
`heapless` 0.8.0 as a dependency, so heapless 0.8.0 is in `Cargo.lock`. The
patched heapless is 0.9.4, a different semver major that faster-hex 0.10 does
not accept.

An earlier draft of this section said faster-hex depends on heapless
*unconditionally* and that whether the hex path reaches the unsound containers
was not confirmed. Both statements are superseded by Codex's read-only review
of the published faster-hex 0.10.1 source (2026-12-07): both locked Gitoxide
consumers enable `faster-hex/std`, `std` enables `alloc`, and the only heapless
code path in faster-hex is gated on `not(feature = "alloc")`. The heapless
path is therefore compiled out of this build. `cargo audit` reasons from the
lockfile, not from feature-resolved code, which is why it still reports the
nine notices (RUSTSEC-2026-0574 through RUSTSEC-2026-0582).

- **Does not work:** `cargo update -p faster-hex -p heapless --dry-run` locks
  0 packages. There is no 0.10.x faster-hex newer than 0.10.1.

### What the gix bump looks like — Codex findings, 2026-12-07

- **0.91.0 is the first published gix that drops heapless.** A pins-only bump
  to 0.91.0 (the newest published release) removes heapless 0.8.0 from the
  lockfile, and `cargo audit --deny warnings` then exits 0. gix 0.89 and 0.90
  are *not* enough: their `gix-hash` is still on faster-hex 0.10.1.
- **MSRV rises from 1.85 to 1.95.**
- **A pins-only bump does not compile.** Three API breaks in `git-vista-git`
  need source changes (none implemented on this branch):
  1. `history.rs:150` — `gix::objs::find::Error` no longer exists.
  2. `stash.rs:88` — the match on `reference::find::existing::Error::NotFound`
     no longer compiles.
  3. `tags.rs:235` — `TagRef::pgp_signature` was renamed to
     `TagRef::signature`.
- Because of those three, the upgrade is a real dependency-upgrade change to
  `git-vista-git` with its own test surface (the `walk_history` suite and
  everything the server reads through gix), hence the follow-up issue rather
  than a commit on this PR.

### Options as they stood before the decision

1. Accept until a re-look date, then re-check.
2. Lift the gix pin to the current release and fix what breaks. Now known to
   mean 0.91.0, MSRV 1.95 and the three source fixes above.
3. Decide that `unsound` notices in a crate git-vista cannot reach are a
   class the register should treat differently from vulnerabilities. A rule
   change, so an ADR.

Option C as chosen is 1 now with 2 scheduled and dated: the exception buys 60
days, the issue carries the bump, and the expiry is the deadline.

### Landing status of the two halves

Still **not landed** as of this commit. The session that wrote this commit
(2026-12-07) again ran under a permission profile that refused every write to
`.cargo/audit.toml` (Edit and whole-file rewrite both denied as a sensitive
file). A register row without its ignore entry fails the CI cross-check by
design, so the register was deliberately left untouched rather than
half-committed; `docs/DEPENDENCY_EXCEPTIONS.md` still carries its "Known gap"
paragraph and the audit job stays red until both halves land together. The
appendix below is updated to the decided expiry (2027-02-05) and the
corrected reasoning, ready to land as one commit by someone who can write
`.cargo/audit.toml`. Measured on the branch's `Cargo.lock` before the refusal
was first discovered: `cargo audit --deny warnings` (0.22.2, CI's pin) reports
exactly these nine and nothing else.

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

Expiry is 2027-02-05 per Tom's 2026-12-07 decision (60 days). Commit message
for the pair: `fix(audit): accept nine heapless advisories until 2027-02-05
(Tom's decision)`. When landing, also rewrite the register's "Known gap,
2026-12-07" paragraph so it records the acceptance instead of the gap.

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

Append to the table in `docs/DEPENDENCY_EXCEPTIONS.md` (and in the same
commit replace the "Known gap, 2026-12-07" paragraph above it with a note
that Tom accepted the nine on 2026-12-07 as 60-day exceptions expiring
2027-02-05, with the gix 0.91 bump as the proper fix tracked in a follow-up
issue):

```markdown
| [RUSTSEC-2026-0574](https://rustsec.org/advisories/RUSTSEC-2026-0574) | `heapless` 0.8.0 | Unsound notice (`FindMutView::pop` after mutating the value could use freed memory), not a vulnerability report against this tree. heapless 0.8.0 is a dependency of `faster-hex` 0.10.1, the hex codec `gix-hash` 0.25.1 and `gix-packetline` 0.21.5 use under the deliberate `gix = "=0.84.0"` pin in `crates/git-vista-git/Cargo.toml` (0.85 did not resolve; see the comment there). No compatible update exists on the 0.84 pin: `cargo update -p faster-hex -p heapless --dry-run` locks 0 packages, and the patched heapless is 0.9.4, a different semver major that faster-hex 0.10 does not accept. git-vista names neither crate. Codex (read-only review, 2026-12-07) found the heapless code path is disabled in this build: both Gitoxide consumers enable `faster-hex/std`, which enables `alloc`, and faster-hex's only heapless code is behind `not(feature = "alloc")`. The lockfile still contains heapless 0.8.0, so `cargo audit` still reports the notices. The proper fix is bumping gix 0.84.0 → 0.91.0, the first published gix that drops heapless (MSRV 1.95; three API fixes in `git-vista-git`: history.rs:150, stash.rs:88, tags.rs:235), tracked in a follow-up issue — see docs/adr-drafts/ci-green-options.md §4. Tom decided 2026-12-07 to accept these nine until 2027-02-05 and land the bump before that expiry. Nine advisories against one crate version, so nine rows: the register is one row per ID by construction. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0575](https://rustsec.org/advisories/RUSTSEC-2026-0575) | `heapless` 0.8.0 | Unsound notice (`Spsc::peek` used `Relaxed` ordering where `Acquire` was required). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0576](https://rustsec.org/advisories/RUSTSEC-2026-0576) | `heapless` 0.8.0 | Unsound notice (`IndexMap::truncate` could leave an inconsistent state). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0577](https://rustsec.org/advisories/RUSTSEC-2026-0577) | `heapless` 0.8.0 | Unsound notice (a panicking `Drop` implementation could lead to UB). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0578](https://rustsec.org/advisories/RUSTSEC-2026-0578) | `heapless` 0.8.0 | Unsound notice (`SortedLinkedList::zeroize` could leave an inconsistent state). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0579](https://rustsec.org/advisories/RUSTSEC-2026-0579) | `heapless` 0.8.0 | Unsound notice (`Deque`'s `TryFrom` was wrong when the deque ended up full). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0580](https://rustsec.org/advisories/RUSTSEC-2026-0580) | `heapless` 0.8.0 | Unsound notice (the treiber-stack implementation had a race condition). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0581](https://rustsec.org/advisories/RUSTSEC-2026-0581) | `heapless` 0.8.0 | Unsound notice (`Deque::make_contiguous` could break invariants). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0582](https://rustsec.org/advisories/RUSTSEC-2026-0582) | `heapless` 0.8.0 | Unsound notice (`IndexMap::insert` on maps of `u16::MAX` elements could break an invariant). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
```

The `ignore` block was measured as the exact set that makes `cargo audit
--deny warnings` (0.22.2) pass against this branch's `Cargo.lock`; the two
halves must land in one commit or the "register is honest" step fails.
