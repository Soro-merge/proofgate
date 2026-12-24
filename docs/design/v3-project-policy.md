# Proofgate 3.0 -- Project-aware analysis and CI-native policy reporting

Status: **COMPLETE** (started 2026-12-23, released 2026-12-24). This document is the shared
contract for the v3.0 phase (roadmap items E15-E20). It is written before the code; every claim
here became true only when the corresponding verification evidence existed. The evidence is
recorded in `docs/verification/v3-project-policy.md` (local runs, ci 51632363857, Proofgate Demo
51632363801 attempt 2, Pages 51632363924, release 51633569544 with 12 assets and `latest` =
`v3.0.0`, and live-site checks).

## 1. Why v3.0

Proofgate 2.0 proved policy-as-code, SARIF 2.1.0 for scans and a CI-native gate. Real
maintainer repositories still expose five gaps that v3.0 closes:

- **Authorisation delegated to helpers is misread.** The scanner only looks for
  `require_auth` in the same function body, so the very common pattern
  `pub fn upgrade(...) { admin::require_admin(&env, &admin); update_current_contract(...) }`
  is flagged as `upgrade-unprotected`, and moving auth into a helper looks like
  `auth-removed`. v3.0 resolves authorisation across helper calls in the whole source tree.
- **Test-only code is scanned as production code.** `#[cfg(test)] mod tests { ... }`
  (and `src/tests.rs`) can contain auth-less swap helpers or reordered `DataKey` enums that
  produce bogus findings. v3.0 excludes test-only items and files.
- **Same-arity ABI type changes are missed.** `pay(Address, i128)` becoming
  `pay(Address, u64)` has the same parameter count, so it passes unnoticed. v3.0 adds
  `entrypoint-type-changed`.
- **Policy results cannot be surfaced in code scanning or step summaries, and editors
  cannot validate `proofgate.json`.** v3.0 adds a policy SARIF document (with waived
  findings as SARIF suppressions and wasm changes as results), a Markdown step summary,
  `guard policy init`, an optional `$schema` config field, and published JSON Schemas.
- **The dashboard and composite action lag behind.** Dashboard v3 renders the new bundles
  and policy artifacts; action v3 uploads the policy SARIF + summary and exposes their paths.

Nothing in v3.0 changes the on-chain contracts, the submitted v1.0.0 tag, the prebuilt wasms,
or the historical v1 evidence. v3.0 is additive; the CLI version becomes `3.0.0` (reports and
receipts bind `tool_version`, so v3 report digests differ from v2; v1/v2 receipts keep
verifying with their matching binary). The `proofgate-policy/1`, `guard-report/1`,
`proofgate-policy-report/1` and `guard-receipt/1` schema identifiers stay the same; the only
config change is an optional `$schema` metadata field.

## 2. Scope and acceptance criteria

| ID | Item | Acceptance criteria (all must be evidenced) |
| --- | --- | --- |
| E15 | Scanner v3 analysis | (a) intra-tree transitive auth resolution through helper calls across files for `upgrade-unprotected`, `auth-removed`, `auth-added`; (b) reachability-aware `upgrade-unprotected` (public entry -> ... -> swap call without any auth-enforcing function on the path; unreferenced private swap helpers stay flagged); (c) `#[cfg(test)]` / `#[cfg(all(test, ...))]` items and test-only files excluded with line numbers preserved; (d) new rule `entrypoint-type-changed` (medium) for same-arity parameter type or return type changes; (e) vulnerable fixture still exactly 6 findings (4 high, 2 medium, exit 1), remediated still 0 (exit 0); rule catalogue is 10 rules; (f) new fixtures `fixtures/auth-helper` (0 findings, exit 0) and `fixtures/type-break` (2 medium `entrypoint-type-changed`, scan exit 0); unit tests cover every branch, determinism and negative cases. |
| E16 | Policy reporting v3 | `guard policy check` accepts `--format text\|json\|sarif\|markdown`, `--sarif-out <file>` (policy SARIF 2.1.0 written whenever set or `--format sarif`) and `--summary-out <file>` (Markdown step summary written whenever set). Unknown format exits 2. Policy SARIF: deterministic, 20-rule catalogue (10 scan rules then 10 wasm rules, stable `ruleIndex`), effective findings as results, waived findings as results with `suppressions`, ignored findings omitted, wasm changes as results, run properties carry policy verdict/digest/thresholds. Markdown summary renders verdict, counts, failures, effective/waived findings table, wasm table when evaluated and digest. Config accepts optional non-empty `$schema` string; other unknown fields still rejected. New `guard policy init [--out <file, default proofgate.json>] [--force]` writes a valid starter config, refuses to overwrite without `--force` (exit 2), creates parent dirs, exit 0. Existing outputs/digests are unchanged except `tool_version` binding. Unit tests cover every branch. |
| E17 | JSON Schemas + validator | `schemas/policy.schema.json`, `schemas/report.schema.json`, `schemas/policy-report.schema.json`, `schemas/receipt.schema.json` (JSON Schema 2020-12, strict `additionalProperties: false`, matching Rust validation). `scripts/validate-schemas.py` uses the real `jsonschema` package (Draft 2020-12) to check every schema, `examples/policy/*.json` (now with `$schema`), `docs/demo/report.json` and `docs/demo/receipt.json`, and with `--data-dir <dir>` every `report.json`, `policy-report.json`, `receipt.json` and policy config found under a built dashboard data directory. Exit 0 on success, 1 on validation failure, 2 on missing dependency. Script is deterministic and runs in CI. |
| E18 | Action v3 + workflows | Composite action adds outputs `policy-sarif-path` and `policy-summary-path`; when `config` is set it runs `guard policy check` with `--out policy-report.json --sarif-out policy-report.sarif --summary-out policy-summary.md`, appends the summary to `$GITHUB_STEP_SUMMARY` (when set), uploads `policy-report.sarif` + `policy-summary.md` + `policy-report.json` in the `<artifact-name>-policy` artifact, and enforces the policy exit code as before. `ci.yml`: schema validation step, updated rule counts, new smoke checks (auth-helper, type-break, policy SARIF + summary, policy init). `proofgate-demo.yml`: policy pass/fail jobs assert the new outputs and artifact files; downloaded-release job exercises the same. `pages.yml` triggers on `schemas/**`. All workflows remain valid YAML and pass `bash -n` on run blocks; real runs green on GitHub. |
| E19 | Dashboard v3 | `scripts/build-site.py` emits schema `proofgate-dashboard/3`, `TODAY = "2026-12-23"`, 13 real bundles (10 existing + `scan-auth-helper`, `scan-entrypoint-type-changed`, `policy-entrypoint-type-changed`), policy bundles also carrying `policy-report.sarif` and `policy-summary.md`; `schemas/` copied to `<out>/schemas/`. Frontend `site/app.js` accepts manifest `/3`, rule reference lists all 10 scan rules, artifact labels include `Policy SARIF 2.1.0` and `Policy summary (Markdown)`; all existing behaviour intact. Verified with a headless-Chromium Playwright suite against the real local build (zero console/page errors), fresh screenshots in `docs/media/dashboard-*.png`, and a regenerated self-contained `docs/tour/dashboard-onboarding.html` (real screenshots, numbered callouts, Back/Next/arrows, zero network requests) verified from `file://`. Live site serves `/3`, 13 bundles and `/schemas/policy.schema.json` HTTP 200 after deploy. |
| E20 | Version 3.0.0, docs, release | `guard 3.0.0`; `CHANGELOG.md`, README, FEATURE-GUIDE, EXTENDING, `docs/tour/onboarding.md`, `docs/demo/*` regenerated with 3.0.0, design doc complete, `docs/verification/v3-project-policy.md` with real outputs/runs/live checks. Tag `v3.0.0` after CI green; release workflow green (12 assets, `latest` = v3.0.0); downloaded Linux binary passes the composite-action release-binary job after rerun. Hackathon `ROADMAP.md` (section 9 V3), `06-build/AUDIT.md` and `06-build/progress.md` updated with actual run IDs. E7/E9 remain externally blocked and unchanged. |

## 3. CLI contract (v3.0.0)

### 3.1 `guard scan` -- analysis changes

#### 3.1.1 Test-only code exclusion

Applied in `scan::read_sources` before function/enum extraction:

- `.rs` files under any directory component named `tests` are skipped.
- `.rs` files whose file name is `tests.rs` or `test.rs` are skipped (documented convention).
- Items in remaining files annotated with a test-only `cfg` attribute are blanked out
  (replaced by spaces, preserving newlines so every reported line number stays exact):
  `#[cfg(test)]` and `#[cfg(all(test, ...))]` (whitespace-insensitive, following
  attributes/visibility skipped, through the item's closing `}` or `;`). `#[cfg(any(test, ...))]`
  and `#[cfg(not(test))]` are NOT test-only and remain scanned.
- `files_scanned` counts only the production `.rs` files that remain.

#### 3.1.2 Authorisation resolution across helper calls

For each tree (candidate, and baseline when given) the scanner builds a name-based call
graph from every extracted function body (identifier immediately followed by `(` after
optional whitespace; `helper(...)`, `Self::helper(...)`, `auth::helper(...)` all yield
`helper`; keywords/control flow never match a defined function name).

- A function is **auth-enforcing** when its body directly contains `require_auth`
  (which includes `require_auth_for_args`) or calls a helper name such that
  *every* function with that name in the same tree is auth-enforcing. This is a least
  fixpoint (cycles without a direct auth check never become auth-enforcing).
  If a called name is defined more than once in the tree, it only counts when all
  definitions are auth-enforcing (conservative for security).
- Entry-point diff checks use the resolved booleans:
  baseline auth-enforcing and candidate not -> `auth-removed` (high);
  baseline not and candidate auth-enforcing -> `auth-added` (medium).
- `upgrade-unprotected` (candidate tree only; no baseline required): a function containing
  `update_current_contract` is **protected** when it is auth-enforcing or every call path
  from a public function to it passes through an auth-enforcing function. It is reported
  (high) when either (a) it is reachable from a public function over a path on which every
  function, including the start and the swap caller, is not auth-enforcing, or (b) it has
  no incoming call from any other function and is not auth-enforcing (unreferenced private
  helper: kept conservative, still flagged). Finding line/file/function is the swap-calling
  function; the message names the public entry point for case (a) when it differs, and
  names the unreferenced case for (b). Direct public `upgrade` without auth keeps the
  existing message text.
- Limits (documented, never hidden): source-level heuristic, no control-flow or conditional
  analysis; calls are resolved by function name across the tree (no module path or type
  resolution, no trait/generic resolution, no macros); external helpers are not visible.

#### 3.1.3 Rule catalogue (10 rules, catalogue order = SARIF `ruleIndex`)

| # | Rule id | Default severity | Change |
| --- | --- | --- | --- |
| 0 | `upgrade-unprotected` | high | v3 semantics (helper + reachability aware) |
| 1 | `auth-removed` | high | v3 semantics (helper aware) |
| 2 | `auth-added` | medium | v3 semantics (helper aware) |
| 3 | `storage-key-drift` | high | unchanged |
| 4 | `storage-key-type-changed` | high | unchanged |
| 5 | `entrypoint-removed` | medium | unchanged |
| 6 | `entrypoint-visibility-changed` | medium | unchanged |
| 7 | `entrypoint-signature-changed` | medium | parameter count only, unchanged |
| 8 | `enum-variant-drift` | medium | unchanged |
| 9 | `entrypoint-type-changed` | medium | **new**: public entry point present in both trees with the same parameter count but a changed normalised parameter type list, or a changed normalised return type (ignores whitespace; `self` receivers normalised; `where` clauses and attributes normalised away; only compared when both sides are `pub`). Message names the entry point and shows the old -> new parameter type list and/or return type. |

New fixtures:

- `fixtures/auth-helper/baseline/src/lib.rs`: `Vault` with `pub fn upgrade(env, admin, new_wasm_hash)`
  (direct `admin.require_auth()` + `update_current_contract`) and `pub fn set_fee(env, admin, fee)`
  (direct `admin.require_auth()`).
- `fixtures/auth-helper/candidate/src/lib.rs`: same entry points delegating to
  `auth::require_admin(&env, &admin)` (helper in `src/auth.rs` holding `admin.require_auth()`),
  plus a `#[cfg(test)] mod tests` block containing an auth-less `pub fn upgrade` calling
  `update_current_contract` and a reordered `DataKey` enum as cfg(test) canaries.
  Expected: baseline 1 file, candidate 2 files, 0 findings, verdict `pass`, exit 0.
- `fixtures/type-break/baseline/src/lib.rs`: `Ledger` with `pub fn pay(env, to, amount: i128)`
  (`to.require_auth()`), `pub fn tally(env, step: u32) -> i128`;
  `fixtures/type-break/candidate/src/lib.rs`: `pay` amount `u64`, `tally` returns `u64`
  (auth unchanged). Expected: exactly 2 findings `entrypoint-type-changed-1` (pay at its
  candidate line) and `entrypoint-type-changed-2` (tally), both medium, verdict `pass`
  (no high findings), exit 0.

Existing fixture outputs remain: vulnerable = 6 findings (4 high, 2 medium, exit 1),
remediated = 0 findings (exit 0). Digests change only because `tool_version` is 3.0.0.

### 3.2 `guard policy check` additions and `guard policy init`

```
guard policy check --config <proofgate.json> --candidate <dir> [--baseline <dir>]
                   [--baseline-wasm <a.wasm> --candidate-wasm <b.wasm>]
                   [--format text|json|sarif|markdown] [--out <policy-report.json>]
                   [--sarif-out <policy-report.sarif>] [--summary-out <policy-summary.md>]
                   [--today YYYY-MM-DD]
guard policy init [--out <proofgate.json>] [--force]
```

- `--format` default `text`; unknown value -> exit 2.
- `--out` still always writes the JSON policy report (`proofgate-policy-report/1`).
- `--sarif-out <file>` writes the policy SARIF document; `--format sarif` prints the same
  document to stdout. Files end with a newline; stderr notes `policy sarif written to <path>`
  and `policy summary written to <path>`.
- `--summary-out <file>` writes the Markdown summary; `--format markdown` prints it to stdout.
- Exit codes unchanged: 0 pass, 1 fail, 2 usage/IO/config error. `--today` unchanged.
- Config: optional `"$schema"` string (must be non-empty when present) is accepted and
  ignored semantically; not part of `policy_digest`; every other unknown field is still
  rejected. `examples/policy/strict.json` and `examples/policy/waiver-demo.json` gain
  `"$schema": "https://soro-merge.github.io/proofgate/schemas/policy.schema.json"`.
- `guard policy init`: writes a pretty-printed starter config with trailing newline:
  `$schema` (Pages URL above), `schema_version: "proofgate-policy/1"`, `fail_on: "medium"`,
  `rules: {}`, `wasm: { "fail_on": "high" }`, `waivers: []`. Default `--out proofgate.json`.
  Refuses to overwrite an existing file unless `--force` (clear error, exit 2). Creates
  parent directories. Prints `policy config written to <path>` and exits 0. The generated
  file must be accepted by the policy validator and by `policy.schema.json`.

### 3.3 Policy SARIF 2.1.0 document

Deterministic document (`$schema` schemastore URL, `version: "2.1.0"`, one run):

- `tool.driver`: `name: "Proofgate guard"`, `version: <TOOL_VERSION>`, `informationUri`,
  `rules`: **20 entries** in fixed order -- scan rules 0-9 from `sarif::RULES` (including
  `entrypoint-type-changed` at index 9), then wasm rules 10-19:
  `wasm-entrypoint-removed` (high), `wasm-entrypoint-signature-changed` (high),
  `wasm-entrypoint-added` (low), `wasm-type-removed` (high), `wasm-type-changed` (high),
  `wasm-type-extended` (low), `wasm-type-added` (low), `wasm-event-removed` (high),
  `wasm-event-changed` (high), `wasm-event-added` (low). Each rule has `id`, `name`,
  `shortDescription.text`, `fullDescription.text`, `helpUri`, `defaultConfiguration.level`
  (`high` -> error, `medium` -> warning, `low` -> note) and `properties.tags`
  (`["security", "soroban-upgrade"]`). Wasm rules are listed even when no wasm gate ran, so
  `ruleIndex` values are stable.
- `automationDetails.id`: `"guard-policy/"`.
- `runs[0].properties`: `schema_version` (`"proofgate-policy-sarif/1"`),
  `policy_schema_version`, `policy_verdict`, `policy_digest`, `fail_on`, `wasm_fail_on`,
  `evaluated_on`, `effective_count`, `waived_count`, `ignored_count`, `wasm_change_count`.
- `results`, in this deterministic order:
  1. Effective scan findings, sorted by `(rule, file, line, id)`: `ruleId`, `ruleIndex`
     (0-9), `level`, `message.text`, `locations[0].physicalLocation` (`artifactLocation.uri`
     relative file + `region.startLine`), `partialFingerprints["proofgateFindingId/v1"] =
     finding.id`, `properties { findingId, severity, policy: "effective" }`.
  2. Waived scan findings, sorted by `(rule, file, line, id)`: same as above plus
     `suppressions: [{ "kind": "external", "status": "accepted", "justification": <reason> }]`
     and `properties { findingId, severity, policy: "waived", waiverIndex, expires }`
     (`expires` is string or null). No `suppressions` key on other results.
  3. Wasm changes (only when the wasm gate ran), sorted by `(rule, subject, message)`:
     `ruleId`, `ruleIndex` (10-19), `level`, `message.text` =
     `` `<subject>`: <message> `` (change.message already describes the change; do not
     duplicate a leading subject silently -- exact format recorded in verification),
     `locations: [{ "logicalLocations": [{ "fullyQualifiedName": <subject> }] }]`,
     `partialFingerprints["proofgateWasmChangeId/v1"] = change.id`,
     `properties { wasmChangeId, severity, policy: "wasm" }`.
- Ignored findings (`rules: off`) are omitted from SARIF results (count still in run props).
- No timestamps, absolute paths or machine data; same report + same `--today` => identical bytes.

### 3.4 Policy Markdown summary

GFM text, ends with newline, deterministic. Shape:

```
# Proofgate policy check: FAIL

**Policy digest:** `<policy_digest>`
**Evaluated on:** `<evaluated_on>` | **Fail on:** `<fail_on>` | **Wasm fail on:** `<wasm_fail_on>` | **Tool:** guard `<tool_version>`

| Effective high | Effective medium | Effective low | Waived | Ignored | Wasm high | Wasm medium | Wasm low |
| --- | --- | --- | --- | --- | --- | --- | --- |
| ... | ... | ... | ... | ... | ... | ... | ... |

## Failures
- <failure string>            (omitted or "None." when pass -- exact text in verification)

## Effective findings
| Rule | Severity | Location | Function | Message |
| --- | --- | --- | --- | --- |
... or a single "No effective findings." line

## Waived findings
| Rule | Severity | Location | Function | Reason | Expires |
... or "No waived findings."

## Wasm interface diff
(only when wasm evaluated: verdict + change count + table Rule | Severity | Subject | Message,
or "No wasm interface changes.")

## Unused / expired waivers
(only when non-empty: bullet list)

## Ignored findings
Count line only (no table).
```

Verdict heading is `PASS` or `FAIL`. Pipe characters in cell text are escaped `\|`.

### 3.5 JSON Schemas

- `schemas/policy.schema.json` (`$id` = `https://soro-merge.github.io/proofgate/schemas/policy.schema.json`):
  strict object matching section 3.2 (`additionalProperties: false`), required
  `schema_version`, rule/property enumerations over the 10 rule ids, `waiver.reason`
  pattern requiring a non-whitespace character, line minimum 1, `expires` pattern
  `^\d{4}-\d{2}-\d{2}$` (real-calendar validation remains in the CLI).
- `schemas/report.schema.json`: strict `guard-report/1` report (findings/summary/verdict/digest).
- `schemas/policy-report.schema.json`: strict `proofgate-policy-report/1` including
  waived/ignored findings, waiver refs, counts, nullable wasm diff (`anyOf` object/null),
  with `$defs` for shared finding/change shapes.
- `schemas/receipt.schema.json`: strict `guard-receipt/1` receipt.
- All four schemas are themselves valid Draft 2020-12 schemas; the validator script
  `scripts/validate-schemas.py` checks that with `jsonschema` and validates the committed
  examples/demo artifacts (plus `--data-dir` artifacts when given).

## 4. Dashboard v3 contract

- `scripts/build-site.py`: `DASHBOARD_SCHEMA = "proofgate-dashboard/3"`, `TODAY = "2026-12-23"`,
  `RULE_IDS` has 10 entries, copies `schemas/` to `<out>/schemas/`.
- 13 bundles (same manifest shape as v2 plus artifact roles for policy output):

| Bundle id | Kind | Source | Expected |
| --- | --- | --- | --- |
| `vulnerable-fixture` | scan | fixtures/vulnerable | fail, 6 findings (4 high, 2 medium), SARIF 10 rules / 6 results |
| `remediated-fixture` | scan | fixtures/remediated | pass, 0 findings, SARIF 10 rules / 0 results |
| `remediated-attestation` | attestation | fixtures/remediated + candidate.wasm | pass, offline receipt + verify |
| `tampered-receipt` | verify-mismatch | tampered receipt | mismatch exit 1 |
| `wasm-registry-upgrade` | wasm-diff | registry.wasm -> registry-timelock.wasm | pass, 7 low |
| `wasm-guarded-doc-only` | wasm-diff | guarded.wasm -> candidate.wasm | pass, 0 |
| `wasm-registry-downgrade` | wasm-diff | registry-timelock.wasm -> registry.wasm | fail, 7 high |
| `scan-auth-helper` | scan | fixtures/auth-helper | pass, 0 findings, read-only note about helper auth resolution + cfg(test) exclusion |
| `scan-entrypoint-type-changed` | scan | fixtures/type-break | pass, 2 medium `entrypoint-type-changed`, SARIF 2 results |
| `policy-strict-vulnerable` | policy | fixtures/vulnerable + strict.json | fail, 6 effective findings (4 high, 2 medium); policy SARIF 6 results no suppressions |
| `policy-remediated-pass` | policy | fixtures/remediated + wasm gate | pass, 0 effective, wasm pass; policy SARIF 0 results |
| `policy-waiver-demo` | policy | fixtures/vulnerable + waiver-demo.json | fail, 5 effective + 1 waived; policy SARIF 6 results with 1 suppression |
| `policy-entrypoint-type-changed` | policy | fixtures/type-break + strict.json | fail, 2 effective medium; policy SARIF 2 results |

- Policy bundles carry artifacts `policy-report` (JSON), `policy-config` (JSON),
  `policy-sarif` (`policy-report.sarif`, label `Policy SARIF 2.1.0`), `policy-summary`
  (`policy-summary.md`, label `Policy summary (Markdown)`). `build-site.py` asserts the
  SARIF structure and suppression/result counts.
- `site/app.js`: accepts manifest `proofgate-dashboard/3`; static rule catalogue adds
  `entrypoint-type-changed` (10 rules shown in Rule reference); artifact role labels add
  the two new roles; existing search/filter/sort/detail/policy/wasm/attestation/copy
  behaviour intact. No backend, no writes, CSP unchanged.
- Verified with Playwright headless Chrome against the real local build; fresh screenshots
  `docs/media/dashboard-{home,tampered,scan-sarif,policy-strict,policy-waiver,policy-pass,policy-type-break}.png`;
  tour `docs/tour/dashboard-onboarding.html` regenerated (11 steps, 7 embedded PNGs,
  Back/Next/arrows/dots, self-contained from `file://`, zero network).

## 5. Composite action v3 contract

- New outputs: `policy-sarif-path` (path to `policy-report.sarif`) and `policy-summary-path`
  (path to `policy-summary.md`), empty/not set without `config`. All v2 inputs/outputs kept.
- Policy step runs `guard policy check --config ... --format json --out policy-report.json
  --sarif-out policy-report.sarif --summary-out policy-summary.md` plus the wasm pair when
  both wasm inputs are set; one-sided wasm input still fails with `::error` and exit 2.
- When `GITHUB_STEP_SUMMARY` is set, the Markdown summary is appended to it.
- `<artifact-name>-policy` artifact includes `policy-report.json`, `policy-report.sarif`,
  `policy-summary.md` (uploaded even when the policy fails).
- Final enforcement unchanged (scan exit != 0 or policy exit != 0 fails the action).

Workflow updates:

- `ci.yml`: install `jsonschema` and run `scripts/validate-schemas.py --data-dir <built data>`
  after the site build; SARIF smoke expects 10 rules; new smoke checks for auth-helper
  (exit 0, 0 findings), type-break (exit 0, 2 medium `entrypoint-type-changed`), strict
  policy on type-break (exit 1, 2 medium), policy SARIF structure (20 rules; waiver-demo
  has 1 suppression; summary contains PASS/FAIL), and `guard policy init` round-trip.
- `proofgate-demo.yml`: policy pass/fail jobs assert new outputs, summary text, artifact
  files, policy SARIF content; downloaded-release job exercises v3 outputs.
- `pages.yml`: add `schemas/**` to trigger paths.

## 6. Release and documentation

- `guard` version `3.0.0`; `CHANGELOG.md` v3.0.0 entry; README release table; FEATURE-GUIDE;
  EXTENDING; `docs/tour/onboarding.md` transcripts recorded from 3.0.0; `docs/demo/report.json`
  and `docs/demo/receipt.json` regenerated with 3.0.0; this design doc marked COMPLETE only
  after release; `docs/verification/v3-project-policy.md` records every real command output,
  hash, CI/release run ID, Pages deploy and live check; hackathon `ROADMAP.md` section 9,
  `06-build/AUDIT.md` and `06-build/progress.md` updated with actual run IDs.
- Tag `v3.0.0` pushed after CI green on the release commit; release workflow produces the
  12 assets and `v3.0.0` becomes `latest`; the `Proofgate Demo` download-release job is
  re-run (bootstrap race: before the release exists it downloads v2.0.0 and fails on v3
  flags, expected and documented) and passes against v3.0.0.
- Live dashboard after Pages deploy: manifest `proofgate-dashboard/3`, 13 bundles,
  `tool_version 3.0.0`, `/schemas/policy.schema.json` HTTP 200.

## 7. Out of scope (explicitly not claimed)

- No wasm storage-layout recovery, no control-flow/data-flow analysis, no module-path or
  type/trait/generic/macro resolution for auth helpers; name-based resolution across the
  tree is documented as a heuristic (ambiguity is conservative: a call only counts when
  every same-named definition enforces auth).
- No automatic SARIF upload inside the composite action (callers wire
  `github/codeql-action/upload-sarif`); the action writes the files and paths.
- No on-chain policy/waiver enforcement, no mainnet deployment, no hosted write service.
- No new on-chain contract code; no change to v1.0.0 tag/release, prebuilt wasms, testnet
  evidence, DoraHacks submission or recorded media.
- E7 (external adoption) and E9 (Drips Wave approval) remain externally blocked.
