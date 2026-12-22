# Proofgate

*Soroban upgrades that can't ship without proof.* (Working title during development: Upgrade Guard.)

**New product, new repository — not a fork, plugin or upgrade of any existing tool.** The on-chain
policy gate and the `guard` CLI were written from scratch inside the hackathon window.

**A Soroban contract that cannot be upgraded until the new wasm has a 2-of-3 attester quorum and an
enforced review delay — with receipts anyone can recompute for themselves.**

Today, a careful Soroban team upgrades a live contract with `admin.require_auth()` or a multisig plus a
timelock. That still lets signers approve an **unverified** build: nothing independent checks the artifact.
Upgrade Guard puts the check on-chain:

- the registry only counts attestations from an **immutable allowlist**, and **never from the contract's own admin**;
- `upgrade()` calls `update_current_contract` **only after** the quorum exists *and* the review delay has elapsed;
- `guard verify` **recomputes** the report digest and wasm hash from source, so a stranger can prove the receipt
  instead of trusting it.

## Run the demo (one command)

```bash
bash scripts/demo.sh
```

Windows PowerShell:

```powershell
powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
```

The demo needs **no Rust toolchain** when a prebuilt `guard` binary is in `bin/`: download the asset for
your OS from the [`v1.0.0-hackathon` release](https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon),
put it in `bin/` (`guard` on Linux/macOS, `guard.exe` on Windows), and run the demo command. Each asset has
a `.sha256` checksum file next to it on the release page. Without a binary, a clean clone falls back to
`cargo run -p guard`, which **does require Rust**. A clip rendered from the actual clean-clone terminal log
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

## Read-only hosted dashboard

Static GitHub Pages site at https://soro-merge.github.io/proofgate/ rendering 7 real `guard` bundles
generated at build time: scans, an offline attestation + verification, a rejected tampered receipt, and three
wasm interface diffs. It is static only — no wallet, no backend, no write endpoints, no transactions; the
attestation bundle is an offline receipt, not broadcast. It is built by `scripts/build-site.py` from the
committed fixtures/prebuilt wasms and deployed by `.github/workflows/pages.yml`. Evidence:
[`docs/verification/e6-dashboard.md`](docs/verification/e6-dashboard.md).

## What the scanner checks (source-level, honest scope)

| Rule | Severity | Catches |
| --- | --- | --- |
| `upgrade-unprotected` | high | `update_current_contract` with no `require_auth` in the function body |
| `auth-removed` | high | an entry point that required auth in the baseline and no longer does |
| `storage-key-drift` | high | `DataKey` variants removed, reordered or inserted mid-list |
| `entrypoint-removed` | medium | a public entry point deleted in the candidate |
| `entrypoint-signature-changed` | medium | same entry point, different parameter count |
| `enum-variant-drift` | medium | any other enum whose variants change incompatibly |

**Deliberately compatible:** new entry points and enum variants *appended at the end* are not flagged.
**Out of scope:** recovering storage layouts from compiled wasm (public interface extraction/diffing
is available via `guard wasm inspect`/`diff`; internal storage layout is not recoverable from wasm —
see `docs/research/wasm-storage-layout.md`), ZK proofs, a hosted write service or attestation backend (a **read-only** hosted dashboard now exists at https://soro-merge.github.io/proofgate/ — static page, no backend, no writes; see `docs/verification/e6-dashboard.md`).

## Commands

```bash
guard scan    --baseline <dir> --candidate <dir> [--out report.json] [--format text|json]
guard attest  --candidate <dir> [--baseline <dir>] --wasm <file> --contract-id <C…> \
              --admin-id <G…> --attester <cli-alias> --registry <C…> [--broadcast]
guard verify  --receipt <file> --candidate <dir> [--baseline <dir>] --wasm <file>
guard wasm inspect <file.wasm> [--format text|json] [--out interface.json]
guard wasm diff    <baseline.wasm> <candidate.wasm> [--format text|json] [--out diff.json]
```

Exit codes: `0` pass/verified, `1` findings or mismatch, `2` usage or IO error.

## Build and test

```bash
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo build --release -p guard                       # CLI
cargo build --release -p registry -p guarded -p candidate --target wasm32v1-none
```

Windows note: this repo builds with the GNU host toolchain (`rustup override set
stable-x86_64-pc-windows-gnu`) plus MinGW GCC; `rust-toolchain.toml` pins `stable` and `wasm32v1-none`
for Linux/macOS/CI. Prebuilt contract wasms are committed under `contracts/prebuilt/`, so the demo never
compiles a contract.

## Repository layout

```
contracts/registry     on-chain attestation registry (2-of-3 quorum, immutable allowlist)
contracts/guarded      reference guarded contract v1 (admin + quorum + delay gate)
contracts/candidate    v2 wasm used for the blocked/allowed upgrade pair
contracts/prebuilt     committed wasms so judges never compile contracts
crates/guard           the guard CLI (scan / attest / verify)
fixtures/              vulnerable, remediated and malformed source pairs
scripts/               demo.sh / demo.ps1 / reproduce-blocked-upgrade.* / build-site.py (dashboard generator, real guard outputs)
site/                  static read-only dashboard frontend
deployments/           recorded testnet deployment (IDs, tx hashes)
docs/evidence/         the verification guide and every transaction link
```

Docs: [Feature guide](docs/FEATURE-GUIDE.md) · [Guided tour](docs/tour/onboarding.md) · [Read-only dashboard](https://soro-merge.github.io/proofgate/) · [Dashboard tour (HTML)](docs/tour/dashboard-onboarding.html) · [E6 verification](docs/verification/e6-dashboard.md) · [Testnet evidence](docs/evidence/testnet.md) · [Real scans](docs/field-reports/real-scans.md) · [CI/release verification](docs/verification/ci-and-release.md) · [DoraHacks submission](docs/verification/dorahacks-submission.md) · [Contributing](CONTRIBUTING.md) · [Extending](docs/EXTENDING.md)

All product code in this repository was written inside the Stellar Hacks: Full Orbit window
(2026-12-16 onward). The independent-check architecture is inspired by our earlier static-analysis
work, but no product code was imported; dependencies are the Soroban SDK and ordinary crates.io libraries.

License: [MIT](LICENSE).
