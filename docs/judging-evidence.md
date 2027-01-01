# Proofgate — Judging Evidence Map (v1.0.0-hackathon archive)

> **Status: historical v1 snapshot (2026-12-18).** This map was written for the
> `v1.0.0-hackathon` submission: it describes 6 rules, 17 tests and no policy
> gate. The repository has since shipped **v2.0.0** and **v3.0.0** (2026-12-24,
> `guard 3.0.0`, 10 rules, 114 workspace tests (18 new CLI integration tests
> added 2026-12-25), policy SARIF/Markdown summary,
> published JSON Schemas, 13-bundle dashboard). For the current evidence start
> at [`docs/FEATURE-GUIDE.md`](FEATURE-GUIDE.md),
> [`docs/verification/v3-project-policy.md`](verification/v3-project-policy.md),
> [`CHANGELOG.md`](../CHANGELOG.md) and
> [`docs/tour/onboarding.md`](tour/onboarding.md). See
> [`docs/verification/README.md`](verification/README.md) for which verification
> documents are current and which are frozen historical snapshots. The map
> below is kept unchanged as the v1 record.

This file maps every claimed score point to a verifiable command, file, or public URL.
Judges: clone the repo, run the commands, open the links. Anything not verifiable = not done.

Repo: https://github.com/Soro-merge/proofgate
Tag: [`v1.0.0-hackathon`](https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon)
Network: Stellar testnet

---

## Working Product — 30 pts

| Claim | Evidence |
| --- | --- |
| One-command demo runs | `bash scripts/demo.sh` (offline replay) or `powershell -File scripts/demo.ps1` |
| Demo works without Rust toolchain | **PARTIAL:** demo uses `bin/guard` when present, but `bin/` is gitignored, so a clean clone falls back to `cargo run -p guard` (requires Rust) until a release binary is downloaded |
| Third-party scans | `docs/field-reports/real-scans.md`: SDF upgradeable example PASS, OpenZeppelin lazy-v1 PASS, OpenZeppelin lazy-v1→lazy-v2 one medium finding (`set_score` signature break) |
| Vulnerable contract detected | `guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate` → exit 1, 6 findings |
| Remediated contract passes | `guard scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate` → exit 0, 0 findings |
| Deterministic report digest | `guard scan ... --format json` → `report_digest` stable across runs (golden test in `crates/guard/src/report.rs`) |
| Attestation receipt built | `guard attest ... --out out/receipt.json` → JSON with wasm_hash, report_digest, verdict, invoke command |
| Attestation broadcast works | Live demo: `guard attest --broadcast` → tx `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e` |
| Verification recomputes | `guard verify --receipt out/receipt.json --candidate fixtures/remediated/candidate --baseline fixtures/remediated/baseline --wasm contracts/prebuilt/candidate.wasm` → all MATCH |
| Tampered receipt rejected | `guard verify --receipt out/tampered.json ...` → MISMATCH report_digest, exit 1 |
| Unattested upgrade blocked | `bash scripts/reproduce-blocked-upgrade.sh` → simulation error `UnreachableCodeReached` |
| Self-attestation rejected | `guard attest` with admin as attester → `UnreachableCodeReached` |
| Non-allowlisted attester rejected | `guard attest` with outsider key → `UnreachableCodeReached` |
| CI green | `.github/workflows/ci.yml` runs fmt, clippy, tests, contract builds, offline demo |
| Unit tests pass | 21 tests after E1 (16 CLI + 5 contracts): `cargo test --workspace` |
| Clippy clean | `cargo clippy --workspace --all-targets -- -D warnings` |
| Fmt clean | `cargo fmt --all -- --check` |

---

## Innovation — 25 pts

| Claim | Evidence |
| --- | --- |
| On-chain enforcement, not just linting | Guarded contract `upgrade()` calls registry `upgrade_allowed()` before `update_current_contract` (see `contracts/guarded/src/lib.rs:57-85`) |
| 2-of-3 quorum with immutable allowlist | Registry `__constructor` pins 3 attesters; `attest()` checks allowlist; no admin writes (see `contracts/registry/src/lib.rs`) |
| Self-attestation rejected | Registry `attest()` asserts `attester != admin_id` (line 91) |
| Review delay enforced on-chain | `upgrade_allowed()` returns `quorum_ledger`; guarded contract checks `env.ledger().sequence() >= quorum_ledger + delay` (line 77-82) |
| Verification recomputes, not just reads | `guard verify` re-runs scan + wasm hash, compares every field (see `crates/guard/src/chain.rs:70-110`) |
| Not a Scout/OpenZeppelin reskin | Scout only warns in source; OZ provides mechanism only; Proofgate = runtime enforcement + deployed-vs-candidate diff + recomputable proof |
| Differentiator evidence | `scripts/reproduce-blocked-upgrade.sh` shows Proofgate's guarded upgrade refused in simulation without quorum; `docs/evidence/testnet.md` shows it succeeding only after 3 real attestations + delay. No separate benchmark script exists |

---

## Market Fit — 25 pts

| Claim | Evidence |
| --- | --- |
| Real upgrade workflow problem | Every Soroban team uses `admin.require_auth()` or multisig+timelock for upgrades; nothing independent verifies the artifact |
| Named user population | OpenZeppelin `Upgradeable` users, `stellar-contract-utils` users, Scout users — all upgrade manually today |
| Distribution via GitHub Action | `.github/actions/proofgate/action.yml` + demo workflow `.github/workflows/proofgate-demo.yml` with expected-fail/expected-pass |
| Published installables | `v1.0.0-hackathon` release run `50338435526` succeeded: all 4 CLI binaries + checksums + prebuilt wasms verified (`docs/verification/ci-and-release.md`); composite action tested with local and downloaded binaries; Marketplace listing not created (not required for this claim) |
| Field reports on real contracts | `docs/field-reports/real-scans.md`: SDF upgrade example (PASS), OpenZeppelin lazy-v1 (PASS), OpenZeppelin lazy-v1→v2 (1 real medium signature-break finding), plus vulnerable control with 6 findings |
| Adoption path | Team adds action to CI; guarded contract deployed once; every upgrade attempt goes through Proofgate |

---

## Code Quality — 20 pts

| Claim | Evidence |
| --- | --- |
| Small independent modules | `contracts/registry`, `contracts/guarded`, `crates/guard` (scan/attest/verify/report/chain) |
| Strict CI from commit 1 | `.github/workflows/ci.yml`: fmt, clippy -D warnings, tests, contract builds, demo |
| Negative + malformed tests | `fixtures/malformed/` (unclosed brace), scanner returns controlled error not panic |
| Determinism enforced | `report.rs` sorts findings, strips paths/timestamps, golden digest test |
| No secrets in CI/repo | Disposable testnet keys only; `.gitignore` excludes `*.pem`, `*.key`, `out/`, `bin/` |
| Honest scope | README "What it does not do" section; no ZK, no hosted service, no storage-from-wasm |
| `deny(missing_docs)` on the CLI crate | `#![deny(missing_docs)]` at `crates/guard/src/main.rs:1`; contracts documented |
| `EXTENDING.md` with worked example | `docs/EXTENDING.md` covers adding a rule, fixture and test |
| Production readiness in one line | README: "Out of scope: recovering storage layouts from wasm, ZK proofs, hosted service, web dashboard" |

---

## In-Window Work Verification

| Artifact | Evidence |
| --- | --- |
| Initial product commit | `7b23de9`; no product repository was imported, so there is no `foundation-baseline` tag |
| Compare link | https://github.com/Soro-merge/proofgate/compare/7b23de9...v1.0.0-hackathon (initial product commit to release tag) |
| Per-module commit log | `git log --since=2026-12-14 -- contracts/guarded/src/lib.rs` etc. |
| Contract deploy timestamps | `deployments/testnet.json` with UTC timestamps |
| Transaction hashes | All tx hashes in `docs/evidence/testnet.md` and `deployments/testnet.json` |

---

## Live Testnet Verification (Re-run Anytime)

```bash
# 1. Guarded contract version (should be 2)
stellar contract invoke --id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F --source-account <any> --network testnet -- version

# 2. Registry passing_count (should be 3)
stellar contract invoke --id CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX --source-account <any> --network testnet -- passing_count --contract_id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F --wasm_hash 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51 --admin_id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5

# 3. Reproduce blocked upgrade
bash scripts/reproduce-blocked-upgrade.sh
```

All transaction hashes and contract IDs in `docs/evidence/testnet.md` and `deployments/testnet.json`.

---

## Submission Checklist

- [x] Public repo with full source: https://github.com/Soro-merge/proofgate
- [x] Runs on Stellar testnet with contract IDs: registry `CBEQFVNL5...`, guarded `CDUQ4WEW...`
- [x] Transaction hashes for deploy, attestations, upgrade
- [x] README "How to run" with one command: `bash scripts/demo.sh`
- [ ] Live demo video recorded (90 sec, narrated screen capture)
- [x] Tag `v1.0.0-hackathon` pushed: https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon
- [ ] Submitted on DoraHacks before Dec 28 12:00 UTC