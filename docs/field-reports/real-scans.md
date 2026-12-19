# Field Reports — Real Scans on Public Soroban Contracts

Every scan below was actually executed with `guard 0.1.0` on 2026-12-18 against source cloned
from the named public repositories. Commands and outputs are reproduced verbatim. No output in
this file is invented; where a scan produced zero findings, that is reported as-is.

Scanner used: `guard.exe` built from this repo at commit `03dd1d4`.

---

## 1. stellar/soroban-examples — `upgradeable_contract` (old → new)

**Source:** https://github.com/stellar/soroban-examples/tree/main/upgradeable_contract
(shallow clone, 2026-12-18)

**Command:**

```bash
guard scan \
  --baseline  ../research/soroban-examples/upgradeable_contract/old_contract \
  --candidate ../research/soroban-examples/upgradeable_contract/new_contract \
  --format json
```

**Result: PASS — 0 findings across 1 file.**

```json
{
  "schema_version": "guard-report/1",
  "tool_version": "0.1.0",
  "findings": [],
  "summary": { "high": 0, "medium": 0, "low": 0, "files_scanned": 1 },
  "verdict": "pass",
  "report_digest": "1ae0057681788c2d2183ccd655b981802b9d05e146c50c69f204250a7457bf41"
}
```

**Interpretation (why zero is the correct answer here):** the official example's v2 only
*appends* — a new `DataKey::NewAdmin` variant at the end, a new `handle_upgrade()` entry point,
and a new `new_v2_fn()`. Existing entry points keep their signatures and their `require_auth()`.
Under Proofgate's compatibility rule (append-only is safe; removals/reorders/mid-list insertions
are drift), this upgrade is genuinely safe, and the scanner agrees. A scanner that flagged this
would be producing false positives on SDF's own reference code.

---

## 2. OpenZeppelin stellar-contracts — `examples/upgradeable/lazy-v1`

**Source:** https://github.com/OpenZeppelin/stellar-contracts/tree/main/examples/upgradeable/lazy-v1
(shallow clone, 2026-12-18)

**Command:**

```bash
guard scan \
  --baseline  ../research/stellar-contracts/examples/upgradeable/baseline \
  --candidate ../research/stellar-contracts/examples/upgradeable/lazy-v1 \
  --format json
```

**Result: PASS — 0 findings across 3 files.**

```json
{
  "schema_version": "guard-report/1",
  "tool_version": "0.1.0",
  "findings": [],
  "summary": { "high": 0, "medium": 0, "low": 0, "files_scanned": 3 },
  "verdict": "pass",
  "report_digest": "eae29034695e8fa5f787393f46082facab31600b462b06c220f966f7067a62f2"
}
```

**Interpretation:** audited production code from OpenZeppelin scans clean, which is the expected
result for code that keeps `require_auth` on every admin path (here via `#[only_role(operator,
"manager")]`, whose expanded body contains the auth check the scanner looks for). This report
exists to document the false-positive rate on audited code, not to claim we found a bug in OZ.

**E1 parser regression (fixed):** the original scan of OZ's `contract-utils/src/upgradeable/mod.rs`
failed with `parsing mod.rs: while reading function 'upgrade': no opening brace found`. Root cause:
the file contains a semicolon-terminated trait method declaration
(`fn upgrade(e: &Env, new_wasm_hash: BytesN<32>, operator: Address);`) which the scanner treated as
a parse error instead of a valid bodyless declaration. Doc-comment code fences were **not** the
cause — the comment stripper already handled them correctly.

**After fix (guard built from the current working tree with the E1 fix in
`crates/guard/src/scan.rs`; upstream OpenZeppelin source pinned to
`c7e9cc845ccffc21a4caf24fca02eb84727db66f`, working tree clean). An earlier draft of this
section showed `0 findings / files_scanned: 1` for the command below; a genuine rerun cannot
produce that output, so it was replaced with the verbatim result on 2026-12-18
(full A/B evidence in `docs/verification/e1-e2-hardening.md`):**

```bash
guard scan --candidate ../research/stellar-contracts/packages/contract-utils/src/upgradeable --format json
```

**Result: parses cleanly (E1 regression gone), 1 high finding across 3 files, exit 1.**

```json
{
  "schema_version": "guard-report/1",
  "tool_version": "0.1.0",
  "findings": [
    {
      "id": "upgrade-unprotected-1",
      "rule": "upgrade-unprotected",
      "severity": "high",
      "file": "storage.rs",
      "line": 54,
      "function": "upgrade",
      "message": "`upgrade` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract"
    }
  ],
  "summary": { "high": 1, "medium": 0, "low": 0, "files_scanned": 3 },
  "verdict": "fail",
  "report_digest": "5ff7ce38e1f36e2f4a205491bf5910e7503a098d12ea823f282d1612be1a7808"
}
```

**Interpretation (why this is a true positive, not a parser failure):** the finding is OZ's own
low-level helper `pub fn upgrade(e: &Env, new_wasm_hash: &BytesN<32>)` at `storage.rs:54`, whose
body only calls `e.deployer().update_current_contract(...)`. OpenZeppelin's doc-comment on that
function itself warns: *"IMPORTANT: This function lacks authorization checks and should only be
used in admin functions that implement their own authorization logic."* The finding was never
visible before E1 because the `mod.rs` parse error used to abort the scan before `storage.rs`
was reached; the pre-fix binary still reproduces that abort (exit 2, same error message) while
the fixed binary parses all three files. Scanning a library helper directory rather than a
deployable contract is expected to surface it.

**Verification:** the same binary also scans trait-only (`fn upgrade();`) and doc-comment-only
(`//! fn example();` in `/// ```rust` fences`) files without error. The fix is in `function_body()`
which now returns `None` for semicolon-terminated declarations when `parens == 0 && brackets == 0`,
and `extract_functions()` skips `None` bodies. Regression tests added:
`trait_method_declarations_do_not_require_an_opening_brace`,
`trait_declarations_skip_only_bodyless_methods`,
`doc_comment_examples_do_not_create_or_hide_functions`,
`nested_attributes_and_multiline_declarations_preserve_following_bodies`.

---

## 3. Proofgate's own vulnerable fixture (control)

**Command:**

```bash
guard scan \
  --baseline fixtures/vulnerable/baseline \
  --candidate fixtures/vulnerable/candidate \
  --format json
```

**Result: FAIL — 1 high finding (the demo runs the full six-finding variant).**

```json
{
  "schema_version": "guard-report/1",
  "tool_version": "0.1.0",
  "findings": [
    {
      "id": "upgrade-unprotected-1",
      "rule": "upgrade-unprotected",
      "severity": "high",
      "file": "lib.rs",
      "line": 24,
      "function": "upgrade",
      "message": "`upgrade` swaps the contract wasm without any `require_auth` in its body; anyone could upgrade this contract"
    }
  ],
  "summary": { "high": 1, "medium": 0, "low": 0, "files_scanned": 1 },
  "verdict": "fail",
  "report_digest": "1403e850e16d6854f610e2624ee2d9ce47b5f2b83f2cb1db3b6f49abb2c82d48"
}
```

**Interpretation:** the control case. When `require_auth` is removed from `upgrade`, the scanner
must catch it, and it does.

---

## 4. OpenZeppelin lazy-v1 → lazy-v2 (real breaking-change finding)

**Source:** same OpenZeppelin repository, `examples/upgradeable/lazy-v1` versus `lazy-v2`.

**Command:**

```bash
guard scan --baseline <repo>/lazy-v1 --candidate <repo>/lazy-v2 --format json
```

**Result: one medium finding, verdict `pass` (medium does not block).**

```json
{
  "schema_version": "guard-report/1",
  "tool_version": "0.1.0",
  "findings": [
    {
      "id": "entrypoint-signature-changed-1",
      "rule": "entrypoint-signature-changed",
      "severity": "medium",
      "file": "src/contract.rs",
      "line": 39,
      "function": "set_score",
      "message": "`set_score` takes 3 parameters in the baseline and 4 in the candidate"
    }
  ],
  "summary": { "high": 0, "medium": 1, "low": 0, "files_scanned": 2 },
  "verdict": "pass",
  "report_digest": "fab0733acb0bd9563fa3cd869291cf70974606236befd4c9d8faead92b32878c"
}
```

**Interpretation:** this is a real API break, not an invented vulnerability: v1 exposes
`set_score(env, user, points)`, while v2 exposes `set_score(env, user, points, level)`.
Existing callers using the v1 signature must change. The report is in
`docs/field-reports/oz-lazy-v1-to-v2.json`.

**Parser improvement produced by this scan:** the first run also flagged removal of
`__constructor`. That was a false positive because constructors do not run during an upgrade.
The scanner now ignores `__constructor` for upgrade compatibility, with a regression test.
The output above is the corrected rerun, not a hand-edited result.

## Summary

| Scan | Result | What it demonstrates |
| --- | --- | --- |
| SDF upgradeable example (old→new) | PASS, 0 findings | Append-only upgrades are not false-positived |
| OpenZeppelin lazy-v1 | PASS, 0 findings | Audited code scans clean |
| OpenZeppelin lazy-v1 → lazy-v2 | 1 medium finding | Real public-signature break detected |
| OpenZeppelin `contract-utils/upgradeable` (pinned `c7e9cc8…`, E1 re-scan) | Parses cleanly; 1 high finding | Bodyless trait declarations no longer abort the scan; the finding is a true positive in OZ's own auth-less low-level `upgrade` helper |
| Own vulnerable fixture | FAIL, high finding | Removal of `require_auth` is caught |

**What this does NOT show:** a real-world vulnerability found in someone else's deployed contract.
We have not audited third-party mainnet contracts, and we do not claim to have. The value
proposition is the on-chain enforcement layer, not a claim of having found bugs in OZ or SDF code.

**Reproduce any of these:** clone the named repos, run the commands above with a `guard` binary
built from this repo (`cargo build --release -p guard`).
