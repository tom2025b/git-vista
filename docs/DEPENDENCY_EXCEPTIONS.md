# Dependency exceptions register

`cargo audit` runs as its own CI check (see `.github/workflows/ci.yml`) and is
configured to fail the build on any advisory — including "unmaintained"
warnings, not just CVSS-scored vulnerabilities (`--deny warnings`, see the
audit job). An accepted exception does not mean "ignore forever": it means
"ignore until the date below," after which the build fails again unless the
row is renewed with a fresh look and a new expiry.

## How this stays in sync with `.cargo/audit.toml`

`.cargo/audit.toml`'s `[advisories].ignore` list is the mechanism cargo-audit
actually reads. This file is the human-readable record of *why* each entry
exists, who owns it, and when it expires — cargo-audit's config format has no
concept of expiry. The two files are kept in sync **by hand**, entry for
entry, and the CI job enforces that "by hand" doesn't quietly turn into
"drifted":

- The "Dependency exceptions register" step in `.github/workflows/ci.yml`
  parses both files, fails if an advisory ID appears in one but not the
  other, and fails if any row's expiry date has passed (regardless of what
  `.cargo/audit.toml` still says — an expired row fails the build even though
  the config file still lists it as ignored, until someone removes it or
  renews the date in both places).

```mermaid
flowchart TD
    A["cargo audit finds an advisory ID"] --> B{"ID in .cargo/audit.toml<br/>ignore list?"}
    B -- "no" --> F["Build fails<br/>new advisory, no exception"]
    B -- "yes" --> C{"ID has a matching row<br/>in DEPENDENCY_EXCEPTIONS.md?"}
    C -- "no" --> F2["Build fails<br/>exceptions register step"]
    C -- "yes" --> D{"Row's expiry date<br/>still in the future?"}
    D -- "no" --> F3["Build fails<br/>exception expired, renew or resolve"]
    D -- "yes" --> E["Advisory ignored,<br/>build proceeds"]
```

## Current exceptions

As of 2026-12-07 (cargo-audit 0.22.2, the version the CI job pins), after
moving `url`, `serde_json`, `quinn-udp` and `rustix` to their patched releases,
replacing the yanked `async-executor` 1.14.0 and `pin-project-lite` 0.2.17, and
bumping `rusqlite` 0.32 → 0.42 so the bundled SQLite closes RUSTSEC-2026-0459,
`cargo audit` against this workspace's `Cargo.lock` (571 crate dependencies)
finds **no CVSS-scored vulnerabilities** — only informational warnings. Seven
are "unmaintained": three transitive dependencies of `leptos` 0.6.15 (the
frontend framework), one pulled in by the latest `serde_yaml_ng`, and three
pulled in by the latest Linux Secret Service backend selected by `keyring`.
None are listed because a vulnerability was found in this tree; they are listed
because `--deny warnings` treats "unmaintained" as build-failing.

**Accepted 2026-12-07 (Tom, option C):** the same run also reports nine
"unsound" notices (RUSTSEC-2026-0574 through RUSTSEC-2026-0582) against a
single crate, `heapless` 0.8.0, which `faster-hex` 0.10.1 pins under the
`gix = "=0.84.0"` pin in `crates/git-vista-git/Cargo.toml`. No compatible
update exists on that pin (the patched heapless is 0.9.4). Codex (2026-12-07)
found the heapless code path is disabled in this build because faster-hex is
used with the `alloc` feature (`faster-hex/std` enables `alloc`; faster-hex's
only heapless code is behind `not(feature = "alloc")`). The lockfile still
contains heapless 0.8.0, so `cargo audit` still reports the notices. The
proper fix is bumping gix 0.84.0 to 0.91.0 (drops heapless; MSRV 1.95; three
API fixes in `git-vista-git`), tracked in a follow-up issue. Tom accepted
these nine as 60-day exceptions expiring **2027-02-05**; the bump must land
before that expiry. The matching `ignore` entries are in `.cargo/audit.toml`.

The three leptos rows first expired on 2026-10-27 and were renewed on
2026-12-07 after a re-check: `cargo tree -i` still shows leptos 0.6.15 as the
only route to each crate and `cargo update --dry-run` offers no compatible
update. A leptos ≥0.7 migration would resolve only the `proc-macro-error` row;
`paste` and `proc-macro-error2` are still pulled in by every published leptos
tested (see the per-row notes). Whether to schedule that migration is a
decision recorded as open in `docs/adr-drafts/ci-green-options.md`. The renewed rows
share the re-look date the four October rows already carry, 2027-01-21, so the
whole register is re-examined in one sitting rather than one row at a time.

| Advisory ID | Crate | Why accepted | Owner | Expiry |
| --- | --- | --- | --- | --- |
| [RUSTSEC-2024-0436](https://rustsec.org/advisories/RUSTSEC-2024-0436) | `paste` 1.0.15 | Unmaintained-crate notice, not a vulnerability. Transitive dep of leptos's reactive core (`tachys`/`reactive_graph`/`reactive_stores`/`either_of`) — confirmed present at *every* published leptos version tested, not just the current 0.6: 0.7.8, 0.8.20, and 0.9.0-beta all still pull it in (2026-07-27 upgrade reconnaissance, `design-docs/2026-07-27-leptos-upgrade-recon.md`). There is no upgrade that removes it. This exception register is therefore the correct long-term answer, not a stopgap pending an upgrade. Renewed 2026-12-07: `cargo tree -i paste --target all` still shows only `leptos_dom`/`leptos_reactive` 0.6.15 as parents; `cargo update -p leptos --dry-run` locks 0 packages. | Tom | 2027-01-21 |
| [RUSTSEC-2024-0370](https://rustsec.org/advisories/RUSTSEC-2024-0370) | `proc-macro-error` 1.0.4 | Unmaintained-crate notice. Transitive dep of `leptos` 0.6.15 via `syn_derive` → `rstml` → `leptos_hot_reload`/`leptos_macro`. Unlike the other two rows here, this one genuinely *is* resolved by upgrading to leptos ≥0.7 (same 2026-07-27 recon) — but no upgrade is planned (estimated L/large effort; see the recon document), so the exception remains the practical answer for as long as that holds. Renewed 2026-12-07: same chain confirmed with `cargo tree -i proc-macro-error --target all`; whether to schedule the leptos migration is the open question in `docs/adr-drafts/ci-green-options.md`. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0173](https://rustsec.org/advisories/RUSTSEC-2026-0173) | `proc-macro-error2` 2.0.1 | Unmaintained-crate notice. Transitive dep of leptos's macro tooling — `leptos_macro` directly, and via `syn_derive` → `rstml` — confirmed present at *every* published leptos version tested, not just the current 0.6: 0.7.8, 0.8.20, and 0.9.0-beta all still pull it in (2026-07-27 upgrade reconnaissance, `design-docs/2026-07-27-leptos-upgrade-recon.md`). There is no upgrade that removes it. This exception register is therefore the correct long-term answer, not a stopgap pending an upgrade. Renewed 2026-12-07: `cargo tree -i proc-macro-error2 --target all` still shows `leptos_macro` 0.6.15 as the only parent. | Tom | 2027-01-21 |
| [RUSTSEC-2024-0449](https://rustsec.org/advisories/RUSTSEC-2024-0449) | `unsafe-libyaml` 0.2.11 | Unmaintained-crate notice, not a vulnerability. Transitive dep of `serde_yaml_ng` 0.10.0 through `git-vista-plan-runner`; 0.10.0 is the latest published `serde_yaml_ng`, so no compatible dependency update removes it. Replacing the YAML implementation is a separate compatibility change and should not be hidden inside this advisory refresh. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0371](https://rustsec.org/advisories/RUSTSEC-2026-0371) | `zbus_names` 4.3.4 | Unmaintained-crate notice, not a vulnerability. Transitive dep of `keyring` 4.2.0 via its latest `zbus-secret-service-keyring-store` 1.0.1 backend; both direct crates are already at their latest published releases, and the backend has not migrated to `zbus` 6. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0370](https://rustsec.org/advisories/RUSTSEC-2026-0370) | `zvariant` 5.15.0 | Unmaintained-crate notice, not a vulnerability. Same current `keyring` → `zbus-secret-service-keyring-store` → `secret-service` → `zbus` chain as `zbus_names`; no compatible published backend update removes it. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0372](https://rustsec.org/advisories/RUSTSEC-2026-0372) | `zvariant_derive` 5.15.0 | Unmaintained-crate notice, not a vulnerability. Same current `keyring` → `zbus-secret-service-keyring-store` → `secret-service` → `zbus` chain as `zbus_names`; no compatible published backend update removes it. | Tom | 2027-01-21 |
| [RUSTSEC-2026-0574](https://rustsec.org/advisories/RUSTSEC-2026-0574) | `heapless` 0.8.0 | Unsound notice (`FindMutView::pop` after mutating the value could use freed memory), not a vulnerability report against this tree. heapless 0.8.0 is a dependency of `faster-hex` 0.10.1, the hex codec `gix-hash` 0.25.1 and `gix-packetline` 0.21.5 use under the deliberate `gix = "=0.84.0"` pin in `crates/git-vista-git/Cargo.toml` (0.85 did not resolve; see the comment there). No compatible update exists on the 0.84 pin: `cargo update -p faster-hex -p heapless --dry-run` locks 0 packages, and the patched heapless is 0.9.4, a different semver major that faster-hex 0.10 does not accept. git-vista names neither crate. Codex (read-only review, 2026-12-07) found the heapless code path is disabled in this build: both Gitoxide consumers enable `faster-hex/std`, which enables `alloc`, and faster-hex's only heapless code is behind `not(feature = "alloc")`. The lockfile still contains heapless 0.8.0, so `cargo audit` still reports the notices. The proper fix is bumping gix 0.84.0 → 0.91.0, the first published gix that drops heapless (MSRV 1.95; three API fixes in `git-vista-git`: history.rs:150, stash.rs:88, tags.rs:235), tracked in a follow-up issue — see docs/adr-drafts/ci-green-options.md §4. Tom decided 2026-12-07 to accept these nine until 2027-02-05 and land the bump before that expiry. Nine advisories against one crate version, so nine rows: the register is one row per ID by construction. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0575](https://rustsec.org/advisories/RUSTSEC-2026-0575) | `heapless` 0.8.0 | Unsound notice (`Spsc::peek` used `Relaxed` ordering where `Acquire` was required). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0576](https://rustsec.org/advisories/RUSTSEC-2026-0576) | `heapless` 0.8.0 | Unsound notice (`IndexMap::truncate` could leave an inconsistent state). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0577](https://rustsec.org/advisories/RUSTSEC-2026-0577) | `heapless` 0.8.0 | Unsound notice (a panicking `Drop` implementation could lead to UB). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0578](https://rustsec.org/advisories/RUSTSEC-2026-0578) | `heapless` 0.8.0 | Unsound notice (`SortedLinkedList::zeroize` could leave an inconsistent state). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0579](https://rustsec.org/advisories/RUSTSEC-2026-0579) | `heapless` 0.8.0 | Unsound notice (`Deque`'s `TryFrom` was wrong when the deque ended up full). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0580](https://rustsec.org/advisories/RUSTSEC-2026-0580) | `heapless` 0.8.0 | Unsound notice (the treiber-stack implementation had a race condition). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0581](https://rustsec.org/advisories/RUSTSEC-2026-0581) | `heapless` 0.8.0 | Unsound notice (`Deque::make_contiguous` could break invariants). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |
| [RUSTSEC-2026-0582](https://rustsec.org/advisories/RUSTSEC-2026-0582) | `heapless` 0.8.0 | Unsound notice (`IndexMap::insert` on maps of `u16::MAX` elements could break an invariant). Same crate, same chain, same reasoning and same resolution path as RUSTSEC-2026-0574 above. | Tom | 2027-02-05 |

Each expiry is a re-look date, not a promise the crates will have moved by
then — it exists so the build re-raises the question
instead of a `[advisories].ignore` entry silently outliving anyone's memory
of why it's there. Renewing past that date requires an owner to actually
re-check `cargo audit`'s output and either extend the date with a reason or
resolve the upgrade.

## Adding a new exception

1. Confirm with `cargo audit` (or the CI job's failure output) which advisory
   ID needs an exception, and why it's genuinely acceptable to defer rather
   than fix now.
2. Add the ID to `.cargo/audit.toml`'s `ignore` list.
3. Add a matching row here: advisory ID, affected crate, the reason, an
   owner (a person, not a team), and an expiry date. No exception ships
   without an expiry — an exception without one is a permanent hole with
   paperwork.
4. Both files must be part of the same commit; the CI cross-check will fail
   the PR otherwise.

---

**Signed:** thomas2010 · 2026-07-27T20:51:16-04:00
