# Proofgate ? DoraHacks Stellar Hacks: Full Orbit Submission

**SUBMITTED on 2026-12-18.** DoraHacks confirmed that Proofgate was submitted to
Stellar Hacks: Full Orbit and is **under review**. Build:
https://dorahacks.io/build/55387

The 2026-12-18 text below is preserved as the historical submission record; the
current verified state is summarized first.

## Current verified build (2027-01-01)

- Repository `Soro-merge/proofgate`, branch `main`, tool version `3.0.0`; tag/release `v3.0.0` (2026-12-24) and hackathon tag `v1.0.0-hackathon` unchanged.
- `cargo test --workspace`: **238 passed, 0 failed** (guard 154; contracts 84). `cargo fmt --check` and `cargo clippy --workspace --all-targets -- -D warnings` clean; doc links 372 checked / 0 broken; schemas 8 files / 4 schemas / 0 errors.
- Scanner: 10 source-level upgrade-hazard rules, partial `syn` AST extraction, policy gate with SARIF 2.1.0 and Markdown summaries, strict JSON schemas, static read-only dashboard (13 real bundles) at https://soro-merge.github.io/proofgate/.
- Corpus v5: 20 pinned pairs, 19 valid / 1 malformed (exit 2); **26 findings, 26 TP / 0 FP**; 0 control findings. Zero-finding audit (2026-01-01): 11/11 pairs reviewed ? **9 true negatives, 2 false negatives** (persisted-layout changes in `Kinlock-Org/kinlock-contracts` and `Stellar-Policy-Pay/contracts`).
- G5 hardened contracts deployed to Stellar **testnet** on 2026-12-31: `registry-hardened` `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM`; `guarded-v2` proof `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC`, active v3 `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK`; live quorum (2-of-3) + 60-ledger review delay + allowed upgrade proof; 56 contract tests. Frozen v1/v2 artifacts and `contracts/prebuilt/*` are unchanged.
- Final demo video: `demo-video.mp4` (96.81 s, 1920?1080, H.264+AAC) ? https://raw.githubusercontent.com/Soro-merge/proofgate/main/demo-video.mp4. Historical narrated clip: `docs/media/proofgate-demo-narrated.mp4`.
- DoraHacks Build 55387 video and links confirmed saved 2027-01-01; evidence in `docs/verification/dorahacks-submission.md`.

The text below records the submitted project content and supporting evidence. A fresh
**96.8-second narrated demo** recorded with the `demo-video` skill is at
[`demo-video.mp4`](../demo-video.mp4) (H.264 1920?1080 + AAC, free Windows SAPI voice);
it covers the scanner, verifier CLI, timelocked registry and the live public dashboard.
The earlier 92-second narrated clip is at `docs/media/proofgate-demo-narrated.mp4`.
---

## Repository

**URL:** https://github.com/Soro-merge/proofgate
**Tag:** [`v1.0.0-hackathon`](https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon)
**Network:** Stellar testnet
**License:** MIT (in repo)

---

## The opportunity (150 words)

Every Soroban team upgrades contracts with `admin.require_auth()` or a multisig+timelock. That still lets signers approve an **unverified** build — nothing independent checks the artifact. Proofgate puts the check on-chain: a registry that only counts attestations from an immutable allowlist (never the contract's own admin), a guarded contract that refuses `update_current_contract` until a 2-of-3 quorum exists AND a review delay has elapsed, and a CLI that anyone can run to recompute the scan and prove the receipt instead of trusting it.

---

## Solution (150 words)

Proofgate is three things:
1. **Registry contract** — 3 immutable attesters, self-attestation rejected, quorum = 2-of-3 distinct attesters, records the exact ledger the quorum formed.
2. **Guarded contract** — `upgrade()` calls registry `upgrade_allowed()`, enforces review delay (quorum ledger + N ledgers), only then calls `update_current_contract`.
3. **`guard` CLI** — scans baseline-vs-candidate source for 6 upgrade hazards, emits deterministic digest, builds attestation receipt, and `verify` recomputes everything from source+wasm so anyone can prove the on-chain claim.

The demo shows: vulnerable contract → 6 findings (blocked upgrade); remediated contract → 0 findings (allowed after quorum+delay); tampered receipt → MISMATCH; self-attestation/outsider → rejected. All on testnet with real tx hashes.

---

## How to Run

```bash
# Offline replay (no toolchain needed if bin/guard.exe exists)
bash scripts/demo.sh

# Live (publishes a real attestation)
bash scripts/demo.sh --live
```

Windows: `powershell -ExecutionPolicy Bypass -File scripts\demo.ps1 [-Live]`

---

## Contract IDs & Transaction Hashes (Testnet)

| Contract | ID |
| --- | --- |
| Registry | `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX` |
| Guarded v1→v2 | `CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F` |
| Candidate v2 wasm | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` |

| Event | Tx Hash | Explorer |
| --- | --- | --- |
| Registry deploy | `978232c4903457d5555321e86867bf6ce6ff9d815e21e2b12138e26f0e8b112a` | [link](https://stellar.expert/explorer/testnet/tx/978232c4903457d5555321e86867bf6ce6ff9d815e21e2b12138e26f0e8b112a) |
| Guarded deploy | `c86bf8c3cbdeb210be0f38a35654dc58919e85cb29e935b7881d6dadc314466a` | [link](https://stellar.expert/explorer/testnet/tx/c86bf8c3cbdeb210be0f38a35654dc58919e85cb29e935b7881d6dadc314466a) |
| Candidate upload | `404dfa341b616c30551d54b13a22a9b42887917045d8a861fe91282279d7e083` | [link](https://stellar.expert/explorer/testnet/tx/404dfa341b616c30551d54b13a22a9b42887917045d8a861fe91282279d7e083) |
| Attestation 1 | `4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2` | [link](https://stellar.expert/explorer/testnet/tx/4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2) |
| Attestation 2 | `2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f` | [link](https://stellar.expert/explorer/testnet/tx/2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f) |
| Attestation 3 (CLI) | `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e` | [link](https://stellar.expert/explorer/testnet/tx/1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e) |
| Successful upgrade | `cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978` | [link](https://stellar.expert/explorer/testnet/tx/cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978) |

**Blocked/forged paths (no tx by design):**
- Unattested upgrade → simulation error `UnreachableCodeReached` (run `bash scripts/reproduce-blocked-upgrade.sh`)
- Self-attestation (admin) → rejected
- Non-allowlisted attester → rejected

---

## Supporting Links

- Repository: https://github.com/Soro-merge/proofgate
- Documentation: https://github.com/Soro-merge/proofgate/tree/main/docs
- CONTRIBUTING: https://github.com/Soro-merge/proofgate/blob/main/CONTRIBUTING.md
- Demo clip rendered from the real clean-clone terminal log:
  [`docs/media/proofgate-demo.mp4`](https://github.com/Soro-merge/proofgate/blob/main/docs/media/proofgate-demo.mp4)
  (and `proofgate-demo.gif`); this is a real-output clip, not a narrated screen recording.
- Final demo video: [`demo-video.mp4`](https://raw.githubusercontent.com/Soro-merge/proofgate/main/demo-video.mp4) (96.81 s, 1920?1080, H.264+AAC); historical narrated clip `docs/media/proofgate-demo-narrated.mp4`
- Feature guide: https://github.com/Soro-merge/proofgate/blob/main/docs/FEATURE-GUIDE.md
- Guided tour: https://github.com/Soro-merge/proofgate/blob/main/docs/tour/onboarding.md

---

## Reused vs New Work

- **Reused:** Soroban SDK 29, standard crates (clap, serde, sha2, anyhow, hex), architecture inspired by earlier static-analysis work (`soroban-mergeguard`).
- **New (in-window):** Registry contract, Guarded contract, Candidate v2, `guard` CLI (scan/attest/verify), fixtures, demo scripts, GitHub Action, report page, docs, CI/release workflows.
- **Initial product commit:** `7b23de9`. No pre-existing product repository was imported, so there is
  no `foundation-baseline` tag. All product code was written inside the hackathon window.

---

## Production readiness

- Testnet only; no mainnet deployment.
- No third-party security audit and zero external adoption (no pilots, stars or forks).
- Scanner is source-level with 10 rules and partial `syn` AST extraction; no path-sensitive `require_auth`, no per-file parse recovery, no storage-layout recovery from wasm. The 11 zero-finding v5 pairs were audited (9 true negatives, 2 false negatives: `Kinlock-Org/kinlock-contracts`, `Stellar-Policy-Pay/contracts`); both false negatives remain unfixed.
- Frozen v1/v2 contracts in the `v3.0.0` release keep known gaps; the G5 hardened contracts (`registry-hardened`, `guarded-v2`) fix admin binding, separate guardian rotation authority, passing-receipt caps, receipt getters/events, minimum delay and per-key persistent receipts, and are deployed to Stellar testnet only (2026-12-31) ? not in the `v3.0.0` release and not audited.
- Live chain broadcasts need Stellar CLI; offline replay is the default. Prebuilt binaries come from CI release jobs. No hosted write service or ZK proofs; the dashboard is static and read-only.
- Demo media is a real-output clip and a TTS-narrated real-output slide video; no human-voiced screen recording is claimed.

## Demo Video Script (90 seconds)

1. **0-5s** — Title card: "Proofgate: Soroban upgrades that can't ship without proof"
2. **5-15s** — `bash scripts/demo.sh` starts; vulnerable pair scanned → 6 findings (rule id, file:line)
3. **15-25s** — Remediated pair scanned → 0 findings, `verdict=pass`
4. **25-40s** — Attestation receipt built (offline); `guard verify` → all MATCH
5. **40-50s** — Tampered receipt → MISMATCH report_digest
4. **50-60s** — On-chain: guarded contract version is 2; registry passing_count=3
5. **60-70s** — Blocked upgrade reproduction → refused in simulation
6. **70-80s** — Explorer links: registry, guarded, 3 attestations, allowed upgrade
7. **80-90s** — Final frame: GitHub repo, "Soroban upgrades that can't ship without proof"

---

## Eligibility Confirmation

- [x] Public repo with full source: https://github.com/Soro-merge/proofgate
- [x] Runs on Stellar testnet with contract IDs: registry `CBEQFVNL5...`, guarded `CDUQ4WEW...`
- [x] Transaction hashes provided for all on-chain events
- [x] README "How to run" with one command: `bash scripts/demo.sh`
- [ ] Optional narrated demo video recorded (90 sec); real-output MP4/GIF is linked above
- [x] Tag `v1.0.0-hackathon` pushed and release published: https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon
- [x] Submitted on 2026-12-18 and under review: https://dorahacks.io/build/55387

---

## Submission Time

Target: **2026-12-28 12:00 UTC** (32-hour buffer before hard deadline 2026-12-29 20:00 UTC)

---

## Contact

Builder: Independent builder (DoraHacks account `eleven-smg`)
Email: [via DoraHacks account]
Telegram: [provided privately to the organizers through DoraHacks]

---

## v3.0.0 addendum (2026-12-25) — ready for the DoraHacks listing update

The 2026-12-18 submission above is preserved as the historical record. The
repository has since shipped **v3.0.0** (2026-12-24); the owner can paste this
addendum into Build 55387 (the agent cannot edit the DoraHacks page).

- **Release:** `v3.0.0` — https://github.com/Soro-merge/proofgate/releases/tag/v3.0.0
  (12 assets: guard CLI for Linux/Windows/macOS x86_64 + macOS arm64 with
  SHA-256 files, 3 prebuilt wasms, `SHA256SUMS.txt`; `releases/latest` = `v3.0.0`).
- **Version:** `guard 3.0.0`; `cargo test -p guard` 70 passed, 0 failed at the
  `v3.0.0` tag (88 guard tests after the post-release P4 CLI tests; workspace
  `cargo test --workspace` 114 passed); `cargo fmt` / `cargo clippy -D warnings`
  clean.
- **Scanner v3 (10 rules):** transitive authorisation resolved through helper
  calls across the project; reachability-aware `upgrade-unprotected`;
  test-only code excluded (`#[cfg(test)]`, `tests/`, `tests.rs`/`test.rs`);
  new `entrypoint-type-changed` (medium) catches same-arity ABI changes.
  New fixtures: `fixtures/auth-helper` (0 findings) and `fixtures/type-break`
  (2 medium).
- **Policy gate v3:** `guard policy` runs a starter config (`guard policy init`),
  accepts an optional `$schema`, and emits deterministic policy SARIF 2.1.0
  (`--format sarif` / `--sarif-out`, 20-rule catalogue, waived findings as
  suppressions, wasm changes as results) plus a Markdown step summary
  (`--format markdown` / `--summary-out`) for CI job summaries.
- **CI-native composite action:** `Soro-merge/proofgate/.github/actions/proofgate@v3.0.0` now exposes
  `policy-sarif-path` and `policy-summary-path`, uploads the policy SARIF and
  summary in the artifact and appends the summary to `$GITHUB_STEP_SUMMARY`.
- **Published JSON Schemas:** four strict Draft 2020-12 schemas
  (`policy`, `report`, `policy-report`, `receipt`) at
  https://soro-merge.github.io/proofgate/schemas/ with a validator script
  (`scripts/validate-schemas.py`).
- **Read-only dashboard v3:** https://soro-merge.github.io/proofgate/ — manifest
  `proofgate-dashboard/3`, 13 real bundles (scans with SARIF, policy strict /
  waiver / pass / type-break evaluations, offline attestation + verification,
  rejected tampered receipt, three wasm interface diffs, policy SARIF/summary
  artifacts), search/filter/sort/copy, 10-rule reference, guided HTML tour
  (`docs/tour/dashboard-onboarding.html`) and CLI tour (`docs/tour/onboarding.md`).
- **Verification evidence:** `docs/verification/v3-project-policy.md` records
  every local run digest and the GitHub runs: `ci` 51632363857 (success),
  `Proofgate Demo` 51632363801 attempt 2 (all 8 jobs success, including the
  job that downloads the published v3.0.0 Linux binary), Pages 51632363924
  (success), `release` 51633569544 (success, 12 assets). Final docs commit
  `3d1e15c`: `ci` 51640935547 success, Demo 51640935512 success.
- **Post-release corpus scan (G4, 2026-12-27):** `docs/field-reports/real-scans-v3.md`
  covers 20 pinned public Soroban repository pairs (18 scanned, 2 exit-2 parse
  failures recorded as failures): 242 findings, 21 TP / 221 FP (91.3% FP;
  strict-location and loose alternatives disclosed in the report); raw per-repo
  output committed in `docs/field-reports/real-scans-v3-results.json`.
- **What did not change:** the `v1.0.0-hackathon` tag and release, v1 spike
  contracts, `deployments/testnet.json`, `docs/evidence/testnet.md`, the
  historical field reports and recorded demo media (`docs/media/proofgate-demo*`,
  `frames/*`) are untouched, as are `contracts/prebuilt/*` and the v2
  verification record.
- **Known limits (honest):** external adoption is still 0 (stars/forks/watchers),
  the macOS binaries are built and published by CI runners but were not executed
  on a local macOS machine, and the on-chain attestation remains a testnet
  offline receipt (nothing is broadcast by the dashboard).

---

## Addendum — scanner precision wave (repo side) (2026-12-29)

The 2026-12-18 submission text and the v3.0.0 addendum above are preserved as
the historical record; the DoraHacks Build 55387 page text itself is managed by
the owner account and **must be pasted in by the owner** — the agent cannot
edit the page. This addendum records the 2026-12-29 scanner-precision wave:
the pragmatic G13 subset (`4903ee7`) and its next wave (`55635d6`) are
**implemented and tested** on `main` (unreleased; `guard 3.0.0`, the `v3.0.0`
release assets, prebuilt wasms and all frozen v1/v2/v3/v4 evidence files are
byte-identical), while the full `syn` AST pass, registry hardening and the
external items remain **PLANNED**.

- **Scanner precision wave (G13 subset + next wave shipped → G3 staged):**
  shipped in `crates/guard/src/scan.rs` with regression tests and 11
  deterministic property tests (`crates/guard/tests/parser_props.rs`):
  literal-aware sanitise (char/byte/raw literals and lifetimes — fixes the
  `b'{'` exit-2 class and preserves line numbers), unchanged-file scoping via
  sha256 content hashes (kills the 156 control-reproducible false positives),
  impl-block-aware function pairing (`Type` / `Trait:Type`), crate-scoped
  move/rename resolution with a whole-tree fallback for crate renames, and
  `#[contractimpl]` entrypoint gating (inherent `pub fn` or trait-impl methods
  without `pub`; free helpers ignored when any `#[contractimpl]` block is
  present; legacy `pub fn` rule when none is present), plus `fuzz`/`benches`
  exclusion. The vulnerable-fixture digest is unchanged (byte-identical
  findings). **Corpus v5 rerun:** 26 findings, **26 TP / 0 FP** on the 20-pair
  corpus (was 95 findings, 21 TP / 74 FP in v4; 0 control findings).
  Still PLANNED: per-file parse recovery, `pub use`/module-path resolution,
  path-sensitive `require_auth` and the `parse_warnings` schema/version step
  behind a `syn` AST pass — details, phase plan and limitations:
  [docs/design/v4-ast-analysis.md](design/v4-ast-analysis.md); baseline
  evidence: [docs/field-reports/real-scans-v3.md](field-reports/real-scans-v3.md);
  rerun evidence: [docs/field-reports/real-scans-v4.md](field-reports/real-scans-v4.md)
  and [docs/field-reports/real-scans-v5.md](field-reports/real-scans-v5.md)
  (added with the reruns; v3/v4 files stay frozen).
- **Registry hardening (G5):** design for a hardened registry v3 — bind the
  stored admin instead of caller-supplied `admin_id`, cap/replacement
  separation so failed attestations stop consuming receipt slots, a distinct
  guardian rotation authority separate from the 2-of-3 attester quorum,
  receipt getters and events, plus a matching guarded contract with a minimum
  delay; includes a frozen-caller compatibility matrix and a testnet-only
  redeploy plan. Details:
  [docs/design/v5-registry-hardening.md](design/v5-registry-hardening.md).
- **Receipt storage growth:** the companion research note on per-key
  persistent receipts, entry-size and rent measurement is shipped at
  [docs/research/registry-storage-growth.md](research/registry-storage-growth.md)
  (rent figures are characterized, not verified on-chain).
