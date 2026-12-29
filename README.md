# Proofgate

**Proofgate verifies Soroban upgrades before they ship.** It scans a baseline-vs-candidate contract pair for upgrade hazards, records a 2-of-3 attester quorum on-chain, enforces a review delay, and lets anyone recompute the proof from source and wasm — so a contract cannot upgrade on an unverified build.

**▶ Live demo (read-only dashboard): https://soro-merge.github.io/proofgate/**  
**🎬 Demo video: [demo-video.mp4](demo-video.mp4)** · **📄 Proof pack: [docs/judging-evidence.md](docs/judging-evidence.md)** · **⛓ Testnet: [deployments/testnet.json](deployments/testnet.json)**

### 10-second quickstart

```bash
git clone https://github.com/Soro-merge/proofgate && cd proofgate
bash scripts/demo.sh
```

No Rust toolchain is needed if a prebuilt `guard` binary is in `bin/`; otherwise the script uses `cargo run -p guard`. The demo scans the vulnerable pair (6 findings), scans the remediated pair (0 findings), produces an attestation receipt, recomputes every field, and rejects a tampered receipt. To see the on-chain gate, run `bash scripts/demo.sh --live` with a testnet identity.

*Soroban upgrades that can't ship without proof.* (Working title during development: Upgrade Guard.)

**New product, new repository — not a fork, plugin or upgrade of any existing tool.** The on-chain
policy gate and the `guard` CLI were written from scratch inside the hackathon window.

Today, a careful Soroban team upgrades a live contract with `admin.require_auth()` or a multisig plus a
timelock. That still lets signers approve an **unverified** build: nothing independent checks the artifact.
Upgrade Guard puts the check on-chain:

- the registry only counts attestations from an **immutable allowlist**, and **never from the contract's own admin**;
- `upgrade()` calls `update_current_contract` **only after** the quorum exists *and* the review delay has elapsed;
- `guard verify` **recomputes** the report digest and wasm hash from source, so a stranger can prove the receipt
  instead of trusting it.

## What's new in 3.0.0 (2026-12-24)

- **Scanner v3** — project-aware analysis on top of the nine v2 rules: 10 rules
  total. Transitive authorisation resolution through helper calls across the
  whole source tree, reachability-aware `upgrade-unprotected`, test-only code
  exclusion (`#[cfg(test)]` items, `tests/` dirs, `tests.rs`/`test.rs`), and
  the new `entrypoint-type-changed` rule for same-arity type changes
  (e.g. `pay(Env, Address, i128)` → `pay(Env, Address, u64)`).
- **Policy reporting v3** — `guard policy check --format text|json|sarif|
  markdown` with `--sarif-out` (deterministic policy SARIF 2.1.0: 20-rule
  catalogue, waived findings as SARIF suppressions, wasm changes as results)
  and `--summary-out` (Markdown step summary for `$GITHUB_STEP_SUMMARY`);
  `guard policy init` writes a valid starter config; configs accept an
  optional `$schema` field.
- **Published JSON Schemas** — `schemas/{policy,report,policy-report,
  receipt}.schema.json` (JSON Schema 2020-12, strict) plus
  `scripts/validate-schemas.py` for CI/editor validation.
- **Composite action v3** — new `policy-sarif-path` / `policy-summary-path`
  outputs; the policy artifact now includes `policy-report.sarif` and
  `policy-summary.md`; the summary is appended to `$GITHUB_STEP_SUMMARY`.
- **Dashboard v3** — 13 real bundles (10 existing + auth-helper scan,
  type-break scan, type-break policy), policy bundles carry the SARIF and
  Markdown artifacts, `schemas/` published alongside the data.
- Contracts, prebuilt wasms, the `v1.0.0-hackathon` tag and all historical
  evidence are **unchanged**. Report digests bind `tool_version`, so v2
  receipts verify with a v2 binary, not v3 — intended. v3 verification (tests,
  CI, `Proofgate Demo`, release `v3.0.0`, Pages deploy and live checks) is
  recorded in [`docs/verification/v3-project-policy.md`](docs/verification/v3-project-policy.md).

Previous release: [2.0.0](#whats-new-in-2000) (policy-as-code, scan SARIF,
composite action v2, dashboard v2). Full history: [`CHANGELOG.md`](CHANGELOG.md)
· design contracts: [`docs/design/v3-project-policy.md`](docs/design/v3-project-policy.md),
[`docs/design/v2-policy-gate.md`](docs/design/v2-policy-gate.md).

## Run the demo (one command)

```bash
bash scripts/demo.sh
```

Windows PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
```

The demo needs **no Rust toolchain** when a prebuilt `guard` binary is in `bin/`: download the asset for
your OS from the [`v3.0.0` release](https://github.com/Soro-merge/proofgate/releases/latest)
([`v3.0.0` tag page](https://github.com/Soro-merge/proofgate/releases/tag/v3.0.0)),
put it in `bin/` (`guard` on Linux/macOS, `guard.exe` on Windows), and run the demo command. It must
print `guard 3.0.0` (`guard --version`); the demo scripts abort with a clear message if an older
binary (for example the archived `v1.0.0-hackathon` `guard 0.1.0`) is placed in `bin/`. Each asset has
a `.sha256` checksum file next to it on the release page. Without a binary, a clean clone falls back to
`cargo run -p guard`, which **does require Rust**. A historical clip rendered from the actual
v1 clean-clone terminal log
is at [`docs/media/proofgate-demo.mp4`](docs/media/proofgate-demo.mp4) and
[`docs/media/proofgate-demo.gif`](docs/media/proofgate-demo.gif). An optional
**92-second narrated demo** built from real recorded outputs (synthetic TTS narration, slides
re-rendered from captured CLI stdout plus the real dashboard screenshots — not a live screen
capture) is at
[`docs/media/proofgate-demo-narrated.mp4`](docs/media/proofgate-demo-narrated.mp4); the script and
honest production notes are in
[`docs/media/proofgate-demo-narration.md`](docs/media/proofgate-demo-narration.md). The demo prints:

1. the vulnerable contract pair failing with six named findings (rule id, file:line, why);
2. the remediated pair passing;
3. an attestation receipt binding the wasm hash, report digest, tool version and verdict;
4. `VERIFIED: every field in the receipt recomputes from the current source and wasm`;
5. a **tampered receipt being rejected** (`MISMATCH report_digest`);
6. the live testnet contract IDs and transaction links below.

Default mode is **OFFLINE REPLAY**: analysis and verification run locally while the on-chain IDs are the recorded
testnet deployment, and the script says so. To also publish a fresh attestation from your machine:

```bash
bash scripts/demo.sh --live     # needs the Stellar CLI + a testnet identity
```

## Live on testnet (not a mock)

| Thing | Value |
| --- | --- |
| Registry | `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX` |
| Guarded contract | `CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F` |
| Attested candidate wasm hash | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` |
| Attestation txs | [`4bf9df74…`](https://stellar.expert/explorer/testnet/tx/4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2), [`2c9b6d2e…`](https://stellar.expert/explorer/testnet/tx/2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f), [`1a0133b1…`](https://stellar.expert/explorer/testnet/tx/1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e) |
| Successful guarded upgrade | [`cf4de250…`](https://stellar.expert/explorer/testnet/tx/cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978) |

**Unattested upgrade → refused.** No transaction exists because simulation rejects it; reproduce with
`bash scripts/reproduce-blocked-upgrade.sh`. Self-attestation by the admin and attestations from
non-allowlisted keys are refused the same way. Full evidence: [`docs/evidence/testnet.md`](docs/evidence/testnet.md).

## Policy as code (v2, extended in v3)

One reviewed JSON file per repository sets the gate. `examples/policy/strict.json`:

```json
{
  "$schema": "https://soro-merge.github.io/proofgate/schemas/policy.schema.json",
  "schema_version": "proofgate-policy/1",
  "fail_on": "medium",
  "wasm": { "fail_on": "high" }
}
```

```bash
guard policy init                                # write a valid starter config
guard policy check --config proofgate.json --baseline <dir> --candidate <dir> \
  [--baseline-wasm <a.wasm> --candidate-wasm <b.wasm>] \
  [--format text|json|sarif|markdown] [--out policy-report.json] \
  [--sarif-out policy-report.sarif] [--summary-out policy-summary.md] [--today YYYY-MM-DD]
```

Waivers (`examples/policy/waiver-demo.json`) suppress a named finding with a **mandatory reason**
and an optional `function`/`line`/`expires` date; expired waivers are reported, never silently
ignored. Per-rule `off`/severity overrides re-rank or disable rules. The JSON report carries a
deterministic `policy_digest` that excludes the evaluation date. v3 adds a policy SARIF 2.1.0
document (waived findings as SARIF suppressions, wasm changes as results) and a Markdown step
summary for `$GITHUB_STEP_SUMMARY`. Exit `0` pass / `1` fail / `2` usage, IO or config error.

## Read-only hosted dashboard

Static GitHub Pages site at https://soro-merge.github.io/proofgate/ rendering real `guard` bundles
generated at build time by `scripts/build-site.py`: scans (with SARIF), an offline attestation +
verification, a rejected tampered receipt, three wasm interface diffs, four policy evaluations and
the v3 scanner fixtures (**13 bundles**). The frontend adds search, kind filter, sort, a collapsible
10-rule reference, copy-command buttons and full policy detail views including the policy SARIF and
Markdown artifacts. It is static only — no wallet, no backend, no write endpoints, no transactions;
the attestation bundle is an offline receipt, not broadcast. The site is deployed by
`.github/workflows/pages.yml` from `main`; the live URL
(<https://soro-merge.github.io/proofgate/>) serves the v3 build (manifest
`proofgate-dashboard/3`, `tool_version 3.0.0`, 13 bundles; verified after Pages
run 51632363924). v1 evidence: [`docs/verification/e6-dashboard.md`](docs/verification/e6-dashboard.md).

## What the scanner checks (source-level, honest scope)

| Rule | Default severity | Catches |
| --- | --- | --- |
| `upgrade-unprotected` | high | `update_current_contract` reachable without any auth-enforcing function on the call path (v3: helper-aware + reachability) |
| `auth-removed` | high | an entry point that required auth in the baseline and no longer does (v3: helper-aware) |
| `auth-added` *(v2)* | medium | an entry point that did not require auth in the baseline and now does (v3: helper-aware) |
| `storage-key-drift` | high | `DataKey` variants removed, reordered or inserted mid-list |
| `storage-key-type-changed` *(v2)* | high | a `DataKey` variant present in both trees changed payload shape/type |
| `entrypoint-removed` | medium | a public entry point (or its file) deleted in the candidate |
| `entrypoint-visibility-changed` *(v2)* | medium | a public entry point that is no longer `pub` in the candidate |
| `entrypoint-signature-changed` | medium | same entry point, different parameter count |
| `enum-variant-drift` | medium | any other enum whose variants change incompatibly |
| `entrypoint-type-changed` *(v3)* | medium | same arity but a normalised parameter type or return type changed (e.g. `i128` → `u64`) |

**Deliberately compatible:** new entry points and enum variants *appended at the end* are not flagged;
test-only code (`#[cfg(test)]` items, `tests/`/`fuzz/`/`benches/` dirs, `tests.rs`/`test.rs`) is excluded from scanning, and with a baseline the scanner only diffs files whose sha256 content hash changed (identical files never produce findings).
Unreleased on `main` after `55635d6` (same `guard 3.0.0` string, not in the `v3.0.0` release assets): functions pair within their `impl` block (`Type` for inherent impls, `Trait:Type` for trait impls), entrypoint rules consider only `#[contractimpl]` methods when any `#[contractimpl]` block is present (inherent `pub fn` or trait-impl methods without `pub`), and move resolution is scoped to the owning crate with a whole-tree fallback for crate renames. See [`docs/field-reports/real-scans-v5.md`](docs/field-reports/real-scans-v5.md).
**Out of scope:** recovering storage layouts from compiled wasm (public interface extraction/diffing
is available via `guard wasm inspect`/`diff`; internal storage layout is not recoverable from wasm —
see `docs/research/wasm-storage-layout.md`), ZK proofs, a hosted write service or attestation backend (a **read-only** hosted dashboard now exists at https://soro-merge.github.io/proofgate/ — static page, no backend, no writes; see `docs/verification/e6-dashboard.md`), on-chain waiver enforcement and automatic SARIF upload to GitHub code scanning (the action produces `report.sarif`; the caller wires `github/codeql-action/upload-sarif`).

## Commands

```bash
guard scan    --baseline <dir> --candidate <dir> [--out report.json] [--format text|json|sarif] [--sarif-out report.sarif]
guard policy check --config <proofgate.json> --baseline <dir> --candidate <dir> \
              [--baseline-wasm <a> --candidate-wasm <b>] [--format text|json|sarif|markdown] \
              [--out policy-report.json] [--sarif-out policy-report.sarif] [--summary-out policy-summary.md] [--today YYYY-MM-DD]
guard policy init [--out proofgate.json] [--force]
guard attest  --candidate <dir> [--baseline <dir>] --wasm <file> --contract-id <C…> \
              --admin-id <G…> --attester <cli-alias> --registry <C…> [--broadcast]
guard verify  --receipt <file> --candidate <dir> [--baseline <dir>] --wasm <file>
guard wasm inspect <file.wasm> [--format text|json] [--out interface.json]
guard wasm diff    <baseline.wasm> <candidate.wasm> [--format text|json] [--out diff.json]
```

Exit codes: `0` pass/verified, `1` findings or mismatch, `2` usage, IO or parse/config error.
`--out` always writes the JSON report regardless of `--format`; unknown `--format` values exit `2`.

## Build and test

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo build --release -p guard                       # CLI (3.0.0; guard tests 107 unique / 141 executed:
                                                     #  78 unit + 18 CLI + 11 property; parser_props re-runs the
                                                     #  34 scan/report module unit tests via #[path] (45 cases);
                                                     #  workspace 135 unique / 169 executed)
cargo build --release -p registry -p registry-timelock -p guarded -p candidate --target wasm32v1-none
```

Windows note: this repo builds with the GNU host toolchain (`rustup override set
stable-x86_64-pc-windows-gnu`) plus MinGW GCC; `rust-toolchain.toml` pins `stable` and `wasm32v1-none`
for Linux/macOS/CI. Prebuilt contract wasms are committed under `contracts/prebuilt/`, so the demo never
compiles a contract.

## Releases

| Tag | Date | Contents |
| --- | --- | --- |
| `v1.0.0-hackathon` | 2026-12-18 | First release: contracts, `guard` CLI (scan/attest/verify), composite action, release workflow, testnet evidence, docs. 12 release assets with checksums. |
| `v1.1.0-hardening` | 2026-12-19 | E1 parser hardening (semicolon trait declarations, doc-comment fences), E2 macOS release smoke tests, hardening CI evidence. |
| `v2.0.0` | 2026-12-22 | The features listed in "What's new in 2.0.0" plus post-1.1 work that ships in this release: delay presets, timelocked attester rotation, `wasm inspect`/`diff`, dashboard v1→v2, narrated demo. Released 2026-12-22 with 12 assets (`latest`); verification recorded in [`docs/verification/v2-policy-gate.md`](docs/verification/v2-policy-gate.md). |
| `v3.0.0` | 2026-12-24 | Project-aware analysis and CI-native policy reporting: scanner v3 (helper auth, reachability, test exclusion, `entrypoint-type-changed`), policy SARIF + Markdown summary + `policy init`, published JSON Schemas, action v3 outputs, dashboard v3 with 13 bundles. Verification recorded in [`docs/verification/v3-project-policy.md`](docs/verification/v3-project-policy.md). |

## Repository layout

```
contracts/registry     on-chain attestation registry (2-of-3 quorum, immutable allowlist)
contracts/registry-timelock  v2 registry with timelocked attester rotation (testnet-proven)
contracts/guarded      reference guarded contract v1 (admin + quorum + delay gate)
contracts/candidate    v2 wasm used for the blocked/allowed upgrade pair
contracts/prebuilt     committed wasms so judges never compile contracts
crates/guard           the guard CLI (scan / policy check / attest / verify / wasm)
examples/policy        example policy configs (strict.json, waiver-demo.json)
fixtures/              vulnerable, remediated, auth-helper, type-break and malformed source pairs
schemas/               published JSON Schemas (policy, report, policy-report, receipt)
scripts/               demo.sh / demo.ps1 / reproduce-blocked-upgrade.* / build-site.py (dashboard generator, real guard outputs) / validate-schemas.py / check-doc-links.py / corpus-scan-v3.py
site/                  static read-only dashboard frontend
deployments/           recorded testnet deployment (IDs, tx hashes, presets)
ROADMAP.md             living roadmap and audit trail (shipped phases + judge-gap items G1-G13)
docs/evidence/         the verification guide and every transaction link
docs/verification/     v3 and v2 verification evidence, the document index (README.md), and historical v1 snapshots
docs/positioning.md    problem, competitive positioning, distribution and funding options (plans, honestly labelled)
docs/threat-model.md   assets, actors, trust assumptions, attester operations and key-compromise analysis
```

Docs: [Feature guide](docs/FEATURE-GUIDE.md) · [Roadmap](ROADMAP.md) · [Guided tour](docs/tour/onboarding.md) · [Read-only dashboard](https://soro-merge.github.io/proofgate/) · [Dashboard tour (HTML)](docs/tour/dashboard-onboarding.html) · [v3 design contract](docs/design/v3-project-policy.md) · [v2 design contract](docs/design/v2-policy-gate.md) · [Changelog](CHANGELOG.md) · [Verification index](docs/verification/README.md) · [v3 verification](docs/verification/v3-project-policy.md) · [v2 verification](docs/verification/v2-policy-gate.md) · [E6 verification](docs/verification/e6-dashboard.md) · [Testnet evidence](docs/evidence/testnet.md) · [Real scans v5](docs/field-reports/real-scans-v5.md) · [Real scans v4](docs/field-reports/real-scans-v4.md) · [Real scans v3](docs/field-reports/real-scans-v3.md) · [Real scans v1](docs/field-reports/real-scans.md) · [Positioning](docs/positioning.md) · [Threat model](docs/threat-model.md) · [DoraHacks submission](docs/verification/dorahacks-submission.md) · [Contributing](CONTRIBUTING.md) · [Extending](docs/EXTENDING.md)

All product code in this repository was written inside the Stellar Hacks: Full Orbit window
(2026-12-16 onward). The independent-check architecture is inspired by our earlier static-analysis
work, but no product code was imported; dependencies are the Soroban SDK and ordinary crates.io libraries.

License: [MIT](LICENSE).