# Proofgate — Feature Guide

Verified against the shipped code, the `v1.0.0-hackathon` release, live testnet
evidence and GitHub Actions runs on 2026-12-18. Post-v1 additions were verified
on 2026-12-22: E4 attester rotation, E5 wasm inspect/diff, the E6 read-only
dashboard and the E8 narrated demo (TTS over real outputs). If a feature is limited or not verified, it is marked here instead of
being implied.

## 1. On-chain policy contracts

| Feature | What it does | How to use it |
| --- | --- | --- |
| Attestation registry | Stores passing attestations per `(contract_id, wasm_hash, admin_id)`. Counts only distinct allowlisted attesters; 2-of-3 quorum required to pass. | Deployed on testnet at `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX`. Inspect with `stellar contract invoke --id CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX --source-account <identity> --network testnet -- passing_count --contract_id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F --wasm_hash 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51 --admin_id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5`. |
| Immutable allowlist | Registry v1 pins exactly three attester addresses at construction; no admin setter and no rotation. | Inspect `contracts/registry/src/lib.rs`; instantiate your own registry with three keys you choose. |
| Timelocked attester rotation (v2) | `contracts/registry-timelock`: only current attesters can rotate; 2-of-3 approvals + constructor timelock (`rotation_delay_ledgers`); new sets exclude the guarded contract's admin; a rotated-out key's old receipts stop counting toward quorum. Same gate interface as v1, so the guarded contract is unchanged. | Live testnet proof with rotation delay 30: propose→approve→(apply before delay refused)→apply accepted; evidence `docs/verification/e4-attester-rotation-proof.md`, record `deployments/testnet-rotation-proof.json`. Production value 17280 in `deployments/presets/production.json`. |
| Self-attestation rejected | `attest()` asserts `attester != admin_id`, so the contract's own admin cannot satisfy a quorum for itself. | Attempting attestation with the admin key fails in simulation (`UnreachableCodeReached`); see `docs/evidence/testnet.md`. |
| Non-allowlisted attester rejected | Only the three pinned keys can attest. | Attempting attestation with any other key fails in simulation. |
| Review delay enforced | Registry returns the ledger where the quorum formed; the guarded contract refuses `upgrade()` until `current_ledger >= quorum_ledger + delay`. | Spike deployment returns `1`. Production preset (`deployments/presets/production.json`) sets `17280` ledgers (~24h); a live testnet proof with `60` ledgers showed upgrade refused before, accepted after: `docs/verification/e3-testnet-delay-proof.md`, deployment `CALBINRGMOEVMCULS375X7UUD5MLYG44SPH5CWR7ZX7OVHJEW262QIQW` (`delay_ledgers()` = `60`, now version `2`). |
| Deployment presets | Constructor-input presets for new deployments (no code change needed to change the review window). | `deployments/presets/production.json` (mainnet configuration, not deployed) and `deployments/presets/README.md`; live testnet record `deployments/testnet-delay-proof.json`. |
| Guarded upgrade gate | `upgrade()` requires admin auth, asks the registry `upgrade_allowed()`, and only then calls `update_current_contract`. | Deployed on testnet at `CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F` (now version `2`). |
| Candidate v2 artifact | Second contract wasm used for the blocked/allowed upgrade demonstration; its hash is the attested artifact. | Wasm is committed at `contracts/prebuilt/candidate.wasm`; SHA-256 `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`. |

Limits: registry v1's allowlist stays immutable (rotation exists only in the v2
`registry-timelock` crate); the submitted spike deployment keeps its 1-ledger delay
(a production preset and live 60-ledger testnet proof exist — see section 1). Both are
documented, not hidden.

## 2. `guard` command-line tool

| Feature | What it does | How to use it |
| --- | --- | --- |
| `guard scan` | Diffs baseline vs candidate Soroban source and reports upgrade hazards. Optional `--baseline`: without it only candidate-only checks (unprotected upgrade) run; all diff rules are skipped. `--out <file>` also writes JSON; `--format text|json` selects stdout format (default `text`). | `guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate` → exit `1`, 6 findings. `guard scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate` → exit `0`, 0 findings. |
| Rule `upgrade-unprotected` (high) | Flags `update_current_contract` in a function with no `require_auth` in its body. | Shown in the vulnerable fixture at `src/lib.rs:24`. |
| Rule `auth-removed` (high) | Flags an entry point that required auth in the baseline and no longer does. | Shows `upgrade` and `pay` in the vulnerable fixture. |
| Rule `storage-key-drift` (high) | Flags `DataKey` enum variants removed, reordered or inserted mid-list. | Shows `[Admin, Registry, Delay]` → `[Registry, Admin, Delay]` in the vulnerable fixture. |
| Rule `entrypoint-removed` (medium) | Flags a public entry point deleted from the candidate. `__constructor` is ignored because constructors are not run during upgrades. | Shows `balance` removed in the vulnerable fixture. |
| Rule `entrypoint-signature-changed` (medium) | Flags an entry point whose parameter count changed. | Shows `pay` (3 → 2 params) in the fixture and OpenZeppelin `set_score` (3 → 4 params) in the real scan. |
| Rule `enum-variant-drift` (medium) | Flags non-`DataKey` enums whose variants change incompatibly. Appending variants at the end is allowed. | Covered by unit tests. |
| Deterministic report digest | Findings are sorted; paths/timestamps are excluded; the digest is stable across repeated runs. | `guard scan ... --format json`; compare `.report_digest` in two runs. |
| Exit codes | `0` pass/verified, `1` findings or mismatch, `2` usage/IO/parse error. | Script against them; CI demo asserts exit codes. |
| `guard attest` | Scans source, hashes the wasm, writes a receipt JSON (`wasm_hash`, `report_digest`, `verdict`, severity counts, `tool_version`, invocation command). Offline by default. | `guard attest --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm --contract-id <C...> --admin-id <G...> --attester <alias> --registry <C...> --out out/receipt.json`. |
| Live broadcast | `--broadcast` resolves the attester alias through the Stellar CLI (`stellar keys address`) and invokes `attest` on the registry. | Add `--broadcast`. Requires Stellar CLI on PATH and a configured identity. One real broadcast is recorded: tx `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e`. |
| `guard verify` | Recomputes scan digest, wasm SHA-256, verdict, severity counts and tool version from current source + wasm and compares every field to the receipt. Fails on any mismatch. | `guard verify --receipt out/receipt.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --wasm contracts/prebuilt/candidate.wasm` → `VERIFIED...`, exit `0`; tampered digest gives `MISMATCH report_digest`, exit `1`. |
| `guard wasm inspect` | Decodes the compiled wasm's `contractspecv0` (exported functions, public structs/unions/enums/error enums/events, docs) and `contractmetav0`/`contractenvmetav0` metadata. Also lists heuristic `storage_key_candidates` (names only, from pooled data-section literals — not a layout). `--out <file>` writes the JSON record; `--format json` prints it. | `guard wasm inspect fixtures/wasm-spec-probe/probe.wasm` → 5 functions, struct `Record`, union `Choice`, enum `Mode`, error enum `Fail`, event `Transfer`; `guard wasm inspect contracts/prebuilt/registry-timelock.wasm` → 11 functions + `RotationRequest`. |
| `guard wasm diff` | Compares the exported interface of two compiled wasms (doc strings and `__constructor` changes ignored). High (`fail`, exit `1`): `wasm-entrypoint-removed`, `wasm-entrypoint-signature-changed`, `wasm-type-removed`, `wasm-type-changed`, `wasm-event-removed`, `wasm-event-changed`. Low (compatible): added entry points/types/events, and `wasm-type-extended` (enum case appended at the end). | `guard wasm diff contracts/prebuilt/guarded.wasm contracts/prebuilt/candidate.wasm` → `verdict=pass | changes=0` (doc-only difference). `guard wasm diff contracts/prebuilt/registry.wasm contracts/prebuilt/registry-timelock.wasm` → `pass`, 7 low additions; reversing the pair → `fail`, 7 high removals. |
| Malformed input handling | Parser errors return `guard: error: ...`, exit `2`, no panic. Bad wasm input (non-wasm, truncated section, unknown spec discriminant, missing `contractspecv0`) is a controlled error too. | Reproduced in `docs/verification/sabotage-windows.md` and unit tests in `crates/guard/src/wasm.rs`. |

Limits: source scanning (`guard scan`) is source-level only; `guard wasm inspect`/`diff` cover the exported interface only. Storage layouts are **not** recovered from wasm: the internal storage-key enum is not in the spec, its discriminants and value types are erased, and data-section strings are pooled without boundaries (see `docs/research/wasm-storage-layout.md`).
Semicolon-terminated trait method declarations (e.g. `fn upgrade();` in a `trait`) are now
handled correctly. The OpenZeppelin `packages/contract-utils/src/upgradeable/mod.rs` file
(which contains both a trait declaration and doc-comment code fences) no longer triggers a
parse error with the E1 fix; the pinned directory scan now completes and reports one
true-positive high finding in OZ's own auth-less low-level `upgrade` helper (`storage.rs:54`).
See `docs/field-reports/real-scans.md` and `docs/verification/e1-e2-hardening.md` for the
verified before/after.

## 3. One-command demo

| Feature | What it does | How to use it |
| --- | --- | --- |
| Offline replay demo | Runs six stages locally: vulnerable scan (fail), remediated scan (pass), receipt, recompute verification, tampered-receipt rejection, testnet evidence printout. Uses `bin/guard` / `bin/guard.exe` if present, otherwise falls back to `cargo run -p guard` (requires Rust). | `bash scripts/demo.sh` or `powershell -ExecutionPolicy Bypass -File scripts/demo.ps1`. |
| Real-output clip | MP4 and GIF rendered from the actual Windows clean-clone terminal log (9 frames, not a narrated screen recording). | Open `docs/media/proofgate-demo.mp4` or `.gif`; regenerate with `python scripts/render-demo-media.py`. |
| Narrated demo (post-v1 E8) | 92.1 s MP4, H.264 1280×720 + AAC, built from real recorded outputs: nine slides re-rendered from captured `guard` stdout plus crops of the real dashboard screenshots, with synthetic Windows SAPI (Zira) narration. Every slide carries the footer `TTS narration · real recorded outputs · no mainnet`. Not a live screen capture and not a human voice; the silent clip above is unchanged. | Open `docs/media/proofgate-demo-narrated.mp4`; script, timings, exact commands and production notes in `docs/media/proofgate-demo-narration.md`. |
| Live demo mode | Runs the offline stages, then broadcasts a fresh attestation from the `guard-attester3` identity. | `bash scripts/demo.sh --live` (or `demo.ps1 -Live`). Requires Stellar CLI and that local identity; otherwise exits `2` with a clear message. |
| Blocked-upgrade reproducer | Calls guarded `upgrade` with an unattested wasm hash and confirms the simulation rejects it; read-only, nothing is submitted. | `bash scripts/reproduce-blocked-upgrade.sh` or `powershell -ExecutionPolicy Bypass -File scripts/reproduce-blocked-upgrade.ps1`. Requires Stellar CLI and a funded `guard-admin` testnet identity for the `--source-account` lookup; expected exit wrapper `0` with "RESULT: upgrade rejected as expected". |

## 4. GitHub composite action (`.github/actions/proofgate`)

| Feature | What it does | How to use it |
| --- | --- | --- |
| Scan with downloaded binary | If `binary` is empty, downloads `guard-linux-x86_64` and its `.sha256` from the `version` release (default `latest`), verifies the checksum with `sha256sum -c`, and runs the scan. Linux only for the download path. | `uses: Soro-merge/proofgate/.github/actions/proofgate@v1.0.0-hackathon` with `path` and `candidate-path`. |
| Scan with local binary | If `binary` is supplied, copies it to `./guard` and runs it; no download. | Set `binary: target/release/guard` (or another executable path). |
| Outputs | `verdict`, `report-path`, `report-digest`, `exit-code`, `receipt-path`. Always writes `report.json` and uploads it as an artifact named by `artifact-name` (default `proofgate-report`, 30-day retention) when a report exists. | Read `${{ steps.<id>.outputs.verdict }}` and `exit-code` in later steps. |
| Finding annotations | Emits GitHub workflow annotations: high → `::error`, medium → `::warning`, low → `::notice` with file and line. | Visible in the Actions run annotations panel (verified in `Proofgate Demo` #6). |
| Gate enforcement | After annotations and artifact upload, a failing verdict fails the action with an explicit error. | Use as a required CI step; it exits `1` on findings. |
| Optional attestation inputs | When `wasm`, `contract-id`, `admin-id`, `attester`, and `registry` are all provided, builds an offline receipt, exposes `receipt-path`, and uploads `<artifact-name>-receipt` (30-day retention). `network` defaults to `testnet`. | Provide all five inputs; `broadcast` is not performed by the action (offline receipt only). |
| Verified runs | Tested on Ubuntu in `Proofgate Demo`: pass path, fail path with `continue-on-error`, offline attestation with receipt binding, and no-binary download path. | See `docs/verification/ci-and-release.md`. |

Limits: the action shell steps use bash and `jq` (present on GitHub-hosted Ubuntu
runners); Windows/macOS runners are not supported by the action wrapper. The action
does not broadcast on-chain.

## 5. CI, release and verification workflow

| Feature | What it does | How to use it |
| --- | --- | --- |
| `ci` workflow | On push/PR: `cargo fmt --check`, `clippy -D warnings`, `cargo test --workspace`, installs pinned Stellar CLI 30.1.0 (prebuilt binary with SHA-256 check), builds all three contracts, builds CLI, runs `demo.sh` with prebuilt binary and again with the clean `cargo run` fallback. | `.github/workflows/ci.yml`; green run `50338149713` on `c7a1670`. |
| `Proofgate Demo` workflow | Expected-fail and expected-pass consumer checks plus four composite-action jobs (local pass, local fail, offline attestation, downloaded release binary). | `.github/workflows/proofgate-demo.yml`; green run `50338149747`. |
| `release` workflow | On `v*` tags: builds Linux x86_64, macOS Intel (`macos-15-intel`), macOS Apple Silicon (`macos-15`), Windows x86_64 CLI binaries plus checksum files, and packages prebuilt wasms + `SHA256SUMS.txt` onto the GitHub release. | Push a `v*` tag. `v1.0.0-hackathon` run `50338435526` succeeded. |
| Release assets | 12 downloadable assets on `v1.0.0-hackathon`: four CLI binaries, four `.sha256` files, three wasms, `SHA256SUMS.txt`. | https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon |
| Unit/integration tests | 21 tests total after E1: 16 CLI (`scan` rules, declarations/comments, digests, receipt/verify) + 2 guarded contract + 3 registry contract tests. | `cargo test --workspace`. |
| Static demo report page | Read-only page that fetches `report.json` and `receipt.json` from its own directory and renders verdict, findings table, digest, wasm hash, contract IDs and verification hint. No buttons, no posting, no backend. | `<repo>/docs/demo`: run `python -m http.server 8000` and open `http://localhost:8000/` (browsers block `fetch` from `file://`, so double-clicking shows the load-error message). |

## 5b. Read-only hosted dashboard (post-v1 E6)

| Feature | What it does | How to use it |
| --- | --- | --- |
| Dashboard URL | Static GitHub Pages site at https://soro-merge.github.io/proofgate/ (public repo, Pages build type workflow) rendering 7 real bundles. No backend, no write endpoints, no wallet, no transactions. | Open the URL in any browser; click a card or open a hash link such as `#/tampered-receipt`. |
| Bundles rendered | 7 bundles: vulnerable fixture scan (FAIL, exit 1, 6 findings: 4 high + 2 medium); remediated fixture scan (PASS, exit 0, 0 findings); offline attestation + independent verification of the remediated pair (exit 0/0, 7 `MATCH` lines + `VERIFIED`); tampered receipt with `report_digest` replaced by 64 zeros (rejected, exit 1, `MISMATCH report_digest`); wasm diff registry v1 -> registry-timelock v2 (PASS, 7 low changes); wasm diff guarded -> doc-only candidate (PASS, 0 changes, interfaces identical); wasm diff registry-timelock v2 -> registry v1 (FAIL, 7 high changes, exit 1). The attestation is offline (run without `--broadcast`) and the page says so. | Browse the 7 cards, or use hash links (`#/vulnerable-fixture`, `#/remediated-attestation`, `#/tampered-receipt`, `#/wasm-registry-downgrade`, …). |
| Generator `scripts/build-site.py` | Runs the real `guard` CLI against committed fixtures/prebuilt wasms and writes `public/data/manifest.json` + raw artifacts; asserts the expected exit code/verdict/finding counts for every bundle, so a wrong build fails. Deterministic (no timestamps) apart from the receipt's `tool_binary_hash`. `/public` is generated at build time and gitignored. Frontend is `site/index.html`, `site/style.css`, `site/app.js` (dependency-free). | `python scripts/build-site.py`; `ci.yml` also runs the generator as a check. |
| Deployment | `.github/workflows/pages.yml` deploys the generated site to GitHub Pages. | On commit `df1886e`: `ci` 50940903223 success, `Proofgate Dashboard` 50940903311 success, `Proofgate Demo` 50940903199 success. |
| Guided dashboard tour | `docs/tour/dashboard-onboarding.html` — self-contained single file (both real screenshots embedded, 8 numbered-callout steps over the exact controls, Back/Next buttons, ←/→ arrow keys, clickable step dots). Opens by double-click; no network requests, no side effects. Verified in headless Chromium (step 1 DOM, zero console errors) and with a scripted interaction harness (Next/Back clicks, arrow keys, last-dot jump: counters, titles, marker and callout counts all correct, zero console errors). | Double-click the file. |
| Verification evidence | `docs/verification/e6-dashboard.md`; screenshots `docs/media/dashboard-home.png` and `docs/media/dashboard-tampered.png`. Headless Chromium loaded the live URL for 6 routes (home, vulnerable-fixture, remediated-attestation, tampered-receipt, wasm-registry-downgrade, unknown id) and a local server run covered all 9 routes (home, all 7 bundles, not-found), all with expected content and zero console errors. After the browser tooling reconnected, the live site was also driven in the in-app browser: home data checked, Tampered receipt card activated (REJECTED, exit 1, `MISMATCH report_digest`), Back to the list, wasm-registry-downgrade card activated (FAIL, exit 1, HIGH `wasm-entrypoint-removed`), "← All reports" link back home; zero console errors. Honest limitation: the pointer click on the card ref failed (`DOM.getNodeForLocation`), so card/link activation was dispatched as an in-page `click()` on the anchor, not a pointer gesture. | Read the evidence doc. |

## 6. Evidence and documentation

| Feature | What it does | How to use it |
| --- | --- | --- |
| Live testnet evidence | Real contract IDs, deploy/attestation/upgrade tx hashes, blocked/forged simulation failures, re-run commands. | `docs/evidence/testnet.md`, `deployments/testnet.json`. |
| Real field scans | Verbatim outputs for SDF upgradeable example (PASS), OpenZeppelin lazy-v1 (PASS), OpenZeppelin lazy-v1→v2 (one real medium finding), and our vulnerable control (6 findings). | `docs/field-reports/real-scans.md`, `oz-lazy-v1-to-v2.json`. |
| Verification logs | Windows clean-clone demo, Git Bash demo, sabotage/malformed checks, CI/release evidence. | `docs/verification/`. |
| Contributor docs | Build/test rules, evidence rules and a worked example for adding a scanner rule. | `CONTRIBUTING.md`, `docs/EXTENDING.md`. |
| Judging evidence map | Maps every claim to a command/file/URL and marks partial items honestly. | `docs/judging-evidence.md`. |
| Submission draft | Pre-filled DoraHacks text with verified tag/repo links and unchecked items. | `docs/submission.md`. |
| Guided tour | Numbered click-by-click/command-by-command walkthrough with expected output. | `docs/tour/onboarding.md`. |

## 7. Defaults, limits and things that do not exist

- Defaults: scan format `text`; attest output `out/receipt.json`, network `testnet`;
  action artifact `proofgate-report` (plus `-receipt`), version `latest`.
- Disabled/conditional: composite attestation steps are skipped unless all five
  attestation inputs are supplied; `--live` demo exits early without Stellar CLI;
  macOS/Windows runners are not supported by the composite action.
- Not implemented: wasm storage-layout recovery (public interface extraction/diffing exists
  via `guard wasm inspect`/`diff`; internal storage layout is not recoverable from wasm —
  `docs/research/wasm-storage-layout.md`), ZK proofs, a hosted write service or
  attestation backend, GitHub Marketplace listing, on-chain broadcast from the GitHub Action,
  a mainnet deployment
  (the production delay/rotation presets are configuration only; the live delay and rotation
  proofs ran on testnet). Rotation authority equals quorum authority (2-of-3): v2 does not
  survive a two-key compromise — stated in the design doc, not hidden. A **read-only** hosted
  dashboard now exists at https://soro-merge.github.io/proofgate/ (static, no backend, no
  write endpoints, no transactions); a hosted write service or attestation backend remains
  not implemented.
- Not verified by execution on this machine: macOS binaries were built on native
  runner labels and their Mach-O CPU types were checked (`x86_64` vs `arm64`), but
  the binaries were not executed on macOS hardware here.
- Submitted: DoraHacks Build https://dorahacks.io/build/55387 is under review;
  submission verification is in `docs/verification/dorahacks-submission.md`.
- Recorded: an optional narrated 92.1-second demo (`docs/media/proofgate-demo-narrated.mp4`)
  built from real recorded outputs with synthetic TTS narration. It is **not** a live human-narrated
  screen recording; slides are re-rendered from captured CLI stdout and real dashboard crops, as
  stated in `docs/media/proofgate-demo-narration.md`. The original MP4/GIF real-output clip is unchanged.
