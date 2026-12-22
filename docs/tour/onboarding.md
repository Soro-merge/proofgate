# Proofgate Guided Tour

A side-effect-free walkthrough. Every command below was run against the shipped
repository/release; expected output is quoted from real runs on 2026-12-18 (with
the one live-network read marked as such). Nothing here posts a transaction in
the offline steps.

## Step 1 — Get the repository and a binary

```bash
git clone https://github.com/Soro-merge/proofgate.git
cd proofgate
```

Expected: clone completes on `main` (the release tag is `v1.0.0-hackathon`).

Either use Rust, or download a release binary:

```bash
# Option A: use the Linux release binary (no Rust needed)
mkdir -p bin
curl -fsSL https://github.com/Soro-merge/proofgate/releases/download/v1.0.0-hackathon/guard-linux-x86_64 -o bin/guard
curl -fsSL https://github.com/Soro-merge/proofgate/releases/download/v1.0.0-hackathon/guard-linux-x86_64.sha256 -o bin/guard.sha256
# the checksum file names `guard-linux-x86_64`; verify by renaming the download or comparing hashes manually
chmod +x bin/guard
./bin/guard --version
```

Expected: `guard 0.1.0`.

On Windows PowerShell, download `guard-windows-x86_64.exe` into `bin\guard.exe`
and verify it against `guard-windows-x86_64.exe.sha256` with
`Get-FileHash -Algorithm SHA256 bin\guard.exe`, then run
`.\bin\guard.exe --version` → `guard 0.1.0`.

## Step 2 — Run the one-command demo

```bash
bash scripts/demo.sh
```

(Windows PowerShell: `powershell -ExecutionPolicy Bypass -File scripts/demo.ps1`.)

Expected final lines:

```text
DEMO COMPLETE
OFFLINE REPLAY: scan/verify ran locally; on-chain IDs and tx hashes are the
recorded testnet deployment from 2026-12-16, not new transactions from this run.
```

Earlier in the same run you should see, in order:

- `1/6` vulnerable scan: `high=4 medium=2 low=0 | verdict=fail` and exit code `1`;
- `2/6` remediated scan: `high=0 medium=0 low=0 | verdict=pass` and exit code `0`;
- `3/6` receipt written to `out/receipt.json` with
  `wasm_hash: 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`;
- `4/6` all fields `MATCH` and
  `VERIFIED: every field in the receipt recomputes from the current source and wasm`;
- `5/6` `MISMATCH report_digest` and
  `MISMATCH: at least one receipt field does not recompute - do not trust this attestation`
  with exit code `1`;
- `6/6` registry/guarded contract IDs, attestation tx links, and the allowed
  upgrade tx link.

## Step 3 — Scan the vulnerable pair yourself

```bash
./bin/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate
echo "exit=$?"
```

Expected key lines (exit `1`):

```text
guard 0.1.0 | 1 file(s) | high=4 medium=2 low=0 | verdict=fail
  [upgrade-unprotected-1] ... upgrade ...
  [auth-removed-1] ... upgrade ...
  [auth-removed-2] ... pay ...
  [entrypoint-signature-changed-1] ... pay ...
  [entrypoint-removed-1] ... balance ...
  [storage-key-drift-1] ... DataKey ...
```

## Step 4 — Scan the remediated pair yourself

```bash
./bin/guard scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate
echo "exit=$?"
```

Expected:

```text
guard 0.1.0 | 1 file(s) | high=0 medium=0 low=0 | verdict=pass
report_digest: 1ae0057681788c2d2183ccd655b981802b9d05e146c50c69f204250a7457bf41
exit=0
```

## Step 5 — Build and verify a receipt, then tamper with it

```bash
./bin/guard attest \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm \
  --contract-id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --admin-id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 \
  --attester guard-attester3 \
  --registry CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX \
  --out out/receipt.json
```

Expected: `receipt written to out/receipt.json`, `wasm_hash: 69da5c...`, and
`(offline: not broadcast; re-run with --broadcast to publish)`.

```bash
./bin/guard verify \
  --receipt out/receipt.json \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm
```

Expected: seven `MATCH` lines (wasm_hash, report_digest, verdict, three severity
counts, tool_version) and the `VERIFIED:` line; exit `0`.

To see tamper detection, edit `out/receipt.json` so `report_digest` is 64 zeros
and re-run `verify` with the same arguments. Expected: `MISMATCH report_digest`
and `MISMATCH: at least one receipt field does not recompute - do not trust this
attestation`; exit `1`.

## Step 6 — Check malformed input fails cleanly

```bash
./bin/guard scan --baseline fixtures/remediated/baseline --candidate fixtures/malformed
echo "exit=$?"
```

Expected on stderr: `guard: error: parsing candidate/src/lib.rs: while reading
function 'upgrade': unclosed brace` (backticks around `upgrade` in the actual
message), and `exit=2`. No panic.

## Step 7 — Inspect and diff compiled wasms (E5, offline)

`guard wasm inspect` decodes a compiled wasm's exported interface
(`contractspecv0`) and build metadata. It does **not** recover storage layout:
the storage-key enum is not in the spec and data-section names are heuristic
candidates only (`docs/research/wasm-storage-layout.md`).

This subcommand was added after the `v1.1.0-hardening` tag, so existing release
binaries do not contain it. Build the current CLI from source first:
`cargo build --release -p guard` and use `./target/release/guard` in place of
`./bin/guard` below (the commands and outputs are the same).

```bash
./bin/guard wasm inspect fixtures/wasm-spec-probe/probe.wasm
```

Expected: `sha256=c6555c011324338a3bab44a8cd0cfe68e665683f24cff04af17103b091747bfb`,
5 functions (`check`, `choose`, `emit`, `mode`, `record`), struct `Record`,
union `Choice [None, Single(U32), Pair(Address,I128)]`, enum `Mode [Off=0, On=1]`,
error enum `Fail [Denied=7]`, event `Transfer`, and a
`storage_key_candidates (heuristic names only, not a layout):` line.

```bash
./bin/guard wasm diff contracts/prebuilt/registry.wasm contracts/prebuilt/registry-timelock.wasm
echo "exit=$?"
```

Expected: `verdict=pass | changes=7` (six low `wasm-entrypoint-added` plus
`wasm-type-added RotationRequest`), `exit=0`. Running the pair in reverse gives
`verdict=fail | changes=7` (six high `wasm-entrypoint-removed` plus
`wasm-type-removed RotationRequest`) and `exit=1`. Diffing
`contracts/prebuilt/guarded.wasm` against `contracts/prebuilt/candidate.wasm`
gives `verdict=pass | changes=0` because only a doc string differs.

## Step 8 — Inspect on-chain evidence (network read; no transaction)

1. Open any transaction link in `docs/evidence/testnet.md` (or the release
   `docs/demo` report page's links) on `stellar.expert` to see status `Successful`.
2. With Stellar CLI 30.1.0 and any funded testnet identity configured:

```bash
stellar contract invoke \
  --id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --source-account <your-testnet-identity> --network testnet -- version
```

Expected: `2` (the guarded contract was upgraded after quorum + delay).

3. To reproduce the blocked path without submitting a transaction:

```bash
bash scripts/reproduce-blocked-upgrade.sh
```

Expected wrapper result: `RESULT: upgrade rejected as expected` with simulation
error `UnreachableCodeReached`; no tx hash exists because simulation refused it.

## Step 9 — Open the read-only hosted dashboard (E6)

Open https://soro-merge.github.io/proofgate/ in any browser (static GitHub
Pages; no wallet, no posting, no backend, no write endpoints). It renders 7
real `guard` bundles generated at build time from the committed fixtures and
prebuilt wasms.

Click a card, or open a hash link such as
`https://soro-merge.github.io/proofgate/#/tampered-receipt`. Expected:

- the tampered-receipt bundle shows **REJECTED** / `MISMATCH report_digest`
  with exit `1` (its `report_digest` was replaced by 64 zeros);
- the wasm-registry-downgrade bundle (`#/wasm-registry-downgrade`) shows
  **FAIL** with 7 high changes and exit `1`;
- the attestation bundle is an offline receipt (generated without
  `--broadcast`; the page says so), verified with 7 `MATCH` lines and
  `VERIFIED`; no transaction is sent by any page.

Note: verification on 2026-12-22 first used headless Chromium (6 live routes
and 9 local routes, zero console errors), then — once the browser tooling
reconnected — the live site was driven in the in-app browser: the home data was
checked, the Tampered receipt card activated (REJECTED, exit 1, `MISMATCH
report_digest`), Back used to return to the list, the wasm-registry-downgrade
card activated (FAIL, exit 1, HIGH `wasm-entrypoint-removed`), and the
"← All reports" link used to return home, with zero console errors. Honest
limitation: the pointer click on the card ref failed, so card/link activation
was an in-page `click()` on the anchor, not a pointer gesture; see
`docs/verification/e6-dashboard.md`. The local static report page in Step 10
remains a separate offline artifact.

For a visual walkthrough with numbered callouts over the real screenshots, open
`docs/tour/dashboard-onboarding.html` (self-contained; double-click it, use
Back/Next or the ←/→ arrow keys).

## Step 10 — Optional: open the static report page

```bash
cd docs/demo
python -m http.server 8000
```

Open `http://localhost:8000/` in a browser. Expected: verdict `FAIL` with
`6 finding(s): high=4, medium=2, low=0`, the six finding rows, the real
`report_digest`, wasm SHA-256, contract IDs, CLI version and testnet tx links.
The page makes no network writes; it only reads `report.json` and `receipt.json`
from that folder. (Opening `index.html` directly by double-click fails because
browsers block local `fetch`; that is expected and shows a load-error hint.)
