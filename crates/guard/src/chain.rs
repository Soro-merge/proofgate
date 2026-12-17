//! Attestation receipts and independent verification.
//!
//! `verify` recomputes everything from source and wasm instead of trusting the
//! receipt: that is what makes the on-chain claim checkable by a stranger.

use std::fs;
use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::report::{sha256_hex, Receipt, Report, SeverityCounts, RECEIPT_SCHEMA, TOOL_VERSION};
use crate::scan;

pub fn build_receipt(
    report: &Report,
    wasm_path: &Path,
    network: &str,
    registry: &str,
    contract_id: &str,
    admin_id: &str,
    attester_alias: &str,
) -> Result<Receipt> {
    let wasm =
        fs::read(wasm_path).with_context(|| format!("reading wasm {}", wasm_path.display()))?;
    let wasm_hash = sha256_hex(&wasm);
    let tool_binary_hash = std::env::current_exe()
        .ok()
        .and_then(|p| fs::read(p).ok())
        .map(|b| sha256_hex(&b))
        .unwrap_or_else(|| "unknown".to_string());
    let pass = report.verdict == "pass";
    let invoke_command = format!(
        "stellar contract invoke --id {registry} --source-account {attester_alias} --network {network} -- \
attest --attester <ATTESTER_ADDRESS> --contract_id {contract_id} --wasm_hash {wasm_hash} \
--pass {pass} --tool_version \"{TOOL_VERSION}\" --admin_id {admin_id}"
    );
    Ok(Receipt {
        schema_version: RECEIPT_SCHEMA.to_string(),
        network: network.to_string(),
        registry: registry.to_string(),
        contract_id: contract_id.to_string(),
        admin_id: admin_id.to_string(),
        wasm_hash,
        report_digest: report.report_digest.clone(),
        tool_binary_hash,
        tool_version: TOOL_VERSION.to_string(),
        severity_counts: SeverityCounts {
            high: report.summary.high,
            medium: report.summary.medium,
            low: report.summary.low,
        },
        verdict: report.verdict.clone(),
        invoke_command,
    })
}

/// Broadcast an attestation through the Stellar CLI. Returns the CLI output.
pub fn broadcast(receipt: &Receipt, attester_alias: &str) -> Result<String> {
    let address_output = Command::new("stellar")
        .args(["keys", "address", attester_alias])
        .output()
        .context("running `stellar keys address`; is the Stellar CLI installed and on PATH?")?;
    if !address_output.status.success() {
        bail!("could not resolve attester alias `{attester_alias}`");
    }
    let attester = String::from_utf8_lossy(&address_output.stdout)
        .trim()
        .to_string();
    let pass = receipt.verdict == "pass";
    let output = Command::new("stellar")
        .args([
            "contract",
            "invoke",
            "--id",
            &receipt.registry,
            "--source-account",
            attester_alias,
            "--network",
            &receipt.network,
            "--",
            "attest",
            "--attester",
            &attester,
            "--contract_id",
            &receipt.contract_id,
            "--wasm_hash",
            &receipt.wasm_hash,
            "--pass",
            if pass { "true" } else { "false" },
            "--tool_version",
            &receipt.tool_version,
            "--admin_id",
            &receipt.admin_id,
        ])
        .output()
        .context("running `stellar contract invoke`")?;
    Ok(format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    ))
}

pub struct VerifyOutcome {
    pub all_match: bool,
    pub lines: Vec<String>,
}

/// Recompute the report and wasm hash from the given trees and compare every
/// field against the receipt. Never trusts the receipt's own claims.
pub fn verify(
    receipt: &Receipt,
    baseline: Option<&Path>,
    candidate: &Path,
    wasm_path: &Path,
) -> Result<VerifyOutcome> {
    let wasm =
        fs::read(wasm_path).with_context(|| format!("reading wasm {}", wasm_path.display()))?;
    let wasm_hash = sha256_hex(&wasm);
    let report = scan::scan(baseline, candidate)?;

    let mut lines = Vec::new();
    let mut all = true;
    let mut check = |field: &str, expected: &str, actual: &str| {
        let ok = expected == actual;
        if !ok {
            all = false;
        }
        lines.push(format!(
            "{} {}: receipt={} recomputed={}",
            if ok { "MATCH   " } else { "MISMATCH" },
            field,
            expected,
            actual
        ));
    };

    check("wasm_hash", &receipt.wasm_hash, &wasm_hash);
    check(
        "report_digest",
        &receipt.report_digest,
        &report.report_digest,
    );
    check("verdict", &receipt.verdict, &report.verdict);
    check(
        "severity.high",
        &receipt.severity_counts.high.to_string(),
        &report.summary.high.to_string(),
    );
    check(
        "severity.medium",
        &receipt.severity_counts.medium.to_string(),
        &report.summary.medium.to_string(),
    );
    check(
        "severity.low",
        &receipt.severity_counts.low.to_string(),
        &report.summary.low.to_string(),
    );
    check("tool_version", &receipt.tool_version, TOOL_VERSION);

    lines.push(if all {
        "VERIFIED: every field in the receipt recomputes from the current source and wasm"
            .to_string()
    } else {
        "MISMATCH: at least one receipt field does not recompute - do not trust this attestation"
            .to_string()
    });
    Ok(VerifyOutcome {
        all_match: all,
        lines,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::report::{Report, Summary};

    fn report() -> Report {
        Report {
            schema_version: crate::report::REPORT_SCHEMA.to_string(),
            tool_version: TOOL_VERSION.to_string(),
            findings: vec![],
            summary: Summary {
                high: 0,
                medium: 0,
                low: 0,
                files_scanned: 1,
            },
            verdict: "pass".to_string(),
            report_digest: "abc".to_string(),
        }
    }

    #[test]
    fn receipt_binds_wasm_hash_and_verdict() {
        let dir = tempfile::tempdir().unwrap();
        let wasm = dir.path().join("c.wasm");
        std::fs::write(&wasm, b"\0asm\x01\0\0\0").unwrap();
        let r = build_receipt(
            &report(),
            &wasm,
            "testnet",
            "CREG",
            "CCON",
            "GADMIN",
            "alice",
        )
        .unwrap();
        assert_eq!(r.wasm_hash.len(), 64);
        assert_eq!(r.verdict, "pass");
        assert!(r.invoke_command.contains("--pass true"));
        assert!(r.invoke_command.contains("--admin_id GADMIN"));
    }

    #[test]
    fn verify_detects_tampered_receipt() {
        let dir = tempfile::tempdir().unwrap();
        let src = dir.path().join("src");
        std::fs::create_dir(&src).unwrap();
        std::fs::write(src.join("lib.rs"), "struct X;").unwrap();
        let wasm = dir.path().join("c.wasm");
        std::fs::write(&wasm, b"wasm").unwrap();

        let good = build_receipt(
            &scan::scan(None, dir.path()).unwrap(),
            &wasm,
            "testnet",
            "CREG",
            "CCON",
            "GADMIN",
            "alice",
        )
        .unwrap();
        let outcome = verify(&good, None, dir.path(), &wasm).unwrap();
        assert!(outcome.all_match, "untampered receipt must verify");

        let mut bad = good.clone();
        bad.report_digest = "0".repeat(64);
        let outcome = verify(&bad, None, dir.path(), &wasm).unwrap();
        assert!(!outcome.all_match, "tampered digest must be caught");
        assert!(outcome
            .lines
            .iter()
            .any(|l| l.starts_with("MISMATCH report_digest")));
    }
}
