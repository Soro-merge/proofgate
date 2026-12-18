# Extending Proofgate

This guide shows how a contributor adds a new check, a new output format, or integrates the
on-chain policy with a different registry design.

## Architecture Overview

```
crates/guard/
  src/
    main.rs        # CLI entry point (scan / attest / verify)
    scan.rs        # Source-level diffing (baseline vs candidate)
    report.rs      # Report struct, deterministic digest
    chain.rs       # Attestation receipt + on-chain broadcast + verification
    report.rs      # Shared types (Finding, Report, Receipt, Digest)
```

Each module is independent; adding a check touches only `scan.rs` and its tests.

---

## Adding a New Check

### 1. Define the rule ID and severity

In `scan.rs`, pick a unique rule ID (e.g., `enum-variant-drift`, `storage-key-drift`) and a
`Severity` (`High`, `Medium`, `Low`).

### 2. Implement the detection logic

Add a function in `scan.rs` that takes the baseline and candidate `SourceFile` lists and returns
`Vec<Finding>`. Follow the existing pattern:

```rust
fn check_my_new_rule(base: &[SourceFile], cand: &[SourceFile]) -> Vec<Finding> {
    let mut findings = Vec::new();
    for cfile in cand {
        let bfile = base.iter().find(|b| b.rel == cfile.rel);
        if let Some(bfile) = bfile {
            // compare bfile and cfile for your property
            if violation {
                findings.push(Finding {
                    id: format!("my-new-rule-{}", next_id("my-new-rule")),
                    rule: "my-new-rule".to_string(),
                    severity: Severity::High,
                    file: cfile.rel.clone(),
                    line: offending_line,
                    function: Some(fn_name),
                    message: format!("...explanation..."),
                });
            }
        }
    }
    findings
}
```

### 3. Register the check

In `scan::scan()`, call your function and extend the `findings` vector:

```rust
findings.extend(check_my_new_rule(base, cand));
```

### 4. Write tests

In `scan.rs` test module, add:
- A positive case: baseline + candidate that triggers the finding
- A negative case: candidate that does NOT trigger it
- A golden digest test: run scan twice, assert digests match

```rust
#[test]
fn my_new_rule_triggers_on_violation() { ... }
#[test]
fn my_new_rule_does_not_fire_on_clean_code() { ... }
#[test]
fn my_new_rule_digest_is_stable() { ... }
```

### 5. Run the test suite

```bash
cargo test -p guard my_new_rule
cargo test -p guard --lib
```

---

## Adding a New Output Format

### 1. Add the format variant

In `main.rs`, the `Scan` command has a `--format` argument. Add your format to the match:

```rust
match format.as_str() {
    "text" => print_text(&report),
    "json" => println!("{}", serde_json::to_string_pretty(&report)?),
    "sarif" => println!("{}", sarif::to_string(&report)?),
    _ => bail!("unknown format: {}", format),
}
```

### 2. Implement the formatter

Create `crates/guard/src/sarif.rs` (or similar) with a `to_string(report: &Report) -> Result<String>`
function that emits SARIF 2.1.0. Reuse `Finding` fields: `rule` → `ruleId`, `severity` → `level`,
`file`+`line` → `locations[].physicalLocation`.

### 3. Add golden test

In `scan.rs` or a new test file, assert the output parses as valid SARIF and contains expected fields.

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

- `#![deny(missing_docs)]` on all public items (add to `crates/guard/src/lib.rs` and contract `lib.rs`)
- No `unwrap` in library code; use `anyhow::Context` with `bail!`
- Findings sorted by `(rule, file, line, id)` before digest
- No absolute paths, timestamps, or machine-specific data in digests
- `anyhow` for errors, `thiserror` not needed (small crate)

---

## Questions?

Open an issue or start a discussion on GitHub. The maintainers review every PR and value
contributions of any size — a single check, a typo fix, a test case, or a full policy redesign.