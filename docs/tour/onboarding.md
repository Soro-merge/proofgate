# Proofgate Guided Tour (v2.0.0)

A side-effect-free walkthrough of the shipped `guard` 2.0.0 CLI, the policy gate,
the wasm interface tools, the local dashboard build and the composite action.

Every expected output below was **recorded on 2026-12-22 from real runs of the
built binary (`target/release/guard`, version 2.0.0) on Windows**. The commands
are cross-platform: on Linux/macOS use `./target/release/guard` instead of
`.\target\release\guard.exe` and `/` path separators instead of `\`. Nothing
here posts a transaction in the offline steps; the one network-read step is
marked as such.

Exit codes used throughout: `0` pass/verified, `1` findings or mismatch,
`2` usage, IO, parse or config error.

## Step 1 — Get the repository and a binary

```bash
git clone https://github.com/Soro-merge/proofgate.git
cd proofgate
cargo build --release -p guard
```

Expected: build completes; the binary is `target/release/guard` (Linux/macOS)
or `target\release\guard.exe` (Windows).

Notes:

- The `v2.0.0` release tag and its CI/release verification are recorded in
  `docs/verification/v2-policy-gate.md`; until that tag exists, build from
  source (or use `@main` of the composite action) to get 2.0.0.
- The older `v1.0.0-hackathon` / `v1.1.0-hardening` release binaries still work
  for the v1 features (`scan`, `attest`, `verify`) but do **not** contain
  `policy check`, SARIF output, `wasm inspect` or `wasm diff`.
- The on-chain contracts and the prebuilt wasms under `contracts/prebuilt/`
  are unchanged in v2; the demo never compiles a contract.

## Step 2 — Version

```bash
./target/release/guard --version
```

Expected (exit `0`):

```text
guard 2.0.0
```

## Step 3 — Scan the vulnerable pair

```bash
./target/release/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate
echo "exit=$?"   # PowerShell: $LASTEXITCODE
```

Expected key lines (exit `1`):

```text
guard 2.0.0 | 1 file(s) | high=4 medium=2 low=0 | verdict=fail
  [upgrade-unprotected-1] upgrade-unprotected src/lib.rs:24 upgrade - `upgrade` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract
  [auth-removed-1] auth-removed src/lib.rs:24 upgrade - `upgrade` required authorisation in the baseline and no longer does
  [auth-removed-2] auth-removed src/lib.rs:29 pay - `pay` required authorisation in the baseline and no longer does
  [entrypoint-signature-changed-1] entrypoint-signature-changed src/lib.rs:29 pay - `pay` takes 3 parameters in the baseline and 2 in the candidate
  [entrypoint-removed-1] entrypoint-removed src/lib.rs:39 balance - public entry point `balance` was removed; every existing caller breaks
  [storage-key-drift-1] storage-key-drift src/lib.rs:8  - enum `DataKey` changed from [Admin, Registry, Delay] to [Registry, Admin, Delay]; stored discriminants no longer line up
report_digest: d14d520d19f149fa9b8fc8511eb1d9416fec38feecf331bb200b37e5272894d2
exit=1
```

The same six findings the v1 scanner reported — v2 adds three more rules
(`auth-added`, `storage-key-type-changed`, `entrypoint-visibility-changed`)
that this fixture does not trigger. The digest differs from v1-era numbers
because the report binds `tool_version` (now `2.0.0`).

## Step 4 — Scan the remediated pair

```bash
./target/release/guard scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate
echo "exit=$?"
```

Expected (exit `0`):

```text
guard 2.0.0 | 1 file(s) | high=0 medium=0 low=0 | verdict=pass
report_digest: bc300c4e2289f82bbf7192c3468c99bb08d2cffd8d3b8f30fbbaeac7b531fec2
exit=0
```

## Step 5 — SARIF 2.1.0 output

```bash
./target/release/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --format sarif --sarif-out report.sarif
echo "exit=$?"
```

Expected: the full SARIF 2.1.0 JSON document is printed to stdout (exit `1`
because the scan verdict is `fail`), and the same document is written to
`report.sarif` with `sarif written to report.sarif` on stderr. Recorded facts
about that document:

- `"$schema": "https://json.schemastore.org/sarif-2.1.0.json"`, `"version": "2.1.0"`;
- driver: `"name": "Proofgate guard"`, `"version": "2.0.0"`,
  `"informationUri": "https://github.com/Soro-merge/proofgate"`;
- `rules`: exactly **9** rules in catalogue order (`upgrade-unprotected`,
  `auth-removed`, `auth-added`, `storage-key-drift`,
  `storage-key-type-changed`, `entrypoint-removed`,
  `entrypoint-visibility-changed`, `entrypoint-signature-changed`,
  `enum-variant-drift`), each with short/full descriptions, a `helpUri`,
  `defaultConfiguration.level` and `tags: ["security", "soroban-upgrade"]`;
- `results`: **6** results sorted by `(rule, file, line, id)`, each with
  `ruleId`, `ruleIndex` (index into the rules array), `level`
  (high→`error`, medium→`warning`, low→`note`), `message`, physical
  `locations` (`artifactLocation.uri` + `region.startLine`),
  `partialFingerprints["proofgateFindingId/v1"]` and
  `properties` (`findingId`, `severity`, `function` when present).

The output is deterministic: no timestamps, no absolute paths. An unknown
format is a usage error (exit `2`):

```bash
./target/release/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --format xml
```

Expected on stderr (exit `2`):

```text
guard: error: unknown --format `xml`: expected one of text, json, sarif
```

SARIF is **not** auto-uploaded to GitHub code scanning by the composite
action; the action produces `report.sarif` and the caller wires
`github/codeql-action/upload-sarif` (documented in `docs/FEATURE-GUIDE.md`).

## Step 6 — Policy gate: strict policy fails, then passes

`examples/policy/strict.json` sets `fail_on: "medium"` and `wasm.fail_on:
"high"`. Run it against the vulnerable pair:

```bash
./target/release/guard policy check --config examples/policy/strict.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-22
echo "exit=$?"
```

Expected (exit `1`):

```text
policy check proofgate-policy-report/1 | fail_on=medium wasm_fail_on=high | evaluated_on=2026-12-22
counts: high=4 medium=2 low=0 waived=0 ignored=0 wasm_high=0 wasm_medium=0 wasm_low=0
scan: verdict=fail report_digest=d14d520d19f149fa9b8fc8511eb1d9416fec38feecf331bb200b37e5272894d2 findings=6
wasm: not evaluated
findings:
  [auth-removed-1] auth-removed src/lib.rs:24 upgrade - `upgrade` required authorisation in the baseline and no longer does
  [auth-removed-2] auth-removed src/lib.rs:29 pay - `pay` required authorisation in the baseline and no longer does
  [entrypoint-removed-1] entrypoint-removed src/lib.rs:39 balance - public entry point `balance` was removed; every existing caller breaks
  [entrypoint-signature-changed-1] entrypoint-signature-changed src/lib.rs:29 pay - `pay` takes 3 parameters in the baseline and 2 in the candidate
  [storage-key-drift-1] storage-key-drift src/lib.rs:8  - enum `DataKey` changed from [Admin, Registry, Delay] to [Registry, Admin, Delay]; stored discriminants no longer line up
  [upgrade-unprotected-1] upgrade-unprotected src/lib.rs:24 upgrade - `upgrade` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract
failures:
  - 6 finding(s) at or above fail_on=medium
policy_digest: ef17f7e11cc5b62a5f4ff4771613dfc8cf9ca1865024130ba39f73cb137947d0
verdict: fail
exit=1
```

Now the remediated pair **with the optional wasm interface gate** (both wasm
paths must be given together):

```bash
./target/release/guard policy check --config examples/policy/strict.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --baseline-wasm contracts/prebuilt/guarded.wasm --candidate-wasm contracts/prebuilt/candidate.wasm --today 2026-12-22
echo "exit=$?"
```

Expected (exit `0`):

```text
policy check proofgate-policy-report/1 | fail_on=medium wasm_fail_on=high | evaluated_on=2026-12-22
counts: high=0 medium=0 low=0 waived=0 ignored=0 wasm_high=0 wasm_medium=0 wasm_low=0
scan: verdict=pass report_digest=bc300c4e2289f82bbf7192c3468c99bb08d2cffd8d3b8f30fbbaeac7b531fec2 findings=0
wasm: verdict=pass changes=0 baseline_sha256=368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78 candidate_sha256=69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51
findings: none
policy_digest: beb200d03ac4f8bedd14e457095b22c895cf908ca9769d68fbc01f42b59b6d00
verdict: pass
exit=0
```

`--format json` prints the `proofgate-policy-report/1` document instead of
text; `--out <file>` always writes that JSON regardless of `--format` (and
prints `policy report written to <file>` on stderr).

## Step 7 — Waivers: active, then expired

`examples/policy/waiver-demo.json` waives `upgrade-unprotected` in
`src/lib.rs` (function `upgrade`) with a mandatory reason until `2027-12-31`.
Evaluated on 2026-12-22 the waiver is **active**:

```bash
./target/release/guard policy check --config examples/policy/waiver-demo.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-22
echo "exit=$?"
```

Expected key lines (exit `1` — one hazard waived, five still fail):

```text
counts: high=3 medium=2 low=0 waived=1 ignored=0 wasm_high=0 wasm_medium=0 wasm_low=0
...
waived:
  [upgrade-unprotected-1] upgrade-unprotected src/lib.rs:24 upgrade (waiver #0; expires 2027-12-31; reason: Demo waiver: shows an explicit, auditable suppression; the other five hazards still fail the gate)
failures:
  - 5 finding(s) at or above fail_on=medium
policy_digest: b95752cd24194dba7e11372b4a5d6407a42371b83dd31efa549409ae68ac7bff
verdict: fail
exit=1
```

Re-run with `--today 2028-01-01` (after the expiry). The waiver is now
**expired**: the finding comes back and the waiver is listed:

```bash
./target/release/guard policy check --config examples/policy/waiver-demo.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2028-01-01
echo "exit=$?"
```

Expected key lines (exit `1`):

```text
counts: high=4 medium=2 low=0 waived=0 ignored=0 wasm_high=0 wasm_medium=0 wasm_low=0
...
expired_waiver: #0 upgrade-unprotected src/lib.rs (expired 2027-12-31)
failures:
  - 6 finding(s) at or above fail_on=medium
policy_digest: ef17f7e11cc5b62a5f4ff4771613dfc8cf9ca1865024130ba39f73cb137947d0
verdict: fail
exit=1
```

Note the digest equals the strict-policy digest from Step 6: `policy_digest`
covers the policy *outcome* (thresholds, effective findings, waived, ignored,
wasm, verdict) and deliberately excludes `evaluated_on`, so the same outcome
digests identically on any day. Expiring a waiver changes the outcome and
therefore the digest.

## Step 8 — Rule overrides (`rules` map)

A policy can turn a rule `off` or re-rank it. Write a small config (anywhere;
it must be **UTF-8 without BOM** — a BOM fails parsing with exit `2`):

```json
{
  "schema_version": "proofgate-policy/1",
  "fail_on": "medium",
  "rules": {
    "upgrade-unprotected": "off",
    "entrypoint-signature-changed": "high"
  }
}
```

```bash
./target/release/guard policy check --config override.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-22
echo "exit=$?"
```

Expected key lines (exit `1`): `upgrade-unprotected` is ignored (1 ignored
finding, listed in the JSON report's `scan.ignored` with reason `rule disabled
by policy` — the text output shows only the count), and
`entrypoint-signature-changed` is raised from medium to high:

```text
counts: high=4 medium=1 low=0 waived=0 ignored=1 wasm_high=0 wasm_medium=0 wasm_low=0
...
failures:
  - 5 finding(s) at or above fail_on=medium
policy_digest: 086f008521e3b6ba29a0c605de96a04a153a1debbdbc6156453379438c6dcb90
verdict: fail
exit=1
```

Invalid configs are rejected with exit `2` and a clear message — for example
`"fail_on": "critical"` gives:

```text
guard: error: invalid policy config <path>: invalid fail_on `critical`: expected one of low, medium, high
```

Unknown fields, unknown rule ids, empty `reason`, `line: 0`, non-calendar
`expires` dates, a wrong `schema_version`, unpaired wasm paths and an invalid
`--today` are all rejected the same way (see `crates/guard/src/policy.rs`
tests).

## Step 9 — Inspect and diff compiled wasms (public interface only)

`guard wasm inspect` decodes a compiled wasm's exported interface
(`contractspecv0`) and build metadata. It does **not** recover storage layout:
the storage-key enum is not in the spec and data-section names are heuristic
candidates only (`docs/research/wasm-storage-layout.md`).

```bash
./target/release/guard wasm inspect fixtures/wasm-spec-probe/probe.wasm
echo "exit=$?"
```

Expected (exit `0`):

```text
guard 2.0.0 | wasm inspect | sha256=c6555c011324338a3bab44a8cd0cfe68e665683f24cff04af17103b091747bfb | 2763 bytes
env: protocol=29 pre_release=0
metadata: cliver=30.1.0#91ab0ef30cfe5c01264433970f496d54fac70b7a, rssdk_spec_shaking=2, rssdkver=29.0.1#e1671a0cb58d4b8c0bb8de115caf080ca01676e8, rsver=1.100.1
functions (5):
  check(ok: Bool) -> Result<U32,Udt(Fail)>
  choose(c: Udt(Choice)) -> Udt(Choice)
  emit(from: Address)
  mode() -> Udt(Mode)
  record(owner: Address) -> Udt(Record)
structs (1):
  Record { amount: I128, flags: U32, owner: Address }
unions (1):
  Choice [None, Single(U32), Pair(Address,I128)]
enums (1):
  Mode [Off=0, On=1]
error_enums (1):
  Fail [Denied=7]
events (1):
  Transfer prefix_topics=[transfer] params=[from: Address@topic, amount: I128@data] data_format=2
storage_key_candidates (heuristic names only, not a layout): Ec, None, Pair, Single, Sp, V1, amountflagsowner
exit=0
```

```bash
./target/release/guard wasm diff contracts/prebuilt/registry.wasm contracts/prebuilt/registry-timelock.wasm
echo "exit=$?"
```

Expected (exit `0`): `verdict=pass | changes=7` — six low
`wasm-entrypoint-added` changes (`apply_rotation`, `approve_rotation`,
`attesters`, `pending_rotation`, `propose_rotation`, `rotation_delay`) plus
`wasm-type-added RotationRequest`. Running the pair in reverse gives
`verdict=fail | changes=7` (seven high removals, exit `1`). Diffing
`contracts/prebuilt/guarded.wasm` against `contracts/prebuilt/candidate.wasm`
gives `verdict=pass | changes=0` (only a doc string differs).
`--format json` / `--out <file>` work like the scan equivalents.

## Step 10 — Build and verify a receipt, then tamper with it (offline)

```bash
./target/release/guard attest \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm \
  --contract-id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --admin-id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 \
  --attester guard-attester3 \
  --registry CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX \
  --out out/receipt.json
```

Expected (exit `0`): the scan summary, `receipt written to out/receipt.json`,
`wasm_hash: 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`,
a ready-to-run `publish on-chain with:` stellar CLI command, and
`(offline: not broadcast; re-run with --broadcast to publish)`.

```bash
./target/release/guard verify \
  --receipt out/receipt.json \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm
```

Expected: seven `MATCH` lines (wasm_hash, report_digest, verdict, three
severity counts, tool_version — recorded values
`tool_version: receipt=2.0.0 recomputed=2.0.0`) and
`VERIFIED: every field in the receipt recomputes from the current source and wasm`; exit `0`.

To see tamper detection, edit `out/receipt.json` so `report_digest` is 64
zeros and re-run `verify` with the same arguments. Expected: `MISMATCH
report_digest` and `MISMATCH: at least one receipt field does not recompute -
do not trust this attestation`; exit `1`.

## Step 11 — Run the one-command demo

```bash
bash scripts/demo.sh
```

(Windows PowerShell: `powershell -ExecutionPolicy Bypass -File scripts/demo.ps1`.)

The demo wraps the same commands as Steps 3–5 and 10 (vulnerable scan fail,
remediated scan pass, offline receipt, verification, tampered-receipt
rejection, recorded testnet evidence). With the 2.0.0 binary the verdict lines
are unchanged (`high=4 medium=2` fail / `high=0 medium=0 low=0` pass); the
digests differ from v1-era transcripts because reports bind `tool_version`.
Expected final lines:

```text
DEMO COMPLETE
OFFLINE REPLAY: scan/verify ran locally; on-chain IDs and tx hashes are the
recorded testnet deployment from 2026-12-16, not new transactions from this run.
```

The demo needs **no Rust toolchain** when a prebuilt binary is in `bin/`
(`bin/guard` / `bin\guard.exe`); otherwise it falls back to
`cargo run -p guard`.

## Step 12 — Build and serve the dashboard locally

```bash
python scripts/build-site.py --guard target/release/guard.exe --out public
python -m http.server -d public 8000
```

(`--guard` defaults to `target/release/guard`, or `target\release\guard.exe`
on Windows, so the flag can be omitted. `http.server -d` needs Python 3.7+.)

Expected (recorded 2026-12-22, exit `0`):

```text
build-site: wrote 10 bundles to .../public
build-site: manifest .../public/data/manifest.json
build-site: guard 2.0.0 sha256=759f9f7e46b6221c30e2155eced02730290bf7f70c6cf7d76eb7d2096ecd3fc7
  - vulnerable-fixture [scan] guard scan=1
  - remediated-fixture [scan] guard scan=0
  - remediated-attestation [attestation] guard attest (offline)=0,guard verify=0
  - tampered-receipt [verify-mismatch] guard verify (tampered)=1
  - wasm-registry-upgrade [wasm-diff] guard wasm diff=0
  - wasm-guarded-doc-only [wasm-diff] guard wasm diff=0
  - wasm-registry-downgrade [wasm-diff] guard wasm diff=1
  - policy-strict-vulnerable [policy] guard policy check=1
  - policy-remediated-pass [policy] guard policy check=0
  - policy-waiver-demo [policy] guard policy check=1
```

The generator runs the real CLI and asserts every expected exit code,
verdict, count and SARIF structure, so a wrong build fails. Then open
`http://localhost:8000/` in a browser: a read-only static dashboard (search,
kind filter, sort, "Showing N of M" count, collapsible Rule reference, bundle
cards, copy-command buttons, scan/SARIF/attestation/verify/wasm-diff/policy
detail views, hash routing such as `#/policy-strict-vulnerable`). No backend,
no write endpoints. The live site at https://soro-merge.github.io/proofgate/
is redeployed from `main` by the Pages workflow; v2 content appears there
after the next deploy.

## Step 13 — Use the composite action (GitHub CI)

`.github/actions/proofgate` (v2) scans, writes SARIF, and — when given a
policy `config` — runs the policy gate and enforces its verdict:

```yaml
- uses: Soro-merge/proofgate/.github/actions/proofgate@main   # or a released tag once v2.0.0 is tagged
  id: gate
  with:
    path: contracts/baseline            # baseline source directory (required)
    candidate-path: contracts/candidate # candidate source directory (required)
    binary: target/release/guard        # optional; omit to download the verified release binary (Linux runners)
    config: proofgate.json              # optional; enables the policy gate
    baseline-wasm: wasms/baseline.wasm  # optional wasm gate; must be paired with candidate-wasm
    candidate-wasm: wasms/candidate.wasm
    artifact-name: my-guard-report      # optional; default proofgate-report
```

Outputs available to later steps: `verdict`, `report-path`, `report-digest`,
`exit-code`, `receipt-path`, `sarif-path`, `policy-verdict`, `policy-digest`,
`policy-report-path`, `policy-exit-code` (the policy ones are empty when
`config` is not set). Artifacts uploaded: `<artifact-name>` (`report.json` +
`report.sarif`), `<artifact-name>-receipt` (when attestation inputs are
given), `<artifact-name>-policy` (when `config` is given). The action exits
`1` when the scan or the policy verdict is `fail`; passing only one of
`baseline-wasm`/`candidate-wasm` fails with a clear error. SARIF upload to
GitHub code scanning is left to the caller
(`github/codeql-action/upload-sarif`).

Live-run verification of the v2 action on GitHub-hosted runners: `Proofgate
Demo` run 51153462968 (attempt 2, all 8 jobs passed; the first attempt failed
only the download-release-binary job against the then-latest v1 binary before
`v2.0.0` existed). Evidence is recorded in `docs/verification/v2-policy-gate.md`.

## Step 14 — Inspect on-chain evidence (network read; no transaction)

1. Open any transaction link in `docs/evidence/testnet.md` on `stellar.expert`
   to see status `Successful`.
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

Expected wrapper result: `RESULT: upgrade rejected as expected` with
simulation error `UnreachableCodeReached`; no tx hash exists because
simulation refused it.

The on-chain contracts, the submitted `v1.0.0-hackathon` deployment and all
historical evidence are unchanged by v2.

## Step 15 — Exit codes and limits

- Exit codes: `0` pass/verified, `1` findings or mismatch (including policy
  `fail`), `2` usage, IO, parse or invalid-config error. Unknown `--format`
  values are exit `2` for `scan`, `wasm inspect`, `wasm diff` and
  `policy check`.
- Source scanning is source-level only; `wasm inspect`/`diff` cover the
  exported interface only. Storage layouts are **not** recovered from wasm
  (`docs/research/wasm-storage-layout.md`).
- Policy waivers are a local/CI feature; the on-chain registry still enforces
  quorum + delay on whatever receipt is submitted. There is no on-chain
  waiver enforcement, no hosted write service, no mainnet deployment.
- `--today` defaults to the current UTC date; pass it explicitly in CI for
  reproducible waiver evaluation (the dashboard generator passes
  `--today 2026-12-22`).
- Policy config files must be UTF-8 without BOM.

For the full inventory of flags, defaults and limits see
`docs/FEATURE-GUIDE.md`; for the design contract see
`docs/design/v2-policy-gate.md`; for the visual dashboard walkthrough open
`docs/tour/dashboard-onboarding.html` (double-click it).