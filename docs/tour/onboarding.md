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

## Step 7 — Inspect on-chain evidence (network read; no transaction)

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

## Step 8 — Optional: open the static report page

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
