# Proofgate pilot onboarding kit (G6 readiness)

Status date: **2026-12-29**. This is a **readiness package for the repository
owner** — a set of instructions, templates and checklists a human can send or
use. It is **not** evidence of adoption.

## 1. Current status (honest, nothing fabricated)

- **External pilots / users: zero known.** No design partner has been onboarded,
  no external team has run a pilot, and no external feedback exists.
- **Stars, forks, watchers, external contributors, issues, PRs, mentions: zero**
  at the last recorded measurement (2026-12-25, E7 in
  [v3-project-policy.md](../verification/v3-project-policy.md) §11 and
  [positioning.md](../positioning.md) §6). No fresh GitHub count was taken for
  this kit and none is claimed here.
- **Network: testnet only.** No mainnet deployment; the production preset is
  configuration only.
- **Audits: none.** No third-party audit has been performed; see
  [audit-readiness.md](../security/audit-readiness.md).
- **Funding / revenue / partnerships: none.**
- **ROADMAP G6 status: BLOCKED (external; not fabricable)** in
  [ROADMAP.md](../../ROADMAP.md). Only real pilots and their published outputs
  can change it; this document does not.

Anything in angle brackets or square brackets is a placeholder for the owner to
fill in. Do not send a template without replacing them.

## 2. What a design partner can do today

With the public repository and the `guard 3.0.0` release binary, a partner can
run every offline step below on their own machine. Nothing is uploaded and no
source leaves their machine. The only network/on-chain steps are read-only
testnet checks; broadcasting an attestation on the recorded testnet registry is
**owner-only** (three fixed allowlisted keys, list already full for the demo
pair — see section 4.8).

| Capability | Command | Status |
| --- | --- | --- |
| One-command offline demo (scan, receipt, verify, tamper rejection) | `bash scripts/demo.sh` / `scripts/demo.ps1` | Shipped, verified with `guard 3.0.0` |
| Baseline→candidate source diff scan (10 rules, text/json/SARIF) | `guard scan` | Shipped |
| Policy-as-code gate (text/json/SARIF/Markdown) | `guard policy check`, `guard policy init` | Shipped |
| Wasm public-interface inspect/diff | `guard wasm inspect`, `guard wasm diff` | Shipped |
| Offline attestation receipt + independent recompute verification | `guard attest` (no `--broadcast`), `guard verify` | Shipped |
| Read testnet records + reproduce the blocked upgrade | Stellar CLI / stellar.expert, `scripts/reproduce-blocked-upgrade.*` | Testnet only |
| On-chain attestation / upgrade on mainnet | — | Not available (no mainnet) |
| Third-party audit report | — | Does not exist |

Full feature inventory: [FEATURE-GUIDE.md](../FEATURE-GUIDE.md). Step-by-step
CLI tour with recorded outputs: [tour/onboarding.md](../tour/onboarding.md).

### Release-binary caveat (read before scanning a real repository)

- The `v3.0.0` release assets are the `v3.0.0` tag build of `guard 3.0.0`.
- Scanner refinements committed **after** the release (commit `55635d6`,
  `impl`-block pairing, crate-scoped move resolution, `#[contractimpl]`
  gating, literal-aware sanitise) are on `main` only. They keep the same
  `guard 3.0.0` version string and are **not** in the release assets.
- Consequence: on the same 20-pair public corpus, the release-era scanner
  produced far more false positives than the current `main` build. Recorded
  numbers: v3 242 findings / 21 TP / 221 FP (release-era), v5 26 findings /
  26 TP / 0 FP (local release build of `main` at `55635d6`). See
  [real-scans-v3.md](../field-reports/real-scans-v3.md) and
  [real-scans-v5.md](../field-reports/real-scans-v5.md).
- For a pilot, either use the release binary as shipped and record that in the
  feedback form, or build `main` (`cargo build --release -p guard`, requires
  Rust) and record the binary SHA-256. Do not present release-era flag counts
  as current precision.

## 3. Prerequisites

- **Required for the demo and scans:** Windows 10/11, Linux x86_64, or macOS
  (x86_64/arm64); `bash` (Git Bash on Windows) or PowerShell; `curl` or a
  browser to download the release asset; about 50 MB of disk.
- **No Rust toolchain** is needed when the release binary is placed in `bin/`
  (`bin/guard` on Linux/macOS, `bin\guard.exe` on Windows). Without it, the demo
  falls back to `cargo run -p guard` and needs Rust.
- **Optional, for scanning real repositories:** `git`; network access to
  GitHub; Python 3 only if running the corpus harness.
- **Optional, for testnet reads and the blocked-upgrade reproduction:** Stellar
  CLI `30.1.0` and any funded testnet identity for your own invocation. The
  bundled `reproduce-blocked-upgrade.*` scripts assume the owner's local alias
  `guard-admin`; a partner does not have it (see section 4.8).
- **Never required:** an attester secret key, a mainnet account, or any payment.

## 4. 30-minute demo runbook

Times are suggestions. Every expected output below is taken from outputs
recorded in the repository on 2026-12-24 with `guard 3.0.0` (`v3.0.0` release
build) — see [v3-project-policy.md](../verification/v3-project-policy.md) and
[tour/onboarding.md](../tour/onboarding.md). Values from a `main` build with the
same version string may differ on real repositories.

### 4.1 (0–5 min) Get the repository

```bash
git clone https://github.com/Soro-merge/proofgate.git
cd proofgate
```

Windows PowerShell uses the same `git clone` and `cd proofgate`.

### 4.2 (5–8 min) Download the release binary and verify its checksum

Release page: <https://github.com/Soro-merge/proofgate/releases/tag/v3.0.0>
(`releases/latest`). Pick the asset for your OS from the 12 assets:

| OS | Asset | Put it at |
| --- | --- | --- |
| Linux x86_64 | `guard-linux-x86_64` (+ `.sha256`) | `bin/guard` |
| Windows x86_64 | `guard-windows-x86_64.exe` (+ `.sha256`) | `bin\guard.exe` |
| macOS Apple Silicon | `guard-macos-aarch64` (+ `.sha256`) | `bin/guard` |
| macOS Intel | `guard-macos-x86_64` (+ `.sha256`) | `bin/guard` |

Example (Linux; on macOS use your asset name):

```bash
mkdir -p bin
curl -L -o bin/guard https://github.com/Soro-merge/proofgate/releases/download/v3.0.0/guard-linux-x86_64
curl -L -o bin/guard.sha256 https://github.com/Soro-merge/proofgate/releases/download/v3.0.0/guard-linux-x86_64.sha256
chmod +x bin/guard
sha256sum -c bin/guard.sha256   # run from the directory holding the file named inside the .sha256
./bin/guard --version
```

Windows PowerShell (replace the URL asset name if needed):

```powershell
New-Item -ItemType Directory -Force -Path bin | Out-Null
Invoke-WebRequest -Uri https://github.com/Soro-merge/proofgate/releases/download/v3.0.0/guard-windows-x86_64.exe -OutFile bin\guard.exe
Invoke-WebRequest -Uri https://github.com/Soro-merge/proofgate/releases/download/v3.0.0/guard-windows-x86_64.exe.sha256 -OutFile bin\guard.sha256.txt
Get-Content bin\guard.sha256.txt
Get-FileHash -Algorithm SHA256 bin\guard.exe
.\bin\guard.exe --version
```

Compare the two SHA-256 lines visually (the `.sha256` file holds the digest and
file name). Expected for `--version`:

```text
guard 3.0.0
```

If `--version` prints anything else (for example `guard 0.1.0` from the archived
v1.0.0-hackathon asset), stop: the demo scripts abort with exit `2` and a
download hint.

### 4.3 (8–11 min) Run the one-command offline demo

```bash
bash scripts/demo.sh          # Git Bash on Windows works too
```

```powershell
powershell -ExecutionPolicy Bypass -File scripts/demo.ps1
```

Expected: six stages, exit `0`, final lines include `DEMO COMPLETE` and:

```text
OFFLINE REPLAY: scan/verify ran locally; on-chain IDs and tx hashes are the
recorded testnet deployment from 2026-12-16, not new transactions from this run.
```

The six stages print: (1) vulnerable pair failing with six named findings,
(2) remediated pair passing, (3) offline receipt written to `out/receipt.json`,
(4) seven `MATCH` lines plus `VERIFIED: every field in the receipt recomputes
from the current source and wasm`, (5) a tampered receipt rejected with
`MISMATCH report_digest` (exit 1 expected there), (6) the recorded testnet IDs
and tx links.

Do **not** add `--live` (`-Live`): it broadcasts a real attestation and needs
the owner's Stellar CLI identity `guard-attester3`, which a partner does not
have. Offline is the default and is safe.

### 4.4 (11–16 min) Scan the fixtures and read the findings

```bash
./bin/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate
echo "exit=$?"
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
```

Then the clean and v3-specific fixtures:

```bash
./bin/guard scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate   # exit 0, 0 findings
./bin/guard scan --baseline fixtures/auth-helper/baseline --candidate fixtures/auth-helper/candidate # exit 0, 2 files scanned, 0 findings
./bin/guard scan --baseline fixtures/type-break/baseline --candidate fixtures/type-break/candidate   # exit 0, 2 medium entrypoint-type-changed (verdict pass)
```

JSON and SARIF output:

```bash
./bin/guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate \
  --format json --out out/scan.json --sarif-out out/scan.sarif
```

Explain to the pilot: exit `1` means at least one **high** finding; medium-only
findings leave the scan at `pass` (the policy gate is where thresholds are
chosen).

### 4.5 (16–21 min) Scan a real Soroban repository

Pick a public repository with upgradeable contracts and two refs. Example using
`stellar/soroban-examples` (`v22.0.1` → `v23.0.0`, the same pinned pair as the
v5 field report):

```bash
mkdir -p /tmp/pg-scan && cd /tmp/pg-scan
git clone https://github.com/stellar/soroban-examples.git repo
git -C repo worktree add ../base v22.0.1
git -C repo worktree add ../cand v23.0.0
cd -   # back to the proofgate checkout
./bin/guard scan --baseline /tmp/pg-scan/base --candidate /tmp/pg-scan/cand
```

On the current `main` build (commit `55635d6`), the recorded result for this
pair is 8 findings (6 high, 2 medium), exit `1`: six `DataKey` storage findings,
`share_id` removed, `transfer` parameter type changed. The v3.0.0 release
binary predates the pairing/gating refinements and can report a different
helper-attributed mix for the same pair; record which binary produced your
output.

To scan the pilot's own repository, repeat with their baseline (current
deployed) and candidate (next upgrade) commits/tags. Only `.rs` files are
scanned. Useful checks:

- identical baseline and candidate trees → 0 findings (control scan);
- JSON report for tooling: add `--format json --out out/pilot-scan.json`;
- SARIF for code scanning: add `--sarif-out out/pilot-scan.sarif`.

Optional full corpus harness (Python 3, `git`, network):

```bash
python scripts/corpus-scan-v3.py --guard ./bin/guard --jobs 1 --self-scan
```

(The script's default `--guard` is `target/release/guard.exe`, so pass
`--guard` explicitly on Linux/macOS or when using `bin/`.) It scans the 20
pinned public pairs and writes raw per-pair JSON under
`%TEMP%\opencode\corpus-v3` (override with `--work-dir`). Expect exit `1`: one
pinned candidate (`QuickLendX/quicklendx-protocol`) contains a syntactically
malformed source file and returns exit `2` with no verdict — recorded as a
failure, not counted as clean. The harness also prints a
`WARNING: guard binary sha256 differs ...` line when the binary is not the
exact v3 scan binary recorded in `real-scans-v3.md`; the v5 report explains it.

### 4.6 (21–25 min) Policy check (text, SARIF, Markdown)

```bash
./bin/guard policy init --out out/proofgate.json     # writes a valid starter config (fail_on: medium)
./bin/guard policy check --config examples/policy/strict.json \
  --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate \
  --format text
echo "exit=$?"                                        # expected 1 (fail: 6 effective, 4 high 2 medium)
```

Pass case with the wasm gate:

```bash
./bin/guard policy check --config examples/policy/strict.json \
  --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate \
  --baseline-wasm contracts/prebuilt/guarded.wasm --candidate-wasm contracts/prebuilt/candidate.wasm \
  --format text
echo "exit=$?"                                        # expected 0 (pass, 0 findings, 0 wasm changes)
```

SARIF + Markdown summary for CI:

```bash
./bin/guard policy check --config examples/policy/strict.json \
  --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate \
  --format json --out out/policy-report.json \
  --sarif-out out/policy-report.sarif --summary-out out/policy-summary.md
```

Expected: exit `1`; stdout JSON matches the `--out` file; the SARIF has driver
`Proofgate guard` `3.0.0` and 20 rules; the Markdown begins
`# Proofgate policy check: FAIL`. Add `--today YYYY-MM-DD` for reproducible
waiver-expiry evaluation. Waivers need a non-empty reason; expired waivers are
reported and never silently ignored. Config files must be UTF-8 without BOM
(a BOM is a parse error, exit `2`).

### 4.7 (25–28 min) Wasm interface inspect and diff

```bash
./bin/guard wasm inspect contracts/prebuilt/guarded.wasm --format text
./bin/guard wasm diff contracts/prebuilt/guarded.wasm contracts/prebuilt/candidate.wasm
echo "exit=$?"    # expected 0 (pass, 0 changes — docs-only difference)
./bin/guard wasm diff contracts/prebuilt/registry-timelock.wasm contracts/prebuilt/registry.wasm
echo "exit=$?"    # expected 1 (fail, 7 high changes — downgrade)
```

Limit to state: public interface only (exported functions, types, events).
Internal storage layout is **not** recoverable from wasm — see
[wasm-storage-layout.md](../research/wasm-storage-layout.md).

### 4.8 (28–30 min) Attestation, verification and testnet records

Offline attestation + verification (nothing is broadcast):

```bash
./bin/guard attest \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm \
  --contract-id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --admin-id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 \
  --attester guard-attester3 \
  --registry CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX \
  --out out/pilot-receipt.json
echo "exit=$?"    # expected 0, offline note printed

./bin/guard verify --receipt out/pilot-receipt.json \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm
echo "exit=$?"    # expected 0: seven MATCH lines + VERIFIED
```

Tamper check: edit `report_digest` in `out/pilot-receipt.json` to any different
hex string and re-run `guard verify` → `MISMATCH report_digest`, exit `1`.
The committed demo receipt `docs/demo/receipt.json` can also be verified with
the same command.

Testnet reads (read-only; need Stellar CLI `30.1.0` and a funded testnet
identity):

```bash
stellar contract invoke --id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --source-account <your-testnet-identity> --network testnet -- version          # -> 2
stellar contract invoke --id CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX \
  --source-account <your-testnet-identity> --network testnet -- passing_count \
  --contract_id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --wasm_hash 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51 \
  --admin_id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5        # -> 3
```

Blocked-upgrade reproduction: the bundled scripts sign with the owner's local
testnet alias `guard-admin`, so a partner substitutes their own identity:

```bash
stellar contract invoke --id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --source-account <your-testnet-identity> --network testnet -- upgrade \
  --new_wasm_hash 0000000000000000000000000000000000000000000000000000000000000001
# expected: simulation failure (UnreachableCodeReached), exit non-zero, no tx submitted
```

The owner's aliases are in [../../deployments/testnet.json](../../deployments/testnet.json)
and [testnet.md](../evidence/testnet.md); every tx hash is public on
stellar.expert.

**What a partner cannot do on the recorded testnet registry:** broadcast an
attestation. Registry v1 has an immutable three-key allowlist (the owner holds
the keys), and the demo pair's receipt list is already full (3 receipts), so
even an allowlisted key gets `attestation list full`. Partners verify existing
receipts and read state; nothing is broadcast from the dashboard or the action.
Deploying a fresh registry + guarded pair from `contracts/prebuilt/*.wasm` on
testnet with their own keys is possible with Stellar CLI knowledge but is not
covered by the recorded evidence and is not required for a pilot.

## 5. What NOT to promise or imply

- **No mainnet.** Testnet only; the production preset (`17280` ledgers) is
  configuration only.
- **Not an audit and not a substitute for one.** No third-party audit exists;
  Proofgate is a narrow pre-upgrade hazard gate. It does not review business
  logic, economic design, reentrancy, arithmetic, oracle use, access-control
  intent beyond `require_auth` heuristics, or deployed-contract history.
- **Scanner limits:** 10 source-level rules, mostly a text heuristic with
  partial `syn` AST extraction (no path-sensitive auth, no control-flow/data-flow,
  no module-path/`pub use`, macro, trait or generic resolution; external helpers
  invisible; malformed Rust exits `2` with no verdict). See
  [real-scans-v5.md](../field-reports/real-scans-v5.md) §8 and
  [v4-ast-analysis.md](../design/v4-ast-analysis.md). A clean scan is not proof
  of safety: the 11 zero-finding corpus pairs were audited on 2026-01-01 and
  **9 were true negatives, 2 were false negatives** (persisted-layout changes
  outside the `DataKey`-only rule; see
  [corpus-zero-finding-audit.md](../verification/corpus-zero-finding-audit.md)).
- **Wasm tools are public-interface only**; storage layouts cannot be
  recovered from compiled wasm.
- **Contracts in the `v3.0.0` release are a frozen v1/v2 spike with known
  gaps** (the frozen wasms remain unchanged): caller-supplied `admin_id` off
  the guarded path; rotation authority equals quorum authority (2-of-3, no
  stake/slashing/veto); re-proposal griefing; failed receipts consume slots; no
  receipt-contents getter or events; one unbounded instance-storage receipt
  `Map` (rent/size limits not verified on-chain); guarded constructor accepts
  delay `0`/`1`. The new G5 hardened contracts (`contracts/registry-hardened`,
  `contracts/guarded-v2`) address these design directions, pass 56 tests, and
  were deployed to Stellar **testnet** on 2026-12-31
  (`docs/evidence/testnet-v3.md`, `deployments/testnet-v3.json`); they are not
  in the `v3.0.0` release and are not independently audited. Details:
  [threat-model.md](../threat-model.md),
  [registry-storage-growth.md](../research/registry-storage-growth.md),
  [v5-registry-hardening.md](../design/v5-registry-hardening.md).
- **Release binary vs `main`:** post-release scanner refinements are not in the
  `v3.0.0` assets; both print `guard 3.0.0`.
- **No hosted service, no write API, no wallet.** The dashboard is a static
  read-only showcase. The composite action is repo-local (not Marketplace
  listed), does not broadcast, does not upload SARIF itself, and supports
  GitHub-hosted Ubuntu runners only.
- **No SLA, no support contract, no security guarantee, no roadmap dates.**
  MIT-licensed open source; one maintainer.
- **No claims of users, stars, funding, partnerships, endorsements, audits or
  "production ready".** Do not quote a pilot's name or findings publicly
  without written permission.

## 6. Pilot onboarding checklist

| # | Step | Owner | Done when |
| --- | --- | --- | --- |
| 1 | Pick a candidate team and a named technical contact (one engineer; optional security reviewer). Record the date of first contact. | Proofgate owner | Contact agreed to a 30-minute self-serve trial |
| 2 | Send the short invitation (section 9) with the repo URL, this kit and the release link. State honestly that no pilots exist yet and nothing is paid. | Proofgate owner | Message sent (keep a copy in the private outreach log) |
| 3 | Partner confirms repo/refs to scan (public repo or a local tree they run themselves) and consents to feedback being used (attributed or anonymised). | Partner + owner | Written consent captured in the feedback form |
| 4 | Partner (or owner, with permission) downloads `guard 3.0.0`, records binary SHA-256 and commit, runs `demo.sh`/`demo.ps1`, records time-to-first-scan. | Partner | Demo completed; time recorded |
| 5 | Partner scans their baseline vs candidate refs and a baseline-vs-baseline control; saves JSON report and SARIF. | Partner | Scan report attached to feedback form |
| 6 | Triage the first finding(s): label each TP / FP / UNCLEAR with a one-line reason. | Partner + owner | First finding triaged; labels recorded |
| 7 | Run the policy gate on the same pair; note friction and defaults the partner would change. | Partner | Policy verdict captured |
| 8 | Partner returns the feedback form (section 8). Owner records it verbatim and fixes or logs real defects. | Partner / owner | Feedback form returned |
| 9 | Publish only with permission: a new dated evidence file under `docs/field-reports/` (or none if the partner declines). Update [ROADMAP.md](../../ROADMAP.md) G6 only from real outputs. | Proofgate owner | Published file exists or "declined" recorded |

## 7. Success metrics

All actuals are **zero / none today**. Targets are planning aids, not promises.
Record actuals in a new evidence file only after they happen.

| Metric | How measured | Planning target | Recorded actual (2026-12-29) |
| --- | --- | --- | --- |
| Pilot invitations sent | Private outreach log | 10 named teams | 0 |
| Pilots onboarded (completed steps 1–3) | Signed/emailed confirmation | 3 | 0 |
| Time-to-first-scan | Start of section 4 to `DEMO COMPLETE` | Under 15 minutes | None |
| Baseline scan completed on a pilot repo | JSON report exists (pair refs + guard SHA-256) | 1 per pilot | 0 |
| First finding triaged | Rule id, file:line, TP/FP/UNCLEAR + reason | Within 5 business days of scan | 0 |
| False-positive rate on pilot findings | FP / (TP + FP) over labelled findings | Median below 25% on current `main`; record release-binary rate separately | None |
| Repeated use on a second upgrade | Second dated scan from same team | 1 team | 0 |
| Feedback forms returned | Section 8 template | 3 | 0 |
| Public case studies / quotes | Only with written consent | 0 unless consented | 0 |

## 8. Feedback capture template

Copy into a new file or an issue; return to the contact in section 11.

```text
Proofgate pilot feedback
- Team / project: <name>
- Contact role: <role; name only if you consent to attribution>
- Date (UTC): <YYYY-MM-DD>
- Consent: <attributed | anonymised only | private, do not publish>
- guard version: <output of `guard --version`>
- guard binary SHA-256: <output of sha256sum / Get-FileHash>
- Built from: <v3.0.0 release asset | main commit hash>
- OS / shell: <e.g. Windows 11 PowerShell | Ubuntu 24.04 bash>
- Repository scanned: <URL + baseline ref/commit + candidate ref/commit>
- Command(s) run: <copy-paste>
- Time-to-first-scan (download -> demo complete): <minutes>
- Time-to-repo-scan: <minutes>
- Scan result: <exit code; high/medium/low; report_digest>
- First finding triage:
    - rule id / file:line: <verdict TP | FP | UNCLEAR> — reason: <one line>
    - (repeat per labelled finding)
- False positives (detailed): <what fired, why it is wrong, proposed fix>
- False negatives noticed: <a real upgrade hazard the scan missed>
- Policy gate: <verdict; defaults or messages that helped or hurt>
- Wasm diff / attest / verify steps attempted: <what worked or failed>
- Friction / docs errors: <file + line if possible>
- Would you use this on a real upgrade? <yes | no | maybe> — why:
- Would you recommend it to another Soroban team? <yes | no | maybe> — why:
- Anything else:
```

## 9. Outreach message templates (honest)

Rules for every template: no invented adoption, no fake urgency, no claim that
Proofgate is an audit, no promise of mainnet or funding, no quote from a team
that does not exist. Replace `[PLACEHOLDERS]` and send only where unsolicited
messages are allowed.

### 9.1 Short email / DM

**Subject:** Design partner invite: Proofgate, an open-source pre-upgrade scan for Soroban contracts

```text
Hi [NAME],

I am the maintainer of Proofgate (https://github.com/Soro-merge/proofgate), an
MIT-licensed tool for Soroban upgrade reviews. It is currently testnet-only and
has no external pilots yet — I am looking for a few teams to try it and tell me
what breaks.

What it does today:
- `guard scan`: baseline-vs-candidate source diff with 10 upgrade-hazard rules
  (auth removed, storage-key drift, entrypoint changes) and JSON/SARIF output;
- `guard policy check`: a reviewed policy file as a CI gate, with waivers that
  must state a reason and expiry;
- `guard wasm diff`: public-interface comparison of two compiled wasms;
- `guard attest` / `guard verify`: an offline receipt anyone can recompute;
- tested Soroban contracts, on testnet only.

What it is not: it is not a security audit, has not been audited by a third
party, is not deployed on mainnet, and its scanner is a source-level heuristic
with documented limits.

The ask: 30 minutes on your own machine following the self-serve runbook
(https://github.com/Soro-merge/proofgate/blob/main/docs/traction/pilot-onboarding.md),
then a short feedback form. It runs locally; nothing is uploaded. If you would
rather, I can run it on two public refs of your repo and send the output.

Would you be open to trying it on [REPO / UPCOMING UPGRADE]?

[OWNER NAME]
[CONTACT / GITHUB HANDLE]
```

### 9.2 Developer community message (Discord / forum; post only where self-promotion is allowed)

```text
[Showcase / feedback] Proofgate — open-source pre-upgrade hazard scan for Soroban (testnet, no audit yet)

I maintain Proofgate, a free MIT tool for reviewing Soroban contract upgrades.
`guard scan` diffs a baseline and candidate source tree for 10 upgrade hazards
(auth removed/added, DataKey and enum drift, entrypoints removed/changed),
`guard policy check` turns a reviewed policy file into a CI gate with
SARIF/Markdown output, `guard wasm diff` compares public wasm interfaces, and
`guard verify` recomputes an attestation receipt from source + wasm. Contracts
are on Stellar testnet only.

Honest status: zero external users/pilots so far, no third-party audit, no
mainnet. It is a pre-upgrade gate, not an audit; the scanner has known limits
(text heuristic, 10 source-level rules).

If you maintain an upgradeable Soroban contract and want to try the 30-minute
runbook: https://github.com/Soro-merge/proofgate/blob/main/docs/traction/pilot-onboarding.md
Feedback here or via the form in the kit is welcome, positive or negative.
```

### 9.3 GitHub issue / discussion for a repo owner whose public repo appears in the corpus

Use only where the project welcomes issue reports; never state that their
deployed contract has a vulnerability. Include the exact pinned refs and note
that the result is source-level and heuristic.

```text
Title: Optional feedback request: heuristic upgrade scan of <REPO> at <BASE>..<CAND>

Hi <MAINTAINERS>,

I maintain Proofgate, an MIT-licensed baseline-vs-candidate source scanner for
Soroban upgrades. As part of a public corpus check I scanned <REPO> between
<BASE REF/SHA> and <CAND REF/SHA>. This is a source-level heuristic scan, not
an audit, and nothing here says anything about deployed contracts.

The scan reported: <N findings: list rule id, file:line, one-line claim>.
I labelled them <X TP / Y FP / Z UNCLEAR> in <link to the dated field report if
public>. If any label or finding is wrong, I would like to correct the report.

If useful, you can reproduce it locally with the 30-minute runbook:
https://github.com/Soro-merge/proofgate/blob/main/docs/traction/pilot-onboarding.md
No reply is required, and I will not open further issues without your OK.

<OWNER NAME / HANDLE>
```

Note: the project currently has opened no outbound issues. Unsolicited issues
are often perceived as spam; prefer a discussion or the project's stated
contact route where one exists.

### 9.4 DoraHacks Build 55387 update (links saved 2027-01-01; description addendum optional)

As of 2027-01-01 the signed-in owner edit populated the DoraHacks Build 55387
video and link fields (`demo_video_url` = raw `demo-video.mp4`, repo, live site,
historical narrated demo); see
[the confirmed submission record](../verification/dorahacks-submission.md).
The description addendum below remains an optional paste for the owner:

```text
Update <YYYY-MM-DD>: Proofgate repository status

Since the 2026-12-18 submission, the repository has shipped release v3.0.0
(guard 3.0.0): 10-rule project-aware scanner, policy-as-code gate with
SARIF/Markdown output, published JSON Schemas, composite action v3 and a
read-only dashboard. Contracts remain unchanged and testnet-only.

Honest status: external adoption is still zero (no pilots, users, stars), no
third-party security audit has been performed, and no mainnet deployment
exists. The scanner is a source-level heuristic and is not an audit. We are
inviting design partners for a 30-minute self-serve pilot:
<repo link>/blob/main/docs/traction/pilot-onboarding.md
A dated addendum ready to paste is kept in docs/submission.md.
```

## 10. Distribution channels and owner next actions

Channel options (details and the `PLANNED` labels in
[positioning.md](../positioning.md) §3–§4):

| Channel | Exists today? | What the owner can do |
| --- | --- | --- |
| GitHub repository + README + docs/tours | Yes | Keep the pilot kit and audit-readiness pack linked from the README; reply to any real questions |
| `v3.0.0` release binaries (4 OS + `.sha256`) and prebuilt wasms | Yes | Use the release URL in outreach |
| Repo-local composite action (`Soro-merge/proofgate/.github/actions/proofgate@v3.0.0`) | Yes, not Marketplace listed | Offer it to a pilot for their upgrade PR; collect friction |
| Read-only dashboard at <https://soro-merge.github.io/proofgate/> | Yes (static, no writes) | Use as a zero-install preview in messages |
| DoraHacks Build 55387 page | Yes, editable while signed in as `eleven-smg`; video + links saved 2027-01-01 | Optional: paste the repo-side description addenda from [submission.md](../submission.md) and project updates |
| Stellar / Soroban developer communities (Discord, forums, developer groups) | Not used yet | Post the honest showcase message where self-promotion is allowed; answer questions |
| Named Soroban teams with upgradeable contracts (public repos) | Not contacted yet | Send short invitations; track in a private outreach log |
| GitHub Marketplace wrapper action (JS/Docker) | PLANNED, not built | Separate repo; not required for a pilot |
| Hosted PR-commenting CI tier | PLANNED, not built | Do not offer |
| Independent attester set | PLANNED, not recruited | Do not offer on-chain attestation by partners |
| Written public case study | Does not exist | Only with a real partner's written consent |
| SCF or ecosystem grant | Not applied for | Draft using the template in [audit-readiness.md](../security/audit-readiness.md) §5; verify current round rules |

Next owner actions (in order; none is done until its output exists):

1. [OWNER] Post the invitation in Stellar/Soroban developer communities where
   self-promotion is permitted; record URL, date and any replies.
2. [OWNER] Optional: paste the 2026-12-25 and 2026-12-29 addenda from
   [submission.md](../submission.md) into the DoraHacks Build 55387 description
   (video and link fields were already saved 2027-01-01; see
   [dorahacks-submission.md](../verification/dorahacks-submission.md)).
3. [OWNER] Send the short invitation to a shortlist of named teams whose
   contracts are upgradeable (public sources only; the 20 pinned repositories in
   [real-scans-v5.md](../field-reports/real-scans-v5.md) are a starting point).
   No team is named publicly as a pilot unless it consents.
4. [OWNER] Complete the checklist in section 6 for each interested team; keep
   feedback verbatim, including negative results.
5. [OWNER] If a pilot returns findings or defect reports, fix or log them in
   [ROADMAP.md](../../ROADMAP.md) with a verification command; add a dated
   evidence file only from real outputs.
6. [OWNER] Prepare an audit budget and grant application using the placeholders
   in [audit-readiness.md](../security/audit-readiness.md); never publish
   invented quotes or amounts.
7. [OWNER] Update ROADMAP G6 from `BLOCKED` only when a real external pilot
   output exists in the repository.

## 11. Contact and owner placeholders

- Maintainer / owner: `[OWNER NAME]`, GitHub `Soro-merge`, DoraHacks account
  `eleven-smg` (see [submission.md](../submission.md)).
- Email / Telegram: `[OWNER CONTACT — provided privately through DoraHacks or
  the GitHub profile; not published in this repository]`.
- Security reports: `[OWNER TO ADD A PRIVATE REPORTING CHANNEL]`. Do not ask
  researchers to post vulnerability details in a public issue.

## 12. Related documents

- [Positioning, distribution and funding options](../positioning.md)
- [Threat model and proposed attester runbook](../threat-model.md)
- [Feature guide](../FEATURE-GUIDE.md)
- [Guided CLI tour](../tour/onboarding.md)
- [Testnet evidence](../evidence/testnet.md) and
  [deployments/testnet.json](../../deployments/testnet.json)
- [v3 project/policy verification](../verification/v3-project-policy.md)
- [Real-world corpus scans v5](../field-reports/real-scans-v5.md)
- [Audit readiness pack](../security/audit-readiness.md)
- [Roadmap](../../ROADMAP.md)
