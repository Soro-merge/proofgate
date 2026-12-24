# Extending Proofgate

This guide shows how a contributor adds a new scanner rule, a new output
format, a new policy schema feature, a new dashboard bundle, or integrates the
on-chain policy with a different registry design.

## Architecture Overview

```
crates/guard/
  src/
    main.rs        # CLI entry point (scan / policy check / policy init / attest / verify / wasm)
    scan.rs        # Source-level diffing (baseline vs candidate) + the 10 rules
    report.rs      # Shared types, the deterministic digest, the receipt schema
    sarif.rs       # SARIF 2.1.0 rendering + the 10-rule scan catalogue and 10-rule wasm catalogue
    policy.rs      # proofgate-policy/1 validation, evaluation, proofgate-policy-report/1, Markdown summary, init
    wasm.rs        # contractspecv0 decoding, interface diffing
    chain.rs       # Receipt building, broadcast and recompute verification
```

Each module is independent; adding a scanner check touches `scan.rs`,
`sarif.rs` (catalogue) and its tests. The binary crate is `main.rs`; there is
no separate `crates/guard/src/lib.rs`.

---

## Adding a New Scanner Rule

### 1. Define the rule ID and severity

Pick a unique rule ID (e.g. `enum-variant-drift`, `storage-key-drift`) and a
`Severity` (`High`, `Medium`, `Low`). The documented catalogue order lives in
`crates/guard/src/sarif.rs` (`RULES`); decide where your rule sits.

### 2. Implement the detection logic

Add the check inside `scan()` in `scan.rs`, following the existing inline
pattern. `next("rule-id")` allocates the finding number and `finding(...)`
builds the record:

```rust
for file in &cand {
    for f in &file.functions {
        if /* your violation condition */ {
            let n = next("my-new-rule");
            findings.push(finding(
                "my-new-rule",
                n,
                Severity::High,
                &file.rel,
                f.line,
                Some(&f.name),
                format!("...explanation..."),
            ));
        }
    }
}
```

For a baseline comparison, iterate the baseline `SourceFile` values, find the
candidate file with the same relative path, and compare their `functions` or
`enums`. Keep new checks independent of other rules and do not flag
backward-compatible additions (appended entry points / end-appended enum
variants are deliberately compatible).

### 3. Add the rule to the SARIF catalogue

In `crates/guard/src/sarif.rs`, append a `RuleMeta` to `RULES` with the id,
default severity, `short_description` and `full_description`. The catalogue is
ordered; `ruleIndex` in every SARIF result is the index into this table, and
`policy.rs` uses `sarif::is_known_rule()` to validate policy rule ids — so a
rule missing from `RULES` cannot be waived or overridden. The policy SARIF
document (`render_policy`) lists the 10 scan rules at index 0–9 followed by the
10 wasm rules from `WASM_RULES` at index 10–19, so adding a scan rule shifts
the wasm rule indexes — update `scripts/build-site.py`'s policy SARIF
assertions and the CI smoke checks deliberately.

### 4. Write tests

In the `scan.rs` test module, add:
- A positive case: baseline + candidate that triggers the finding
- A negative case: candidate that does NOT trigger it
- A golden digest test: run scan twice, assert digests match

Check fixture expectations too: `scripts/build-site.py` asserts the vulnerable
pair yields exactly 6 findings, the remediated pair 0, the auth-helper pair 0
and the type-break pair 2 medium `entrypoint-type-changed`, and `ci.yml` smoke
checks assert SARIF result counts (10 rules, 6 results on the vulnerable pair).
If your rule changes those fixtures' outputs, update the asserted numbers in
`scripts/build-site.py` **and** the CI smoke checks in `.github/workflows/ci.yml`
deliberately — never silently.

```rust
#[test]
fn my_new_rule_triggers_on_violation() { ... }
#[test]
fn my_new_rule_does_not_fire_on_clean_code() { ... }
#[test]
fn my_new_rule_digest_is_stable() { ... }
```

### 5. Update the dashboard rule reference

The dashboard home page has a static rule list: the `RULE_CATALOGUE` array at
the top of `site/app.js` (id, default severity, one-line description)
rendered in the collapsible "Rule reference" table. Add your rule there,
keeping it in catalogue order. Also update `RULE_IDS` in `scripts/build-site.py` (used to
validate SARIF `ruleId`s during dashboard builds).

### 6. Run the test suite

```bash
cargo test -p guard my_new_rule
cargo test -p guard
```

---

## Adding a New Output Format

`guard scan` already ships `text`, `json` and `sarif`; `policy check` ships
`text`, `json`, `sarif` and `markdown` (v3); `wasm inspect` and `wasm diff`
ship `text` + `json`. To add another format:

1. Add the format to the `--format` match in `main.rs` and to the
   `matches!(format.as_str(), ...)` guard — unknown formats must keep exiting
   `2` with a clear message.
2. Implement the formatter in its own module (see `sarif.rs` for the pattern:
   a `render(report: &Report) -> Result<String>` function). Reuse `Finding`
   fields; keep output deterministic (no timestamps, no absolute paths).
3. Add a golden test asserting the output parses and contains expected fields
   (see the `sarif.rs` tests).
4. If the format is a document others consume (like SARIF), decide explicitly
   whether the composite action should produce/upload it — changing
   `.github/actions/proofgate/action.yml` and `proofgate-demo.yml` assertions
   is part of the change.

---

## Extending the Policy Schemas

The policy config (`proofgate-policy/1`) and report
(`proofgate-policy-report/1`) live in `crates/guard/src/policy.rs`:

1. **Bump the schema string.** Change `POLICY_SCHEMA` /
   `POLICY_REPORT_SCHEMA` (e.g. to `proofgate-policy/2`). Old configs are then
   rejected with a clear "unsupported policy schema_version" error — that is
   the intended migration path.
2. **Update validation.** Config structs use `#[serde(deny_unknown_fields)]`;
   add new fields with explicit `#[serde(default = ...)]` and validate them in
   `validate_config()` (bad values → `bail!` → exit `2`, never a panic). Keep
   waiver matching semantics explicit: `rule`/`file` always, `function`/`line`
   only when present, expiry via `expires < evaluated_on`.
3. **Update the digest.** If new report fields change the outcome, add them to
   `DigestInput` so `policy_digest` covers them. Keep date-only fields
   (`evaluated_on`) **out** of the digest so the same outcome digests
   identically on any day.
4. **Add tests.** `policy.rs` has a test per branch: validation rejections,
   thresholds, rule overrides, waiver matching/expiry/unused, wasm gate,
   digest determinism (`digest_is_deterministic_independent_of_today_and_changes_with_outcome`),
   report shape. Add one for every new branch.
5. **Update examples and docs.** Add or adjust a config under
   `examples/policy/`, then update `docs/FEATURE-GUIDE.md` (section 5) and the
   dashboard rule/policy references if user-facing text changes. Note that
   `scripts/build-site.py` asserts policy bundle outcomes — update those
   assertions with the new behaviour.

---

## Adding a Dashboard Bundle

Dashboard bundles are produced by `scripts/build-site.py` (manifest schema
`proofgate-dashboard/2`). To add one:

1. **Run the real CLI.** Add a builder following the existing pattern
   (`policy_bundle()` for policy, the inline loops for scan/wasm/attestation).
   Never fabricate outputs: every artifact must come from a real `guard` run
   via `Guard.run(args, expect_exit, label)`.
2. **Assert outputs.** Assert the expected exit code, verdict, counts and any
   structure you depend on (the script already does this for SARIF version,
   driver version, rule ids, results count, and policy outcomes). A wrong
   build must fail, not publish.
3. **Write artifacts + manifest.** Use `artifact(out_dir, rel_path, role,
   label)` for each file (it records role, path, sha256, bytes) and append a
   bundle dict with `id`, `title`, `kind`, `summary`, `notes`, `commands`,
   `artifacts`, `results`. Pass `--today` for date-sensitive runs so artifacts
   stay reproducible.
4. **Render it.** If the bundle needs a new `kind` or artifact role, update
   `site/app.js` (`KIND_ORDER`, kind labels, `ROLE_LABELS`, and the
   kind-specific renderer registry) so the detail view knows how to display
   it. Unknown kinds/roles degrade to a raw view, but a proper renderer is the
   contract.
5. **Verify locally.** `python scripts/build-site.py --guard
   target/release/guard --out public`, then `python -m http.server -d public
   8000` and click through the new bundle. `ci.yml` runs the generator as a
   check; `pages.yml` deploys on push to `main`.

---

## Integrating a Different Registry Design

The on-chain policy is split into two contracts:

1. **Registry** (`contracts/registry`): stores attestations, computes quorum, enforces allowlist
2. **Guarded** (`contracts/guarded`): wraps `update_current_contract` with a `upgrade_allowed()` call

To change the policy (e.g., M-of-N quorum, time-weighted delay, revocation):

### 1. Modify the Registry

Edit `contracts/registry/src/lib.rs`:
- Change `MAX_ATTESTERS` and quorum logic in `upgrade_allowed()`
- Add `revoke()` if you want retraction
- Add `admin_id` to receipt if you need to bind admin at attestation time

### 2. Modify the Guarded Contract

Edit `contracts/guarded/src/lib.rs`:
- Adjust `min_quorum` default or make it configurable
- Change delay semantics (e.g., wall-clock time via `env.ledger().timestamp()`)

### 3. Update the CLI

In `chain.rs`:
- Update `build_receipt()` to include new fields (`revoked`, `policy_version`, etc.)
- Update `verify()` to check new fields
- Update `broadcast()` invoke command if registry interface changed

### 4. Run the full test suite

```bash
cargo test --workspace
cd contracts/registry && cargo test && cd ../..
cd contracts/guarded && cargo test && cd ../..
cd crates/guard && cargo test && cd ../..
```

Note: report digests and receipts bind `tool_version` and `tool_binary_hash`.
Any contract or CLI change that alters digests invalidates old receipts by
design — call this out in the PR and the changelog.

---

## Adding Tests and CI Checks

- Unit tests live next to the code (`#[cfg(test)]` modules in each
  `crates/guard/src/*.rs` module; contract tests in each `contracts/*` crate).
- `cargo test --workspace` runs everything; `ci.yml` runs fmt, clippy
  (`-D warnings`), the full test suite, contract builds, the policy/SARIF
  smoke checks, the dashboard generator and the demo (twice: prebuilt binary
  and clean `cargo run` fallback).
- To add a CI check, extend the relevant step in `.github/workflows/ci.yml`
  or add a job to `proofgate-demo.yml` (consumer/composite-action assertions).
  Assert real values (exit codes, verdicts, counts, digests) — the existing
  jobs are the pattern.
- Keep the honesty rules: never assert a CI run ID or release asset that does
  not exist yet; record pending verification in
  `docs/verification/v3-project-policy.md` (or the matching evidence doc) until
  the run exists.

---

## Contributor Workflow

1. Fork, branch, implement one check/format/policy change
2. Run `cargo fmt --all -- --check && cargo clippy --workspace --all-targets -- -D warnings && cargo test --workspace`
3. Ensure CI passes (push to fork, check Actions tab)
4. Open PR with:
   - What the change does
   - Which finding/format/policy it adds
   - Test output showing new tests pass
   - Note if any README/docs updates needed

---

## Code Style

- `#![deny(missing_docs)]` is enabled in `crates/guard/src/main.rs`; document new public CLI items.
  Do not enable it on Soroban contracts because their macros generate undocumented items.
- Avoid `unwrap` on user-controlled CLI input; use `anyhow::Context` and `bail!`. Contract storage
  invariants may use `unwrap` where failure is intentional and covered by a test.
- Findings sorted by `(rule, file, line, id)` before digest
- No absolute paths, timestamps, or machine-specific data in digests
- `anyhow` for errors, `thiserror` not needed (small crate)

---

## Questions?

Open an issue or start a discussion on GitHub. The maintainers review every PR and value
contributions of any size — a single check, a typo fix, a test case, or a full policy redesign.