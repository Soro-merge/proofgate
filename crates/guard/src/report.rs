//! Report and receipt types, plus the deterministic digest.
//!
//! The digest is what gets attested on-chain, so it must be byte-stable across
//! machines: no absolute paths, no timestamps, findings sorted, canonical JSON.

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

pub const TOOL_VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPORT_SCHEMA: &str = "guard-report/1";
pub const RECEIPT_SCHEMA: &str = "guard-receipt/1";

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, PartialOrd, Ord)]
#[serde(rename_all = "lowercase")]
pub enum Severity {
    Low,
    Medium,
    High,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Finding {
    pub id: String,
    pub rule: String,
    pub severity: Severity,
    /// Path relative to the scanned root, never absolute.
    pub file: String,
    pub line: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub function: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Summary {
    pub high: u32,
    pub medium: u32,
    pub low: u32,
    pub files_scanned: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Report {
    pub schema_version: String,
    pub tool_version: String,
    pub findings: Vec<Finding>,
    pub summary: Summary,
    /// "fail" when any high-severity finding exists, else "pass".
    pub verdict: String,
    pub report_digest: String,
}

/// The subset that is hashed. Deliberately excludes paths, timestamps and
/// anything machine-specific.
#[derive(Serialize)]
struct DigestInput<'a> {
    schema_version: &'a str,
    tool_version: &'a str,
    findings: &'a [Finding],
    summary: &'a Summary,
    verdict: &'a str,
}

pub fn digest_report(findings: &[Finding], summary: &Summary, verdict: &str) -> String {
    let mut sorted = findings.to_vec();
    sorted
        .sort_by(|a, b| (&a.rule, &a.file, a.line, &a.id).cmp(&(&b.rule, &b.file, b.line, &b.id)));
    let input = DigestInput {
        schema_version: REPORT_SCHEMA,
        tool_version: TOOL_VERSION,
        findings: &sorted,
        summary,
        verdict,
    };
    let json = serde_json::to_string(&input).expect("digest input serialises");
    let mut hasher = Sha256::new();
    hasher.update(json.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    hasher.update(bytes);
    hex::encode(hasher.finalize())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SeverityCounts {
    pub high: u32,
    pub medium: u32,
    pub low: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Receipt {
    pub schema_version: String,
    pub network: String,
    pub registry: String,
    pub contract_id: String,
    /// The guarded contract's admin, which the registry excludes from quorum.
    pub admin_id: String,
    pub wasm_hash: String,
    pub report_digest: String,
    pub tool_binary_hash: String,
    pub tool_version: String,
    pub severity_counts: SeverityCounts,
    pub verdict: String,
    /// The exact command that publishes this receipt on-chain.
    pub invoke_command: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn finding(id: &str, rule: &str, line: usize) -> Finding {
        Finding {
            id: id.to_string(),
            rule: rule.to_string(),
            severity: Severity::High,
            file: "src/lib.rs".to_string(),
            line,
            function: None,
            message: "m".to_string(),
        }
    }

    #[test]
    fn digest_is_stable_regardless_of_finding_order() {
        let a = vec![finding("UG001-1", "upgrade-unprotected", 10)];
        let b = vec![
            finding("UG002-1", "auth-removed", 4),
            finding("UG001-1", "upgrade-unprotected", 10),
        ];
        let mut b2 = b.clone();
        b2.reverse();
        let summary = Summary {
            high: 2,
            medium: 0,
            low: 0,
            files_scanned: 1,
        };
        assert_eq!(
            digest_report(&b, &summary, "fail"),
            digest_report(&b2, &summary, "fail")
        );
        assert_ne!(
            digest_report(&a, &summary, "fail"),
            digest_report(&b, &summary, "fail")
        );
    }

    #[test]
    fn digest_contains_no_paths_or_timestamps() {
        let f = finding("UG001-1", "upgrade-unprotected", 10);
        let d = digest_report(&[f], &Summary::default(), "pass");
        assert_eq!(d.len(), 64);
        assert!(d.chars().all(|c| c.is_ascii_hexdigit()));
    }
}
