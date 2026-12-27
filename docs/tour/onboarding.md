# Proofgate Guided Tour (v3.0.0)

A side-effect-free walkthrough of the shipped `guard` 3.0.0 CLI, the policy gate,
the policy SARIF/Markdown reporting, the wasm interface tools, the local
dashboard build and the composite action.

Every expected output below was **recorded on 2026-12-24 from real runs of the
built binary (`target/release/guard`, version 3.0.0) on Windows**. The commands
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

- The `v3.0.0` release is published (tag `v3.0.0`, 12 assets, `releases/latest`);
  its CI/release verification is recorded in
  `docs/verification/v3-project-policy.md` §10. You can either build from
  source as above or download the matching asset from
  https://github.com/Soro-merge/proofgate/releases/latest and verify its
  `.sha256` file.
- The older `v1.0.0-hackathon` / `v1.1.0-hardening` / `v2.0.0` release binaries
  still work for their respective features but do **not** contain the v3
  additions (`policy init`, policy SARIF/Markdown, `entrypoint-type-changed`,
  helper auth resolution, test-code exclusion). `scripts/demo.sh` and
  `scripts/demo.ps1` now refuse to run unless `guard --version` prints
  `guard 3.*` (exit `2` with a download hint otherwise).
- The on-chain contracts and the prebuilt wasms under `contracts/prebuilt/`
  are unchanged in v3; the demo never compiles a contract.

## Step 2 — Version

```bash
./target/release/guard --version
```

Expected (exit `0`):

```text
guard 3.0.0
```

## Step 3 — Scan the vulnerable pair

```bash
./target/release/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate
echo "exit=$?"   # PowerShell: $LASTEXITCODE
```

Expected key lines (exit `1`):

```text
guard 3.0.0 | 1 file(s) | high=4 medium=2 low=0 | verdict=fail
  [upgrade-unprotected-1] upgrade-unprotected src/lib.rs:24 upgrade - `upgrade` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract
  [auth-removed-1] auth-removed src/lib.rs:24 upgrade - `upgrade` required authorisation in the baseline and no longer does
  [auth-removed-2] auth-removed src/lib.rs:29 pay - `pay` required authorisation in the baseline and no longer does
  [entrypoint-signature-changed-1] entrypoint-signature-changed src/lib.rs:29 pay - `pay` takes 3 parameters in the baseline and 2 in the candidate
  [entrypoint-removed-1] entrypoint-removed src/lib.rs:39 balance - public entry point `balance` was removed; every existing caller breaks
  [storage-key-drift-1] storage-key-drift src/lib.rs:8  - enum `DataKey` changed from [Admin, Registry, Delay] to [Registry, Admin, Delay]; stored discriminants no longer line up
report_digest: a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127
exit=1
```

The same six findings the v1/v2 scanner reported. v3 adds the
`entrypoint-type-changed` rule (10 rules total) and resolves authorisation
through helpers, but this fixture does not trigger the new rule. The digest
differs from v2-era numbers because the report binds `tool_version` (now
`3.0.0`).

## Step 4 — Scan the remediated pair

```bash
./target/release/guard scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate
echo "exit=$?"
```

Expected (exit `0`):

```text
guard 3.0.0 | 1 file(s) | high=0 medium=0 low=0 | verdict=pass
report_digest: 554570af687233d8e797b90a5cd0d2496b6612711eaf9f5b6eca9957722849e1
exit=0
```

## Step 5 — Scan the auth-helper fixture (v3: helper auth + test exclusion)

`fixtures/auth-helper` delegates authorisation to `auth::require_admin` in a
separate `src/auth.rs` file, and carries a `#[cfg(test)] mod tests` block with
an auth-less `upgrade` and a reordered `DataKey` as canaries. v3 resolves the
helper auth across files and excludes the test-only code:

```bash
./target/release/guard scan --baseline fixtures/auth-helper/baseline --candidate fixtures/auth-helper/candidate
echo "exit=$?"
```

Expected (exit `0`):

```text
guard 3.0.0 | 2 file(s) | high=0 medium=0 low=0 | verdict=pass
report_digest: a7294c4a03f65b673865cd0815b39f8690abccb3dffa4e684a52a8a9af0873ce
exit=0
```

`2 file(s)`: the candidate tree's `src/lib.rs` and `src/auth.rs` are both
scanned (the `#[cfg(test)]` items inside `lib.rs` are blanked out, not counted
as separate files). Zero findings: the helper-delegated auth is resolved and
the test canaries are excluded.

## Step 6 — Scan the type-break fixture (v3: entrypoint-type-changed)

`fixtures/type-break` changes `pay`'s `amount` parameter from `i128` to `u64`
and `tally`'s return type from `i128` to `u64` — same arity, different types:

```bash
./target/release/guard scan --baseline fixtures/type-break/baseline --candidate fixtures/type-break/candidate
echo "exit=$?"
```

Expected (exit `0` — medium findings do not fail the scan verdict):

```text
guard 3.0.0 | 1 file(s) | high=0 medium=2 low=0 | verdict=pass
  [entrypoint-type-changed-1] entrypoint-type-changed src/lib.rs:19 pay - `pay` parameter types changed from `(Env, Address, i128)` to `(Env, Address, u64)`
  [entrypoint-type-changed-2] entrypoint-type-changed src/lib.rs:24 tally - `tally` return type changed from `i128` to `u64`
report_digest: 2088a8075e705430141ef676f7fcc8d040b1f9e86b6855b43a62b55fdada0c08
exit=0
```

## Step 7 — SARIF 2.1.0 output

```bash
./target/release/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --format sarif --sarif-out report.sarif
echo "exit=$?"
```

Expected: the full SARIF 2.1.0 JSON document is printed to stdout (exit `1`
because the scan verdict is `fail`), and the same document is written to
`report.sarif` with `sarif written to report.sarif` on stderr. Recorded facts
about that document:

- `"$schema": "https://json.schemastore.org/sarif-2.1.0.json"`, `"version": "2.1.0"`;
- driver: `"name": "Proofgate guard"`, `"version": "3.0.0"`,
  `"informationUri": "https://github.com/Soro-merge/proofgate"`;
- `rules`: exactly **10** rules in catalogue order (`upgrade-unprotected`,
  `auth-removed`, `auth-added`, `storage-key-drift`,
  `storage-key-type-changed`, `entrypoint-removed`,
  `entrypoint-visibility-changed`, `entrypoint-signature-changed`,
  `enum-variant-drift`, `entrypoint-type-changed`), each with short/full
  descriptions, a `helpUri`, `defaultConfiguration.level` and
  `tags: ["security", "soroban-upgrade"]`;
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

## Step 8 — Policy gate: strict policy fails, then passes

`examples/policy/strict.json` sets `fail_on: "medium"` and `wasm.fail_on:
"high"` (and carries the optional `$schema` field). Run it against the
vulnerable pair:

```bash
./target/release/guard policy check --config examples/policy/strict.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-23
echo "exit=$?"
```

Expected (exit `1`):

```text
policy check proofgate-policy-report/1 | fail_on=medium wasm_fail_on=high | evaluated_on=2026-12-23
counts: high=4 medium=2 low=0 waived=0 ignored=0 wasm_high=0 wasm_medium=0 wasm_low=0
scan: verdict=fail report_digest=a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127 findings=6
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
policy_digest: 80e850b1e05a63dbbce05e6d60b6155def0f49990ab465bc993a8b64563d2f2d
verdict: fail
exit=1
```

Now the remediated pair **with the optional wasm interface gate** (both wasm
paths must be given together):

```bash
./target/release/guard policy check --config examples/policy/strict.json --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate --baseline-wasm contracts/prebuilt/guarded.wasm --candidate-wasm contracts/prebuilt/candidate.wasm --today 2026-12-23
echo "exit=$?"
```

Expected (exit `0`):

```text
policy check proofgate-policy-report/1 | fail_on=medium wasm_fail_on=high | evaluated_on=2026-12-23
counts: high=0 medium=0 low=0 waived=0 ignored=0 wasm_high=0 wasm_medium=0 wasm_low=0
scan: verdict=pass report_digest=554570af687233d8e797b90a5cd0d2496b6612711eaf9f5b6eca9957722849e1 findings=0
wasm: verdict=pass changes=0 baseline_sha256=368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78 candidate_sha256=69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51
findings: none
policy_digest: 0f91c9cbbd8ba21417efc6c444e285e6fe154213ad347b080f11aba71bb33e1f
verdict: pass
exit=0
```

`--format json` prints the `proofgate-policy-report/1` document instead of
text; `--out <file>` always writes that JSON regardless of `--format` (and
prints `policy report written to <file>` on stderr).

## Step 9 — Policy SARIF and Markdown summary (v3)

v3 adds two more output formats to `policy check`: a deterministic policy
SARIF 2.1.0 document and a GFM Markdown step summary.

```bash
./target/release/guard policy check --config examples/policy/strict.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --format sarif --sarif-out policy-report.sarif --summary-out policy-summary.md --today 2026-12-23
echo "exit=$?"
```

Expected (exit `1`): the policy SARIF document prints to stdout and both files
are written (`policy sarif written to policy-report.sarif` and `policy summary
written to policy-summary.md` on stderr). Recorded facts about the SARIF:

- `"$schema": "https://json.schemastore.org/sarif-2.1.0.json"`, `"version": "2.1.0"`;
- `tool.driver`: `"name": "Proofgate guard"`, `"version": "3.0.0"`;
- `automationDetails.id`: `"guard-policy/"`;
- `rules`: exactly **20** — the 10 scan rules at `ruleIndex` 0–9, then 10 wasm
  rules at `ruleIndex` 10–19 (`wasm-entrypoint-removed`,
  `wasm-entrypoint-signature-changed`, `wasm-entrypoint-added`,
  `wasm-type-removed`, `wasm-type-changed`, `wasm-type-extended`,
  `wasm-type-added`, `wasm-event-removed`, `wasm-event-changed`,
  `wasm-event-added`), so `ruleIndex` values are stable even when no wasm gate
  ran;
- `runs[0].properties`: `schema_version: "proofgate-policy-sarif/1"`,
  `policy_schema_version`, `policy_verdict`, `policy_digest`, `fail_on`,
  `wasm_fail_on`, `evaluated_on`, `effective_count`, `waived_count`,
  `ignored_count`, `wasm_change_count`;
- `results`: 6 effective findings (no `suppressions` on this pair). With the
  waiver-demo config the waived finding carries
  `suppressions: [{kind: "external", status: "accepted", justification: <reason>}]`
  and `properties {waiverIndex, expires}`; with a wasm gate the wasm changes
  appear as results with `logicalLocations` and
  `partialFingerprints["proofgateWasmChangeId/v1"]`.

The Markdown summary (`--format markdown` / `--summary-out`) renders the same
outcome as GFM, ending with a newline; stdout bytes are identical to the
`--summary-out` file. Recorded first lines:

```text
# Proofgate policy check: FAIL

**Policy digest:** `80e850b1e05a63dbbce05e6d60b6155def0f49990ab465bc993a8b64563d2f2d`
**Evaluated on:** 2026-12-23 | **Fail on:** medium | **Wasm fail on:** high | **Tool:** guard 3.0.0

| Effective high | Effective medium | Effective low | Waived | Ignored | Wasm high | Wasm medium | Wasm low |
| --- | --- | --- | --- | --- | --- | --- | --- |
| 4 | 2 | 0 | 0 | 0 | 0 | 0 | 0 |

## Failures
- 6 finding(s) at or above fail_on=medium
```

The summary also renders effective/waived findings tables (pipe characters
escaped), a wasm interface diff table when the gate ran, and unused/expired
waiver lists. An unknown `--format` (e.g. `xml`) is exit `2`.

## Step 10 — `guard policy init` (v3)

Writes a valid starter policy config, creating parent directories and refusing
to overwrite an existing file without `--force`:

```bash
./target/release/guard policy init --out proofgate.json
echo "exit=$?"
```

Expected (exit `0`): `policy config written to proofgate.json` on stdout, and
the file contains:

```json
{
  "$schema": "https://soro-merge.github.io/proofgate/schemas/policy.schema.json",
  "schema_version": "proofgate-policy/1",
  "fail_on": "medium",
  "rules": {},
  "wasm": {
    "fail_on": "high"
  },
  "waivers": []
}
```

Re-running without `--force` exits `2` (refuses to overwrite). With `--force`
it overwrites and exits `0`. The generated file is accepted by the policy
validator and by `schemas/policy.schema.json`.

## Step 11 — Waivers: active, then expired

`examples/policy/waiver-demo.json` waives `upgrade-unprotected` in
`src/lib.rs` (function `upgrade`) with a mandatory reason until `2027-12-31`.
Evaluated on 2026-12-23 the waiver is **active**:

```bash
./target/release/guard policy check --config examples/policy/waiver-demo.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-23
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
policy_digest: 0ed30fb0ebb8b734463417ba94f4794a6bab7f28525bb7f02b5a1140944fa4f0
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
policy_digest: 80e850b1e05a63dbbce05e6d60b6155def0f49990ab465bc993a8b64563d2f2d
verdict: fail
exit=1
```

Note the digest equals the strict-policy digest from Step 8: `policy_digest`
covers the policy *outcome* (thresholds, effective findings, waived, ignored,
wasm, verdict) and deliberately excludes `evaluated_on` and the optional
`$schema`, so the same outcome digests identically on any day. Expiring a
waiver changes the outcome and therefore the digest.

## Step 12 — Rule overrides (`rules` map)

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
./target/release/guard policy check --config override.json --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate --today 2026-12-23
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
policy_digest: 01325978851e87e8c6cb7b15e2ad5f2a5daffb6a770f9b8a49710929e717ff46
verdict: fail
exit=1
```

Invalid configs are rejected with exit `2` and a clear message — for example
`"fail_on": "critical"` gives:

```text
guard: error: invalid policy config <path>: invalid fail_on `critical`: expected one of low, medium, high
```

Unknown fields, unknown rule ids, empty `reason`/`file`/`function`, an empty
`$schema`, `line: 0`, non-calendar `expires` dates, a wrong `schema_version`,
unpaired wasm paths and an invalid `--today` are all rejected the same way
(see `crates/guard/src/policy.rs` tests).

## Step 13 — Inspect and diff compiled wasms (public interface only)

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
guard 3.0.0 | wasm inspect | sha256=c6555c011324338a3bab44a8cd0cfe68e665683f24cff04af17103b091747bfb | 2763 bytes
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

## Step 14 — Build and verify a receipt, then tamper with it (offline)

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
`tool_version: receipt=3.0.0 recomputed=3.0.0`) and
`VERIFIED: every field in the receipt recomputes from the current source and wasm`; exit `0`.

To see tamper detection, edit `out/receipt.json` so `report_digest` is 64
zeros and re-run `verify` with the same arguments. Expected: `MISMATCH
report_digest` and `MISMATCH: at least one receipt field does not recompute -
do not trust this attestation`; exit `1`.

## Step 15 — Validate the published JSON Schemas (v3)

`schemas/` holds four strict JSON Schema 2020-12 documents. The validator
checks them with the real `jsonschema` package and validates the committed
examples/demo artifacts:

```bash
pip install jsonschema
python scripts/validate-schemas.py
echo "exit=$?"
```

Expected (exit `0`):

```text
schemas validated: 8 files, 4 schemas, 0 errors
```

With a built dashboard data directory it also validates every
`report.json`/`policy-report.json`/`receipt.json`/policy config found there:

```bash
python scripts/build-site.py --guard target/release/guard.exe --out public
python scripts/validate-schemas.py --data-dir public/data
```

Expected (exit `0`): `schemas validated: 23 files, 4 schemas, 0 errors`.
Exit `1` on a validation failure, `2` when `jsonschema` is missing.

## Step 16 — Run the one-command demo

```bash
bash scripts/demo.sh
```

(Windows PowerShell: `powershell -ExecutionPolicy Bypass -File scripts/demo.ps1`.)

The demo wraps the same commands as Steps 3–4 and 14 (vulnerable scan fail,
remediated scan pass, offline receipt, verification, tampered-receipt
rejection, recorded testnet evidence). With the 3.0.0 binary the verdict lines
are unchanged (`high=4 medium=2` fail / `high=0 medium=0 low=0` pass); the
digests differ from v2-era transcripts because reports bind `tool_version`.
Expected final lines:

```text
DEMO COMPLETE
OFFLINE REPLAY: scan/verify ran locally; on-chain IDs and tx hashes are the
recorded testnet deployment from 2026-12-16, not new transactions from this run.
```

The demo needs **no Rust toolchain** when a prebuilt binary is in `bin/`
(`bin/guard` / `bin\guard.exe`); otherwise it falls back to
`cargo run -p guard`.

## Step 17 — Build and serve the dashboard locally

```bash
python scripts/build-site.py --guard target/release/guard.exe --out public
python -m http.server -d public 8000
```

(`--guard` defaults to `target/release/guard`, or `target\release\guard.exe`
on Windows, so the flag can be omitted. `http.server -d` needs Python 3.7+.)

Expected (recorded 2026-12-24, exit `0`):

```text
build-site: wrote 13 bundles to .../public
build-site: manifest .../public/data/manifest.json
build-site: guard 3.0.0 sha256=e31dab2cb637421fdeb6e800b9dc82ce3cb05adaaeb2b716571eb4ce3f2c5489
  - vulnerable-fixture [scan] guard scan=1
  - remediated-fixture [scan] guard scan=0
  - scan-auth-helper [scan] guard scan=0
  - scan-entrypoint-type-changed [scan] guard scan=0
  - remediated-attestation [attestation] guard attest (offline)=0,guard verify=0
  - tampered-receipt [verify-mismatch] guard verify (tampered)=1
  - wasm-registry-upgrade [wasm-diff] guard wasm diff=0
  - wasm-guarded-doc-only [wasm-diff] guard wasm diff=0
  - wasm-registry-downgrade [wasm-diff] guard wasm diff=1
  - policy-strict-vulnerable [policy] guard policy check=1
  - policy-remediated-pass [policy] guard policy check=0
  - policy-waiver-demo [policy] guard policy check=1
  - policy-entrypoint-type-changed [policy] guard policy check=1
```

The generator runs the real CLI and asserts every expected exit code, verdict,
count, SARIF structure (scan and policy) and policy outcome, so a wrong build
fails. `schemas/` is copied to `public/schemas/`. Then open
`http://localhost:8000/` in a browser: a read-only static dashboard (search,
kind filter, sort, "Showing N of 13" count, collapsible 10-rule Rule reference,
bundle cards, copy-command buttons, scan/SARIF/attestation/verify/wasm-diff/
policy detail views including the policy SARIF and Markdown artifacts, hash
routing such as `#/policy-entrypoint-type-changed`). No backend, no write
endpoints. The live site at https://soro-merge.github.io/proofgate/ is
redeployed from `main` by the Pages workflow; v3 content appears there after
the next deploy.

## Step 18 — Use the composite action (GitHub CI)

`.github/actions/proofgate` (v3) scans, writes SARIF, and — when given a
policy `config` — runs the policy gate, writes the policy SARIF and Markdown
summary, and enforces its verdict:

```yaml
- uses: Soro-merge/proofgate/.github/actions/proofgate@main   # or a released tag once v3.0.0 is tagged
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
`policy-report-path`, `policy-exit-code`, `policy-sarif-path` *(v3)*,
`policy-summary-path` *(v3)* (the policy ones are empty when `config` is not
set). When `config` is set the policy step runs
`guard policy check --format json --out policy-report.json --sarif-out
policy-report.sarif --summary-out policy-summary.md`, appends
`policy-summary.md` to `$GITHUB_STEP_SUMMARY` when set, and uploads
`<artifact-name>-policy` containing `policy-report.json`,
`policy-report.sarif` and `policy-summary.md`. The action exits `1` when the
scan or the policy verdict is `fail`; passing only one of
`baseline-wasm`/`candidate-wasm` fails with a clear error. SARIF upload to
GitHub code scanning is left to the caller
(`github/codeql-action/upload-sarif`).

Live-run verification of the action on GitHub-hosted runners: v2 `Proofgate
Demo` run 51153462968 (attempt 2, all 8 jobs passed). v3 action behaviour
(policy SARIF/summary outputs and artifact files) is asserted by the v3
`Proofgate Demo` jobs — run IDs in `docs/verification/v3-project-policy.md`.

## Step 19 — Inspect on-chain evidence (network read; no transaction)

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
historical evidence are unchanged by v3.

## Step 20 — Exit codes and limits

- Exit codes: `0` pass/verified, `1` findings or mismatch (including policy
  `fail`), `2` usage, IO, parse or invalid-config error. Unknown `--format`
  values are exit `2` for `scan`, `wasm inspect`, `wasm diff` and
  `policy check`.
- Source scanning is source-level only; auth resolution is name-based across
  the tree (no control-flow, macro, trait/generic or module-path resolution);
  `wasm inspect`/`diff` cover the exported interface only. Storage layouts are
  **not** recovered from wasm (`docs/research/wasm-storage-layout.md`).
- Policy waivers are a local/CI feature; the on-chain registry still enforces
  quorum + delay on whatever receipt is submitted. There is no on-chain
  waiver enforcement, no hosted write service, no mainnet deployment.
- `--today` defaults to the current UTC date; pass it explicitly in CI for
  reproducible waiver evaluation (the dashboard generator passes
  `--today 2026-12-23`).
- Policy config files must be UTF-8 without BOM. The optional `$schema` field
  is accepted but excluded from `policy_digest`.

For the full inventory of flags, defaults and limits see
`docs/FEATURE-GUIDE.md`; for the design contract see
`docs/design/v3-project-policy.md`; for the visual dashboard walkthrough open
`docs/tour/dashboard-onboarding.html` (double-click it).
