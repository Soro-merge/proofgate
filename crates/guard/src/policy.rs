//! Policy-as-code evaluation (`guard policy check`).
//!
//! A reviewed `proofgate.json` (schema `proofgate-policy/1`) sets the fail
//! threshold, per-rule `off`/severity overrides, expiring waivers with mandatory
//! reasons and an optional wasm interface gate. The output report
//! (`proofgate-policy-report/1`) carries a deterministic `policy_digest` that
//! excludes the evaluation date.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::report::{sha256_hex, Finding, Severity, TOOL_VERSION};
use crate::sarif;
use crate::scan;
use crate::wasm::{self, InterfaceChange, WasmDiff};

/// Policy configuration schema identifier.
pub const POLICY_SCHEMA: &str = "proofgate-policy/1";
/// Policy report schema identifier.
pub const POLICY_REPORT_SCHEMA: &str = "proofgate-policy-report/1";
/// Canonical `$schema` URL for policy configuration files.
pub const POLICY_SCHEMA_URL: &str =
    "https://soro-merge.github.io/proofgate/schemas/policy.schema.json";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct PolicyConfig {
    #[serde(rename = "$schema", default)]
    schema: Option<String>,
    schema_version: String,
    #[serde(default = "default_fail_on")]
    fail_on: String,
    #[serde(default)]
    rules: BTreeMap<String, String>,
    #[serde(default)]
    wasm: Option<WasmConfig>,
    #[serde(default)]
    waivers: Vec<WaiverConfig>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WasmConfig {
    #[serde(default)]
    fail_on: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct WaiverConfig {
    rule: String,
    file: String,
    reason: String,
    #[serde(default)]
    function: Option<String>,
    #[serde(default)]
    line: Option<usize>,
    #[serde(default)]
    expires: Option<String>,
}

fn default_fail_on() -> String {
    "high".to_string()
}

#[derive(Debug, Clone)]
struct ValidatedWaiver {
    rule: String,
    file: String,
    function: Option<String>,
    line: Option<usize>,
    reason: String,
    expires: Option<String>,
}

#[derive(Debug, Clone)]
struct ValidatedPolicy {
    fail_on: String,
    fail_on_sev: Severity,
    rules: BTreeMap<String, Option<Severity>>,
    wasm_fail_on: String,
    wasm_fail_on_sev: Severity,
    waivers: Vec<ValidatedWaiver>,
}

fn parse_threshold(value: &str) -> Option<Severity> {
    match value {
        "low" => Some(Severity::Low),
        "medium" => Some(Severity::Medium),
        "high" => Some(Severity::High),
        _ => None,
    }
}

fn severity_rank(severity: &Severity) -> u8 {
    match severity {
        Severity::Low => 0,
        Severity::Medium => 1,
        Severity::High => 2,
    }
}

/// True when `value` is a real calendar date in `YYYY-MM-DD` form.
pub fn valid_date(value: &str) -> bool {
    let bytes = value.as_bytes();
    if bytes.len() != 10 {
        return false;
    }
    if bytes[4] != b'-' || bytes[7] != b'-' {
        return false;
    }
    let digits = |range: std::ops::Range<usize>| -> Option<u32> {
        let mut n = 0u32;
        for &b in &bytes[range] {
            if !b.is_ascii_digit() {
                return None;
            }
            n = n * 10 + (b - b'0') as u32;
        }
        Some(n)
    };
    let Some(year) = digits(0..4) else {
        return false;
    };
    let Some(month) = digits(5..7) else {
        return false;
    };
    let Some(day) = digits(8..10) else {
        return false;
    };
    if year == 0 || !(1..=12).contains(&month) || day == 0 {
        return false;
    }
    let leap = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let max_day = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return false,
    };
    day <= max_day
}

/// Current UTC date as `YYYY-MM-DD`, computed without external date crates.
fn today_utc() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let days = (secs / 86_400) as i64;
    let (year, month, day) = civil_from_days(days);
    format!("{year:04}-{month:02}-{day:02}")
}

/// Convert days since 1970-01-01 to a proleptic Gregorian calendar date.
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    let year = if month <= 2 { y + 1 } else { y };
    (year, month, day)
}

fn validate_config(config: &PolicyConfig) -> Result<ValidatedPolicy> {
    if let Some(schema) = &config.schema {
        if schema.trim().is_empty() {
            bail!("`$schema` must not be empty");
        }
    }
    if config.schema_version != POLICY_SCHEMA {
        bail!(
            "unsupported policy schema_version `{}`: expected `{}`",
            config.schema_version,
            POLICY_SCHEMA
        );
    }
    let Some(fail_on_sev) = parse_threshold(&config.fail_on) else {
        bail!(
            "invalid fail_on `{}`: expected one of low, medium, high",
            config.fail_on
        );
    };
    let mut rules = BTreeMap::new();
    for (rule, value) in &config.rules {
        if !sarif::is_known_rule(rule) {
            bail!("unknown rule id `{rule}` in `rules`");
        }
        let parsed = if value == "off" {
            None
        } else if let Some(sev) = parse_threshold(value) {
            Some(sev)
        } else {
            bail!(
                "invalid severity `{value}` for rule `{rule}`: expected off, low, medium or high"
            );
        };
        rules.insert(rule.clone(), parsed);
    }
    let (wasm_fail_on, wasm_fail_on_sev) = match &config.wasm {
        Some(w) => {
            let value = w.fail_on.as_deref().unwrap_or("high").to_string();
            let Some(sev) = parse_threshold(&value) else {
                bail!("invalid wasm.fail_on `{value}`: expected one of low, medium, high");
            };
            (value, sev)
        }
        None => ("high".to_string(), Severity::High),
    };
    let mut waivers = Vec::with_capacity(config.waivers.len());
    for (i, w) in config.waivers.iter().enumerate() {
        if !sarif::is_known_rule(&w.rule) {
            bail!("unknown rule id `{}` in waivers[{i}]", w.rule);
        }
        if w.file.trim().is_empty() {
            bail!("waivers[{i}] has an empty `file`");
        }
        if let Some(function) = &w.function {
            if function.trim().is_empty() {
                bail!("waivers[{i}] has an empty `function`");
            }
        }
        if w.reason.trim().is_empty() {
            bail!("waivers[{i}] has an empty `reason`; every waiver needs a reason");
        }
        if let Some(line) = w.line {
            if line == 0 {
                bail!("waivers[{i}] has `line: 0`; line numbers are 1-based and must be positive");
            }
        }
        if let Some(expires) = &w.expires {
            if !valid_date(expires) {
                bail!("waivers[{i}] has invalid `expires` `{expires}`: expected a real calendar date YYYY-MM-DD");
            }
        }
        waivers.push(ValidatedWaiver {
            rule: w.rule.clone(),
            file: w.file.clone(),
            function: w.function.clone(),
            line: w.line,
            reason: w.reason.clone(),
            expires: w.expires.clone(),
        });
    }
    Ok(ValidatedPolicy {
        fail_on: config.fail_on.clone(),
        fail_on_sev,
        rules,
        wasm_fail_on,
        wasm_fail_on_sev,
        waivers,
    })
}

fn load_config(path: &Path) -> Result<ValidatedPolicy> {
    let raw = fs::read_to_string(path)
        .with_context(|| format!("reading policy config {}", path.display()))?;
    let config: PolicyConfig = serde_json::from_str(&raw)
        .with_context(|| format!("parsing policy config {}", path.display()))?;
    validate_config(&config).with_context(|| format!("invalid policy config {}", path.display()))
}

/// A finding moved to `scan.waived` by an active waiver.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaivedFinding {
    /// The waived finding as produced by the scanner.
    pub finding: Finding,
    /// Zero-based index of the matching waiver in the policy's `waivers`.
    pub waiver_index: usize,
    /// Mandatory human-readable reason from the waiver.
    pub reason: String,
    /// Waiver expiry date, or `null` when the waiver does not expire.
    pub expires: Option<String>,
}

/// A finding moved to `scan.ignored` because its rule is `off`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IgnoredFinding {
    /// The ignored finding as produced by the scanner.
    pub finding: Finding,
    /// Why the finding was ignored.
    pub reason: String,
}

/// Reference to a waiver that matched nothing or has expired.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WaiverRef {
    /// Zero-based index of the waiver in the policy's `waivers`.
    pub waiver_index: usize,
    /// Rule id the waiver targets.
    pub rule: String,
    /// Relative file path the waiver targets.
    pub file: String,
    /// Waiver expiry date, or `null` when absent.
    pub expires: Option<String>,
}

/// Severity and waiver counts for the policy report.
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Counts {
    /// Effective high-severity findings.
    pub high: u32,
    /// Effective medium-severity findings.
    pub medium: u32,
    /// Effective low-severity findings.
    pub low: u32,
    /// Findings suppressed by active waivers.
    pub waived: u32,
    /// Findings ignored because their rule is `off`.
    pub ignored: u32,
    /// High-severity wasm interface changes.
    pub wasm_high: u32,
    /// Medium-severity wasm interface changes.
    pub wasm_medium: u32,
    /// Low-severity wasm interface changes.
    pub wasm_low: u32,
}

/// The scan portion of a policy report.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScanSection {
    /// Digest of the raw scan report before policy overrides.
    pub report_digest: String,
    /// Raw scan verdict before policy overrides.
    pub scan_verdict: String,
    /// Effective findings after rule overrides and waivers, sorted.
    pub findings: Vec<Finding>,
    /// Findings waived by active waivers, sorted by finding.
    pub waived: Vec<WaivedFinding>,
    /// Findings ignored because their rule is `off`, sorted by finding.
    pub ignored: Vec<IgnoredFinding>,
}

/// Policy evaluation report (`proofgate-policy-report/1`).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolicyReport {
    /// Always `proofgate-policy-report/1`.
    pub schema_version: String,
    /// Guard CLI version that produced the report.
    pub tool_version: String,
    /// Policy config schema that was evaluated.
    pub policy_schema_version: String,
    /// Evaluation date used for waiver expiry.
    pub evaluated_on: String,
    /// SHA-256 digest of the canonical policy outcome.
    pub policy_digest: String,
    /// `pass` or `fail`.
    pub verdict: String,
    /// Effective finding threshold.
    pub fail_on: String,
    /// Effective wasm change threshold.
    pub wasm_fail_on: String,
    /// Counts of effective, waived, ignored and wasm changes.
    pub counts: Counts,
    /// Scan results after policy evaluation.
    pub scan: ScanSection,
    /// Full wasm diff when wasm paths were supplied, else `null`.
    pub wasm: Option<WasmDiff>,
    /// Active waivers that matched no finding.
    pub unused_waivers: Vec<WaiverRef>,
    /// Waivers whose expiry is before `evaluated_on`.
    pub expired_waivers: Vec<WaiverRef>,
    /// Human-readable failure reasons; empty on pass.
    pub failures: Vec<String>,
}

#[derive(Serialize)]
struct DigestInput<'a> {
    schema_version: &'a str,
    tool_version: &'a str,
    policy_schema_version: &'a str,
    fail_on: &'a str,
    wasm_fail_on: &'a str,
    findings: &'a [Finding],
    waived: &'a [WaivedFinding],
    ignored: &'a [IgnoredFinding],
    wasm: &'a Option<WasmDiff>,
    verdict: &'a str,
}

fn cmp_finding(a: &Finding, b: &Finding) -> std::cmp::Ordering {
    (&a.rule, &a.file, a.line, &a.id).cmp(&(&b.rule, &b.file, b.line, &b.id))
}

fn waiver_matches(waiver: &ValidatedWaiver, finding: &Finding) -> bool {
    if waiver.rule != finding.rule || waiver.file != finding.file {
        return false;
    }
    if let Some(function) = &waiver.function {
        if finding.function.as_deref() != Some(function.as_str()) {
            return false;
        }
    }
    if let Some(line) = waiver.line {
        if finding.line != line {
            return false;
        }
    }
    true
}

/// Evaluate a policy config against a baseline/candidate pair and optional wasm
/// pair. `today` is `YYYY-MM-DD`; when `None` the current UTC date is used.
pub fn evaluate(
    config_path: &Path,
    baseline: Option<&Path>,
    candidate: &Path,
    baseline_wasm: Option<&Path>,
    candidate_wasm: Option<&Path>,
    today: Option<&str>,
) -> Result<PolicyReport> {
    if baseline_wasm.is_some() != candidate_wasm.is_some() {
        bail!("--baseline-wasm and --candidate-wasm must be given together or not at all");
    }
    let evaluated_on = match today {
        Some(value) => {
            if !valid_date(value) {
                bail!("invalid --today `{value}`: expected a real calendar date YYYY-MM-DD");
            }
            value.to_string()
        }
        None => today_utc(),
    };
    let policy = load_config(config_path)?;
    let report = scan::scan(baseline, candidate)?;

    let mut effective: Vec<Finding> = Vec::new();
    let mut ignored: Vec<IgnoredFinding> = Vec::new();
    for mut finding in report.findings.iter().cloned() {
        match policy.rules.get(&finding.rule) {
            Some(None) => ignored.push(IgnoredFinding {
                finding,
                reason: "rule disabled by policy".to_string(),
            }),
            Some(Some(severity)) => {
                finding.severity = severity.clone();
                effective.push(finding);
            }
            None => effective.push(finding),
        }
    }

    let mut remaining = effective;
    let mut waived: Vec<WaivedFinding> = Vec::new();
    let mut expired_waivers: Vec<WaiverRef> = Vec::new();
    let mut unused_waivers: Vec<WaiverRef> = Vec::new();
    for (index, waiver) in policy.waivers.iter().enumerate() {
        let expired = waiver
            .expires
            .as_deref()
            .map(|expires| expires < evaluated_on.as_str())
            .unwrap_or(false);
        if expired {
            expired_waivers.push(WaiverRef {
                waiver_index: index,
                rule: waiver.rule.clone(),
                file: waiver.file.clone(),
                expires: waiver.expires.clone(),
            });
            continue;
        }
        let mut matched = false;
        let mut still_remaining = Vec::new();
        for finding in remaining {
            if waiver_matches(waiver, &finding) {
                matched = true;
                waived.push(WaivedFinding {
                    finding,
                    waiver_index: index,
                    reason: waiver.reason.clone(),
                    expires: waiver.expires.clone(),
                });
            } else {
                still_remaining.push(finding);
            }
        }
        remaining = still_remaining;
        if !matched {
            unused_waivers.push(WaiverRef {
                waiver_index: index,
                rule: waiver.rule.clone(),
                file: waiver.file.clone(),
                expires: waiver.expires.clone(),
            });
        }
    }

    remaining.sort_by(cmp_finding);
    waived.sort_by(|a, b| cmp_finding(&a.finding, &b.finding));
    ignored.sort_by(|a, b| cmp_finding(&a.finding, &b.finding));

    let wasm_diff = match (baseline_wasm, candidate_wasm) {
        (Some(b), Some(c)) => Some(wasm::diff(b, c)?),
        _ => None,
    };

    let mut counts = Counts {
        waived: waived.len() as u32,
        ignored: ignored.len() as u32,
        ..Default::default()
    };
    for finding in &remaining {
        match finding.severity {
            Severity::High => counts.high += 1,
            Severity::Medium => counts.medium += 1,
            Severity::Low => counts.low += 1,
        }
    }
    if let Some(diff) = &wasm_diff {
        for change in &diff.changes {
            match change.severity {
                Severity::High => counts.wasm_high += 1,
                Severity::Medium => counts.wasm_medium += 1,
                Severity::Low => counts.wasm_low += 1,
            }
        }
    }

    let mut failures = Vec::new();
    let failing_findings = remaining
        .iter()
        .filter(|f| severity_rank(&f.severity) >= severity_rank(&policy.fail_on_sev))
        .count();
    if failing_findings > 0 {
        failures.push(format!(
            "{} finding(s) at or above fail_on={}",
            failing_findings, policy.fail_on
        ));
    }
    if let Some(diff) = &wasm_diff {
        let failing_changes = diff
            .changes
            .iter()
            .filter(|c| severity_rank(&c.severity) >= severity_rank(&policy.wasm_fail_on_sev))
            .count();
        if failing_changes > 0 {
            failures.push(format!(
                "{} wasm change(s) at or above wasm fail_on={}",
                failing_changes, policy.wasm_fail_on
            ));
        }
    }
    let verdict = if failures.is_empty() { "pass" } else { "fail" }.to_string();

    let digest_input = DigestInput {
        schema_version: POLICY_REPORT_SCHEMA,
        tool_version: TOOL_VERSION,
        policy_schema_version: POLICY_SCHEMA,
        fail_on: &policy.fail_on,
        wasm_fail_on: &policy.wasm_fail_on,
        findings: &remaining,
        waived: &waived,
        ignored: &ignored,
        wasm: &wasm_diff,
        verdict: &verdict,
    };
    let canonical =
        serde_json::to_string(&digest_input).context("serialising policy digest input")?;
    let policy_digest = sha256_hex(canonical.as_bytes());

    Ok(PolicyReport {
        schema_version: POLICY_REPORT_SCHEMA.to_string(),
        tool_version: TOOL_VERSION.to_string(),
        policy_schema_version: POLICY_SCHEMA.to_string(),
        evaluated_on,
        policy_digest,
        verdict,
        fail_on: policy.fail_on,
        wasm_fail_on: policy.wasm_fail_on,
        counts,
        scan: ScanSection {
            report_digest: report.report_digest,
            scan_verdict: report.verdict,
            findings: remaining,
            waived,
            ignored,
        },
        wasm: wasm_diff,
        unused_waivers,
        expired_waivers,
        failures,
    })
}

/// Render a policy report as human-readable text. Ends with `policy_digest:`
/// and `verdict:` lines.
pub fn render_text(report: &PolicyReport) -> String {
    let mut out = String::new();
    out.push_str(&format!(
        "policy check {} | fail_on={} wasm_fail_on={} | evaluated_on={}\n",
        report.schema_version, report.fail_on, report.wasm_fail_on, report.evaluated_on
    ));
    out.push_str(&format!(
        "counts: high={} medium={} low={} waived={} ignored={} wasm_high={} wasm_medium={} wasm_low={}\n",
        report.counts.high,
        report.counts.medium,
        report.counts.low,
        report.counts.waived,
        report.counts.ignored,
        report.counts.wasm_high,
        report.counts.wasm_medium,
        report.counts.wasm_low
    ));
    out.push_str(&format!(
        "scan: verdict={} report_digest={} findings={}\n",
        report.scan.scan_verdict,
        report.scan.report_digest,
        report.scan.findings.len()
    ));
    match &report.wasm {
        Some(diff) => out.push_str(&format!(
            "wasm: verdict={} changes={} baseline_sha256={} candidate_sha256={}\n",
            diff.verdict,
            diff.changes.len(),
            diff.baseline_sha256,
            diff.candidate_sha256
        )),
        None => out.push_str("wasm: not evaluated\n"),
    }
    if report.scan.findings.is_empty() {
        out.push_str("findings: none\n");
    } else {
        out.push_str("findings:\n");
        for f in &report.scan.findings {
            out.push_str(&format!(
                "  [{}] {} {}:{} {} - {}\n",
                f.id,
                f.rule,
                f.file,
                f.line,
                f.function.as_deref().unwrap_or(""),
                f.message
            ));
        }
    }
    if !report.scan.waived.is_empty() {
        out.push_str("waived:\n");
        for w in &report.scan.waived {
            out.push_str(&format!(
                "  [{}] {} {}:{} {} (waiver #{}; expires {}; reason: {})\n",
                w.finding.id,
                w.finding.rule,
                w.finding.file,
                w.finding.line,
                w.finding.function.as_deref().unwrap_or(""),
                w.waiver_index,
                w.expires.as_deref().unwrap_or("never"),
                w.reason
            ));
        }
    }
    for w in &report.unused_waivers {
        out.push_str(&format!(
            "unused_waiver: #{} {} {} (expires {})\n",
            w.waiver_index,
            w.rule,
            w.file,
            w.expires.as_deref().unwrap_or("never")
        ));
    }
    for w in &report.expired_waivers {
        out.push_str(&format!(
            "expired_waiver: #{} {} {} (expired {})\n",
            w.waiver_index,
            w.rule,
            w.file,
            w.expires.as_deref().unwrap_or("never")
        ));
    }
    if !report.failures.is_empty() {
        out.push_str("failures:\n");
        for failure in &report.failures {
            out.push_str(&format!("  - {failure}\n"));
        }
    }
    out.push_str(&format!("policy_digest: {}\n", report.policy_digest));
    out.push_str(&format!("verdict: {}\n", report.verdict));
    out
}

fn severity_label(severity: &Severity) -> &'static str {
    match severity {
        Severity::High => "high",
        Severity::Medium => "medium",
        Severity::Low => "low",
    }
}

fn md_cell(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '|' => out.push_str("\\|"),
            '\n' | '\r' => out.push(' '),
            c if c.is_ascii() => out.push(c),
            _ => out.push('?'),
        }
    }
    out
}

fn push_md_row(out: &mut String, cells: &[&str]) {
    out.push('|');
    for cell in cells {
        out.push(' ');
        out.push_str(&md_cell(cell));
        out.push_str(" |");
    }
    out.push('\n');
}

/// Render a policy report as a deterministic GitHub-flavoured Markdown summary.
///
/// Output is ASCII-only and ends with a newline. Pipe characters in cell text
/// are escaped as `\|` and newlines are replaced with spaces.
pub fn render_markdown(report: &PolicyReport) -> String {
    let mut out = String::new();
    let verdict = report.verdict.to_ascii_uppercase();
    out.push_str(&format!("# Proofgate policy check: {verdict}\n\n"));
    out.push_str(&format!(
        "**Policy digest:** `{}`\n",
        md_cell(&report.policy_digest)
    ));
    out.push_str(&format!(
        "**Evaluated on:** {} | **Fail on:** {} | **Wasm fail on:** {} | **Tool:** guard {}\n\n",
        md_cell(&report.evaluated_on),
        md_cell(&report.fail_on),
        md_cell(&report.wasm_fail_on),
        md_cell(&report.tool_version)
    ));

    push_md_row(
        &mut out,
        &[
            "Effective high",
            "Effective medium",
            "Effective low",
            "Waived",
            "Ignored",
            "Wasm high",
            "Wasm medium",
            "Wasm low",
        ],
    );
    push_md_row(&mut out, &["---"; 8]);
    let count_cells = [
        report.counts.high.to_string(),
        report.counts.medium.to_string(),
        report.counts.low.to_string(),
        report.counts.waived.to_string(),
        report.counts.ignored.to_string(),
        report.counts.wasm_high.to_string(),
        report.counts.wasm_medium.to_string(),
        report.counts.wasm_low.to_string(),
    ];
    let count_refs: Vec<&str> = count_cells.iter().map(|value| value.as_str()).collect();
    push_md_row(&mut out, &count_refs);
    out.push('\n');

    out.push_str("## Failures\n");
    if report.failures.is_empty() {
        out.push_str("No failures.\n\n");
    } else {
        for failure in &report.failures {
            out.push_str(&format!("- {}\n", md_cell(failure)));
        }
        out.push('\n');
    }

    out.push_str("## Effective findings\n");
    let mut findings: Vec<&Finding> = report.scan.findings.iter().collect();
    findings.sort_by(|a, b| cmp_finding(a, b));
    if findings.is_empty() {
        out.push_str("No effective findings.\n\n");
    } else {
        push_md_row(
            &mut out,
            &["Rule", "Severity", "Location", "Function", "Message"],
        );
        push_md_row(&mut out, &["---"; 5]);
        for finding in findings {
            let location = format!("{}:{}", finding.file, finding.line);
            push_md_row(
                &mut out,
                &[
                    &finding.rule,
                    severity_label(&finding.severity),
                    &location,
                    finding.function.as_deref().unwrap_or("-"),
                    &finding.message,
                ],
            );
        }
        out.push('\n');
    }

    out.push_str("## Waived findings\n");
    let mut waived: Vec<&WaivedFinding> = report.scan.waived.iter().collect();
    waived.sort_by(|a, b| cmp_finding(&a.finding, &b.finding));
    if waived.is_empty() {
        out.push_str("No waived findings.\n\n");
    } else {
        push_md_row(
            &mut out,
            &[
                "Rule", "Severity", "Location", "Function", "Reason", "Expires",
            ],
        );
        push_md_row(&mut out, &["---"; 6]);
        for waiver in waived {
            let finding = &waiver.finding;
            let location = format!("{}:{}", finding.file, finding.line);
            let expires = waiver.expires.as_deref().unwrap_or("never");
            push_md_row(
                &mut out,
                &[
                    &finding.rule,
                    severity_label(&finding.severity),
                    &location,
                    finding.function.as_deref().unwrap_or("-"),
                    &waiver.reason,
                    expires,
                ],
            );
        }
        out.push('\n');
    }

    if let Some(diff) = &report.wasm {
        out.push_str("## Wasm interface diff\n");
        out.push_str(&format!(
            "**Wasm verdict:** {} | **Changes:** {}\n\n",
            md_cell(&diff.verdict),
            diff.changes.len()
        ));
        let mut changes: Vec<&InterfaceChange> = diff.changes.iter().collect();
        changes.sort_by(|a, b| {
            (&a.rule, &a.subject, &a.message).cmp(&(&b.rule, &b.subject, &b.message))
        });
        if changes.is_empty() {
            out.push_str("No wasm interface changes.\n\n");
        } else {
            push_md_row(&mut out, &["Rule", "Severity", "Subject", "Message"]);
            push_md_row(&mut out, &["---"; 4]);
            for change in changes {
                push_md_row(
                    &mut out,
                    &[
                        &change.rule,
                        severity_label(&change.severity),
                        &change.subject,
                        &change.message,
                    ],
                );
            }
            out.push('\n');
        }
    }

    if !report.unused_waivers.is_empty() || !report.expired_waivers.is_empty() {
        out.push_str("## Unused / expired waivers\n");
        for waiver in &report.unused_waivers {
            out.push_str(&format!(
                "- Unused waiver #{}: rule {} file {} (expires {})\n",
                waiver.waiver_index,
                md_cell(&waiver.rule),
                md_cell(&waiver.file),
                md_cell(waiver.expires.as_deref().unwrap_or("never"))
            ));
        }
        for waiver in &report.expired_waivers {
            out.push_str(&format!(
                "- Expired waiver #{}: rule {} file {} (expired {})\n",
                waiver.waiver_index,
                md_cell(&waiver.rule),
                md_cell(&waiver.file),
                md_cell(waiver.expires.as_deref().unwrap_or("never"))
            ));
        }
        out.push('\n');
    }

    out.push_str("## Ignored findings\n");
    out.push_str(&format!(
        "Ignored findings: {} (rules turned off by policy).\n",
        report.scan.ignored.len()
    ));
    out
}

#[derive(Serialize)]
struct StarterPolicyConfig<'a> {
    #[serde(rename = "$schema")]
    schema: &'a str,
    schema_version: &'a str,
    fail_on: &'a str,
    rules: BTreeMap<String, String>,
    wasm: StarterWasmConfig<'a>,
    waivers: Vec<()>,
}

#[derive(Serialize)]
struct StarterWasmConfig<'a> {
    fail_on: &'a str,
}

/// Write a starter `proofgate-policy/1` config to `out`.
///
/// Creates parent directories and refuses to overwrite an existing file unless
/// `force` is true. The generated file is pretty-printed JSON with a trailing
/// newline and validates through [`load_config`].
pub fn init_config(out: &Path, force: bool) -> Result<()> {
    if out.exists() && !force {
        bail!(
            "policy config {} already exists; pass --force to overwrite it",
            out.display()
        );
    }
    if let Some(parent) = out.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)
                .with_context(|| format!("creating directory {}", parent.display()))?;
        }
    }
    let starter = StarterPolicyConfig {
        schema: POLICY_SCHEMA_URL,
        schema_version: POLICY_SCHEMA,
        fail_on: "medium",
        rules: BTreeMap::new(),
        wasm: StarterWasmConfig { fail_on: "high" },
        waivers: Vec::new(),
    };
    let mut text =
        serde_json::to_string_pretty(&starter).context("serialising starter policy config")?;
    text.push('\n');
    fs::write(out, text).with_context(|| format!("writing policy config {}", out.display()))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    const BASELINE: &str = r#"
enum DataKey { Admin, Registry, Delay }
impl C {
    pub fn upgrade(env: Env, hash: BytesN<32>) {
        admin.require_auth();
        env.deployer().update_current_contract(hash);
    }
    pub fn pay(env: Env, to: Address, amount: i128) {
        to.require_auth();
    }
    pub fn balance(env: Env, of: Address) -> i128 { let _ = of; 0 }
}
"#;

    struct Env {
        _dir: tempfile::TempDir,
        base: PathBuf,
        cand: PathBuf,
        config: PathBuf,
    }

    fn setup(candidate_src: &str, config_json: &str) -> Env {
        let dir = tempfile::tempdir().unwrap();
        let base = dir.path().join("base");
        let cand = dir.path().join("cand");
        std::fs::create_dir_all(base.join("src")).unwrap();
        std::fs::create_dir_all(cand.join("src")).unwrap();
        std::fs::write(base.join("src/lib.rs"), BASELINE).unwrap();
        std::fs::write(cand.join("src/lib.rs"), candidate_src).unwrap();
        let config = dir.path().join("policy.json");
        std::fs::write(&config, config_json).unwrap();
        Env {
            _dir: dir,
            base,
            cand,
            config,
        }
    }

    fn vulnerable() -> &'static str {
        // auth removed from upgrade + pay, balance removed, pay signature changed.
        r#"
impl C {
    pub fn upgrade(env: Env, hash: BytesN<32>) {
        env.deployer().update_current_contract(hash);
    }
    pub fn pay(env: Env, to: Address) {
        let _ = to;
    }
}
"#
    }

    fn config(body: &str) -> String {
        format!(r#"{{"schema_version":"proofgate-policy/1"{body}}}"#)
    }

    fn eval(env: &Env, today: Option<&str>) -> Result<PolicyReport> {
        evaluate(&env.config, Some(&env.base), &env.cand, None, None, today)
    }

    #[test]
    fn config_validation_rejects_bad_inputs() {
        let env = setup(BASELINE, "{}");
        let cases = [
            (
                r#"{"schema_version":"proofgate-policy/1","unknown":1}"#,
                "unknown field",
            ),
            (
                r#"{"schema_version":"proofgate-policy/2"}"#,
                "schema_version",
            ),
            (r#"{"fail_on":"high"}"#, "schema_version"),
            (
                r#"{"schema_version":"proofgate-policy/1","fail_on":"critical"}"#,
                "fail_on",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","rules":{"no-such":"low"}}"#,
                "unknown rule",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","rules":{"auth-added":"bogus"}}"#,
                "invalid severity",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","wasm":{"fail_on":"bogus"}}"#,
                "wasm.fail_on",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","wasm":{"other":1}}"#,
                "unknown field",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"no-such","file":"src/lib.rs","reason":"x"}]}"#,
                "unknown rule",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","file":"src/lib.rs"}]}"#,
                "reason",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"   "}]}"#,
                "empty `reason`",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"x","expires":"2026-02-30"}]}"#,
                "invalid `expires`",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"x","expires":"2026/01/01"}]}"#,
                "invalid `expires`",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"x","line":0}]}"#,
                "line: 0",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"x","bogus":1}]}"#,
                "unknown field",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","reason":"x"}]}"#,
                "file",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","$schema":""}"#,
                "`$schema` must not be empty",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","$schema":"   "}"#,
                "`$schema` must not be empty",
            ),
            (
                r#"{"schema_version":"proofgate-policy/1","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"x","function":"   "}]}"#,
                "empty `function`",
            ),
        ];
        for (json, needle) in cases {
            std::fs::write(&env.config, json).unwrap();
            let err = eval(&env, Some("2026-12-22")).unwrap_err();
            let msg = format!("{err:#}");
            assert!(
                msg.contains(needle),
                "config {json} should fail with `{needle}`, got: {msg}"
            );
        }
    }

    #[test]
    fn wasm_paths_must_be_given_together() {
        let env = setup(BASELINE, &config(""));
        let err = evaluate(
            &env.config,
            Some(&env.base),
            &env.cand,
            Some(Path::new("a.wasm")),
            None,
            Some("2026-12-22"),
        )
        .unwrap_err();
        assert!(format!("{err:#}").contains("must be given together"));
    }

    #[test]
    fn invalid_today_is_rejected() {
        let env = setup(BASELINE, &config(""));
        let err = eval(&env, Some("2026-13-01")).unwrap_err();
        assert!(format!("{err:#}").contains("invalid --today"));
    }

    #[test]
    fn valid_dates_and_today() {
        assert!(valid_date("2026-12-22"));
        assert!(valid_date("2028-02-29"));
        assert!(!valid_date("2027-02-29"));
        assert!(!valid_date("2026-04-31"));
        assert!(!valid_date("2026-00-10"));
        assert!(!valid_date("26-12-22"));
        let today = today_utc();
        assert!(valid_date(&today), "computed UTC date {today}");
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(civil_from_days(19_000), (2022, 1, 8));
    }

    #[test]
    fn fail_on_thresholds_low_medium_high() {
        // Candidate differs only by a signature change (one medium finding).
        let cand = r#"
#[contracttype]
enum DataKey { Admin, Registry, Delay }
impl C {
    pub fn upgrade(env: Env, hash: BytesN<32>) {
        admin.require_auth();
        env.deployer().update_current_contract(hash);
    }
    pub fn pay(env: Env, to: Address, amount: i128) { to.require_auth(); }
    pub fn balance(env: Env, of: Address) -> i128 { let _ = of; 0 }
    pub fn extra(env: Env) { let _ = env; }
}
"#;
        let cand_medium = cand.replace(
            "pub fn pay(env: Env, to: Address, amount: i128) { to.require_auth(); }",
            "pub fn pay(env: Env, to: Address) { to.require_auth(); }",
        );
        let env = setup(&cand_medium, &config(r#","fail_on":"medium""#));
        let fail_medium = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(fail_medium.verdict, "fail");
        assert_eq!(
            fail_medium.failures,
            vec!["1 finding(s) at or above fail_on=medium"]
        );
        assert_eq!(fail_medium.counts.medium, 1);

        std::fs::write(&env.config, config(r#","fail_on":"high""#)).unwrap();
        let pass_high = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(pass_high.verdict, "pass");
        assert!(pass_high.failures.is_empty());

        // Lower the finding to low via a rule override, then fail_on=low trips
        // while fail_on=medium passes.
        std::fs::write(
            &env.config,
            config(r#","fail_on":"medium","rules":{"entrypoint-signature-changed":"low"}"#),
        )
        .unwrap();
        let pass_lowered = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(pass_lowered.verdict, "pass");
        assert_eq!(pass_lowered.counts.low, 1);

        std::fs::write(
            &env.config,
            config(r#","fail_on":"low","rules":{"entrypoint-signature-changed":"low"}"#),
        )
        .unwrap();
        let fail_low = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(fail_low.verdict, "fail");
        assert_eq!(
            fail_low.failures,
            vec!["1 finding(s) at or above fail_on=low"]
        );
    }

    #[test]
    fn rule_off_moves_findings_to_ignored() {
        let env = setup(
            vulnerable(),
            &config(
                r#","fail_on":"low","rules":{"upgrade-unprotected":"off","auth-removed":"off","entrypoint-removed":"off","entrypoint-signature-changed":"off"}"#,
            ),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.verdict, "pass");
        assert!(r.scan.findings.is_empty());
        assert_eq!(r.scan.ignored.len(), 5);
        assert_eq!(r.counts.ignored, 5);
        assert_eq!(r.counts.high, 0);
        assert_eq!(r.scan.ignored[0].reason, "rule disabled by policy");
    }

    #[test]
    fn rule_severity_overrides_raise_and_lower() {
        let env = setup(
            vulnerable(),
            &config(r#","fail_on":"medium","rules":{"upgrade-unprotected":"low"}"#),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.verdict, "fail");
        assert_eq!(r.counts.high, 2, "two auth-removed findings stay high");
        assert_eq!(r.counts.low, 1);
        assert_eq!(r.counts.medium, 2);
        // finding id is preserved when severity is overridden
        let f = r
            .scan
            .findings
            .iter()
            .find(|f| f.rule == "upgrade-unprotected")
            .unwrap();
        assert_eq!(f.id, "upgrade-unprotected-1");
        assert!(matches!(f.severity, Severity::Low));

        // Raise a medium finding to high so it trips fail_on=high.
        let env2 = setup(
            vulnerable(),
            &config(
                r#","fail_on":"high","rules":{"entrypoint-signature-changed":"high","auth-removed":"off"}"#,
            ),
        );
        let r2 = eval(&env2, Some("2026-12-22")).unwrap();
        assert_eq!(r2.verdict, "fail");
        assert_eq!(r2.counts.high, 2);
    }

    #[test]
    fn active_waiver_suppresses_and_records_reason() {
        let env = setup(
            vulnerable(),
            &config(
                r#","fail_on":"medium","waivers":[{"rule":"upgrade-unprotected","file":"src/lib.rs","function":"upgrade","reason":"tracked in #12","expires":"2027-12-31"}]"#,
            ),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.verdict, "fail");
        assert_eq!(r.scan.waived.len(), 1);
        assert_eq!(r.counts.waived, 1);
        assert_eq!(r.counts.high, 2);
        assert_eq!(r.counts.medium, 2);
        assert_eq!(r.scan.waived[0].waiver_index, 0);
        assert_eq!(r.scan.waived[0].reason, "tracked in #12");
        assert_eq!(r.scan.waived[0].expires.as_deref(), Some("2027-12-31"));
        assert!(r.unused_waivers.is_empty());
        assert!(r.expired_waivers.is_empty());
    }

    #[test]
    fn waiver_function_and_line_matching() {
        // Wrong function does not match -> unused.
        let env = setup(
            vulnerable(),
            &config(
                r#","waivers":[{"rule":"upgrade-unprotected","file":"src/lib.rs","function":"pay","reason":"wrong function"}]"#,
            ),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.counts.waived, 0);
        assert_eq!(r.unused_waivers.len(), 1);
        assert_eq!(r.unused_waivers[0].waiver_index, 0);

        // Wrong line does not match -> unused.
        let env = setup(
            vulnerable(),
            &config(
                r#","waivers":[{"rule":"upgrade-unprotected","file":"src/lib.rs","line":999,"reason":"wrong line"}]"#,
            ),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.counts.waived, 0);
        assert_eq!(r.unused_waivers.len(), 1);

        // Correct line matches (upgrade is on line 3 of the candidate literal).
        let env = setup(
            vulnerable(),
            &config(
                r#","waivers":[{"rule":"upgrade-unprotected","file":"src/lib.rs","line":3,"reason":"exact line"}]"#,
            ),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.counts.waived, 1);
        assert!(r.unused_waivers.is_empty());
        // waiver with no expires serialises expires as null
        let v = serde_json::to_value(&r).unwrap();
        assert!(v["scan"]["waived"][0]["expires"].is_null());
    }

    #[test]
    fn expired_waiver_does_not_suppress_and_is_listed() {
        let env = setup(
            vulnerable(),
            &config(
                r#","fail_on":"medium","waivers":[{"rule":"upgrade-unprotected","file":"src/lib.rs","function":"upgrade","reason":"old","expires":"2027-12-31"}]"#,
            ),
        );
        let before = eval(&env, Some("2027-12-31")).unwrap();
        assert_eq!(
            before.counts.waived, 1,
            "expires date itself is still active"
        );
        let after = eval(&env, Some("2028-01-01")).unwrap();
        assert_eq!(after.counts.waived, 0);
        assert_eq!(after.scan.waived.len(), 0);
        assert_eq!(after.counts.high, 3);
        assert_eq!(after.expired_waivers.len(), 1);
        assert_eq!(after.expired_waivers[0].waiver_index, 0);
        assert_eq!(
            after.expired_waivers[0].expires.as_deref(),
            Some("2027-12-31")
        );
        assert!(after.unused_waivers.is_empty());
        assert_ne!(before.policy_digest, after.policy_digest);
    }

    #[test]
    fn unused_waiver_is_reported() {
        let env = setup(
            BASELINE,
            &config(
                r#","waivers":[{"rule":"upgrade-unprotected","file":"src/lib.rs","reason":"nothing to waive","expires":"2027-01-01"}]"#,
            ),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.verdict, "pass");
        assert_eq!(r.unused_waivers.len(), 1);
        assert_eq!(r.unused_waivers[0].rule, "upgrade-unprotected");
        assert_eq!(r.expired_waivers.len(), 0);
    }

    fn prebuilt_pair() -> (PathBuf, PathBuf) {
        prebuilt("guarded.wasm", "candidate.wasm")
    }

    fn prebuilt(base: &str, cand: &str) -> (PathBuf, PathBuf) {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join("contracts/prebuilt");
        (root.join(base), root.join(cand))
    }

    #[test]
    fn wasm_gate_thresholds() {
        let env = setup(BASELINE, &config(r#","wasm":{"fail_on":"high"}"#));
        let (base_wasm, cand_wasm) = prebuilt_pair();
        let r = evaluate(
            &env.config,
            Some(&env.base),
            &env.cand,
            Some(&base_wasm),
            Some(&cand_wasm),
            Some("2026-12-22"),
        )
        .unwrap();
        assert_eq!(r.verdict, "pass");
        assert_eq!(r.wasm_fail_on, "high");
        let is_some = r.wasm.is_some();
        assert!(is_some, "wasm section must be populated");
        let changes = r.wasm.as_ref().unwrap().changes.len();
        assert_eq!(
            r.counts.wasm_high + r.counts.wasm_medium + r.counts.wasm_low,
            changes as u32
        );
        let v = serde_json::to_value(&r).unwrap();
        assert!(v["wasm"]["schema_version"].is_string());
        assert!(v["wasm"]["baseline_sha256"].is_string());
        assert!(v["wasm"]["candidate_sha256"].is_string());

        // Without wasm paths, wasm is null and wasm counts are zero.
        let r_none = eval(&env, Some("2026-12-22")).unwrap();
        assert!(r_none.wasm.is_none());
        assert_eq!(r_none.counts.wasm_high, 0);
        let v_none = serde_json::to_value(&r_none).unwrap();
        assert!(v_none["wasm"].is_null());
    }

    #[test]
    fn wasm_gate_fails_when_changes_meet_threshold() {
        // guarded -> registry removes five public entry points (high changes).
        let env = setup(
            BASELINE,
            &config(r#","fail_on":"high","wasm":{"fail_on":"high"}"#),
        );
        let (base_wasm, cand_wasm) = prebuilt("guarded.wasm", "registry.wasm");
        let r = evaluate(
            &env.config,
            Some(&env.base),
            &env.cand,
            Some(&base_wasm),
            Some(&cand_wasm),
            Some("2026-12-22"),
        )
        .unwrap();
        assert_eq!(r.verdict, "fail");
        assert!(r.scan.findings.is_empty(), "source trees are identical");
        assert_eq!(
            r.failures,
            vec!["5 wasm change(s) at or above wasm fail_on=high"]
        );
        assert_eq!(r.counts.wasm_high, 5);
        assert_eq!(r.wasm.as_ref().unwrap().changes.len(), 9);

        // registry -> registry-timelock only adds entry points/types (7 low changes):
        // passes at wasm fail_on=high, fails when wasm fail_on=low.
        let (low_base, low_cand) = prebuilt("registry.wasm", "registry-timelock.wasm");
        std::fs::write(
            &env.config,
            config(r#","fail_on":"high","wasm":{"fail_on":"high"}"#),
        )
        .unwrap();
        let pass = evaluate(
            &env.config,
            Some(&env.base),
            &env.cand,
            Some(&low_base),
            Some(&low_cand),
            Some("2026-12-22"),
        )
        .unwrap();
        assert_eq!(pass.verdict, "pass");
        assert_eq!(pass.counts.wasm_low, 7);

        std::fs::write(
            &env.config,
            config(r#","fail_on":"high","wasm":{"fail_on":"low"}"#),
        )
        .unwrap();
        let fail_low = evaluate(
            &env.config,
            Some(&env.base),
            &env.cand,
            Some(&low_base),
            Some(&low_cand),
            Some("2026-12-22"),
        )
        .unwrap();
        assert_eq!(fail_low.verdict, "fail");
        assert_eq!(
            fail_low.failures,
            vec!["7 wasm change(s) at or above wasm fail_on=low"]
        );
    }

    #[test]
    fn digest_is_deterministic_independent_of_today_and_changes_with_outcome() {
        let env = setup(
            vulnerable(),
            &config(
                r#","fail_on":"medium","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"no-match"}]"#,
            ),
        );
        let a = eval(&env, Some("2026-12-22")).unwrap();
        let b = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(a.policy_digest, b.policy_digest);
        assert_eq!(a.policy_digest.len(), 64);
        // No waiver depends on the date, so changing --today must not change the digest.
        let c = eval(&env, Some("2027-06-01")).unwrap();
        assert_eq!(a.policy_digest, c.policy_digest);
        assert_ne!(a.evaluated_on, c.evaluated_on);

        // A different policy outcome changes the digest.
        std::fs::write(
            &env.config,
            config(r#","fail_on":"high","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"no-match"}]"#),
        )
        .unwrap();
        let d = eval(&env, Some("2026-12-22")).unwrap();
        assert_ne!(a.policy_digest, d.policy_digest);
    }

    #[test]
    fn report_json_shape_and_text_render() {
        let env = setup(vulnerable(), &config(r#","fail_on":"medium""#));
        let r = eval(&env, Some("2026-12-22")).unwrap();
        let v = serde_json::to_value(&r).unwrap();
        assert_eq!(v["schema_version"], "proofgate-policy-report/1");
        assert_eq!(v["tool_version"], TOOL_VERSION);
        assert_eq!(v["policy_schema_version"], "proofgate-policy/1");
        assert_eq!(v["evaluated_on"], "2026-12-22");
        assert_eq!(v["verdict"], "fail");
        assert_eq!(v["fail_on"], "medium");
        assert_eq!(v["wasm_fail_on"], "high");
        assert_eq!(v["failures"][0], "5 finding(s) at or above fail_on=medium");
        assert!(v["unused_waivers"].is_array());
        assert!(v["expired_waivers"].is_array());
        let text = render_text(&r);
        assert!(text.contains("verdict: fail"));
        assert!(text.contains(&format!("policy_digest: {}", r.policy_digest)));
        assert!(text.contains("fail_on=medium"));
        assert!(text.trim_end().ends_with("verdict: fail"));
    }

    #[test]
    fn schema_field_is_accepted_and_excluded_from_digest() {
        let env = setup(vulnerable(), &config(r#","fail_on":"medium""#));
        let without = eval(&env, Some("2026-12-22")).unwrap();
        std::fs::write(
            &env.config,
            config(
                r#","$schema":"https://soro-merge.github.io/proofgate/schemas/policy.schema.json","fail_on":"medium""#,
            ),
        )
        .unwrap();
        let with_url = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(with_url.verdict, without.verdict);
        assert_eq!(
            with_url.policy_digest, without.policy_digest,
            "$schema must not affect policy_digest"
        );
        std::fs::write(
            &env.config,
            config(r#","$schema":"https://example.com/other.json","fail_on":"medium""#),
        )
        .unwrap();
        let with_other = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(with_other.policy_digest, without.policy_digest);
    }

    #[test]
    fn markdown_summary_strict_vulnerable_shape() {
        let env = setup(vulnerable(), &config(r#","fail_on":"medium""#));
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.verdict, "fail");
        let md = render_markdown(&r);
        let second = render_markdown(&r);
        assert_eq!(md, second, "markdown summary must be deterministic");
        assert!(md.is_ascii(), "markdown summary must be ASCII only");
        assert!(md.ends_with('\n'));
        assert!(md.starts_with("# Proofgate policy check: FAIL\n\n"));
        assert!(md.contains(&format!("**Policy digest:** `{}`\n", r.policy_digest)));
        assert!(md.contains(&format!(
            "**Evaluated on:** 2026-12-22 | **Fail on:** medium | **Wasm fail on:** high | **Tool:** guard {}\n",
            TOOL_VERSION
        )));
        assert!(md.contains("| Effective high | Effective medium | Effective low | Waived | Ignored | Wasm high | Wasm medium | Wasm low |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n"));
        let counts_row = format!(
            "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
            r.counts.high,
            r.counts.medium,
            r.counts.low,
            r.counts.waived,
            r.counts.ignored,
            r.counts.wasm_high,
            r.counts.wasm_medium,
            r.counts.wasm_low
        );
        assert!(md.contains(&counts_row), "counts row missing from:\n{md}");
        assert!(md.contains("## Failures\n- 5 finding(s) at or above fail_on=medium\n"));
        assert!(md.contains("## Effective findings\n| Rule | Severity | Location | Function | Message |\n| --- | --- | --- | --- | --- |\n"));
        assert!(md.contains("| upgrade-unprotected | high | src/lib.rs:3 | upgrade | "));
        assert!(md.contains("## Waived findings\nNo waived findings.\n"));
        assert!(!md.contains("## Wasm interface diff"));
        assert!(!md.contains("## Unused / expired waivers"));
        assert!(
            md.contains("## Ignored findings\nIgnored findings: 0 (rules turned off by policy).\n")
        );
    }

    #[test]
    fn markdown_summary_pass_and_wasm_section() {
        let env = setup(BASELINE, &config(r#","fail_on":"medium""#));
        let pass = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(pass.verdict, "pass");
        let md = render_markdown(&pass);
        assert!(md.starts_with("# Proofgate policy check: PASS\n\n"));
        assert!(md.contains("## Failures\nNo failures.\n"));
        assert!(md.contains("## Effective findings\nNo effective findings.\n"));
        assert!(md.contains("## Waived findings\nNo waived findings.\n"));
        assert!(!md.contains("## Wasm interface diff"));

        std::fs::write(
            &env.config,
            config(r#","fail_on":"high","wasm":{"fail_on":"high"}"#),
        )
        .unwrap();
        let (base_wasm, cand_wasm) = prebuilt_pair();
        let with_wasm = evaluate(
            &env.config,
            Some(&env.base),
            &env.cand,
            Some(&base_wasm),
            Some(&cand_wasm),
            Some("2026-12-22"),
        )
        .unwrap();
        assert!(with_wasm.wasm.is_some());
        let md_wasm = render_markdown(&with_wasm);
        assert!(md_wasm.contains("## Wasm interface diff\n"));
        assert!(md_wasm.contains(&format!(
            "**Wasm verdict:** {} | **Changes:** {}\n\n",
            with_wasm.wasm.as_ref().unwrap().verdict,
            with_wasm.wasm.as_ref().unwrap().changes.len()
        )));
        assert!(md_wasm.contains("No wasm interface changes."));

        let (break_base, break_cand) = prebuilt("registry-timelock.wasm", "registry.wasm");
        let breaking = evaluate(
            &env.config,
            Some(&env.base),
            &env.cand,
            Some(&break_base),
            Some(&break_cand),
            Some("2026-12-22"),
        )
        .unwrap();
        assert_eq!(breaking.verdict, "fail");
        let md_break = render_markdown(&breaking);
        assert!(md_break
            .contains("| Rule | Severity | Subject | Message |\n| --- | --- | --- | --- |\n"));
        assert!(md_break.contains("| wasm-entrypoint-removed | high | "));
        assert!(md_break.contains("- "));
        assert!(md_break.contains("wasm change(s) at or above wasm fail_on=high"));
    }

    #[test]
    fn markdown_summary_waivers_ignored_and_escaped_cells() {
        let env = setup(
            vulnerable(),
            &config(
                r#","fail_on":"medium","rules":{"auth-removed":"off"},"waivers":[{"rule":"upgrade-unprotected","file":"src/lib.rs","function":"upgrade","reason":"pipe | and\nnewline","expires":"2027-12-31"}]"#,
            ),
        );
        let r = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(r.scan.waived.len(), 1);
        assert_eq!(r.scan.ignored.len(), 2);
        let md = render_markdown(&r);
        assert!(md.contains("## Waived findings\n| Rule | Severity | Location | Function | Reason | Expires |\n| --- | --- | --- | --- | --- | --- |\n"));
        assert!(
            md.contains("pipe \\| and newline"),
            "pipe must be escaped in:\n{md}"
        );
        assert!(!md.contains("pipe | and"));
        assert!(md.contains("| 2027-12-31 |"));
        assert!(md.contains(&format!(
            "## Ignored findings\nIgnored findings: {} (rules turned off by policy).\n",
            r.scan.ignored.len()
        )));
        assert!(md.is_ascii());

        // Expired waiver appears in the unused / expired section.
        let expired = eval(&env, Some("2028-01-01")).unwrap();
        assert_eq!(expired.expired_waivers.len(), 1);
        let md_expired = render_markdown(&expired);
        assert!(md_expired.contains("## Unused / expired waivers\n"));
        assert!(md_expired.contains(
            "- Expired waiver #0: rule upgrade-unprotected file src/lib.rs (expired 2027-12-31)\n"
        ));

        // Unused waiver appears too.
        std::fs::write(
            &env.config,
            config(r#","waivers":[{"rule":"auth-added","file":"src/lib.rs","reason":"no match"}]"#),
        )
        .unwrap();
        let unused = eval(&env, Some("2026-12-22")).unwrap();
        assert_eq!(unused.unused_waivers.len(), 1);
        let md_unused = render_markdown(&unused);
        assert!(md_unused.contains("## Unused / expired waivers\n"));
        assert!(md_unused
            .contains("- Unused waiver #0: rule auth-added file src/lib.rs (expires never)\n"));

        // Pipes, newlines and non-ASCII in finding cells are sanitised.
        let mut modified = r.clone();
        modified.scan.findings.push(Finding {
            id: "entrypoint-type-changed-9".to_string(),
            rule: "entrypoint-type-changed".to_string(),
            severity: Severity::Medium,
            file: "src/lib.rs".to_string(),
            line: 7,
            function: Some("f|g".to_string()),
            message: "a | b\nc\u{00e9}".to_string(),
        });
        let md_cells = render_markdown(&modified);
        assert!(
            md_cells.contains("| a \\| b c? |"),
            "sanitised message missing:\n{md_cells}"
        );
        assert!(md_cells.contains("| f\\|g |"));
        assert!(md_cells.is_ascii());
        assert_eq!(md_cells, render_markdown(&modified));
    }

    #[test]
    fn init_config_writes_parents_refuses_overwrite_and_validates() {
        let dir = tempfile::tempdir().unwrap();
        let out = dir
            .path()
            .join("nested")
            .join("deeper")
            .join("proofgate.json");
        init_config(&out, false).unwrap();
        assert!(out.exists());
        let text = std::fs::read_to_string(&out).unwrap();
        assert!(text.ends_with('\n'));
        assert!(text.starts_with("{\n  \"$schema\": "));
        let keys = [
            "\"$schema\"",
            "\"schema_version\"",
            "\"fail_on\"",
            "\"rules\"",
            "\"wasm\"",
            "\"waivers\"",
        ];
        let positions: Vec<usize> = keys
            .iter()
            .map(|key| text.find(key).unwrap_or_else(|| panic!("missing {key}")))
            .collect();
        assert!(positions.windows(2).all(|pair| pair[0] < pair[1]));
        assert!(text.contains(
            "\"$schema\": \"https://soro-merge.github.io/proofgate/schemas/policy.schema.json\""
        ));
        assert!(text.contains("\"schema_version\": \"proofgate-policy/1\""));
        assert!(text.contains("\"fail_on\": \"medium\""));
        assert!(text.contains("\"rules\": {}"));
        assert!(text.contains("\"wasm\": {\n    \"fail_on\": \"high\"\n  }"));
        assert!(text.contains("\"waivers\": []"));

        let validated = load_config(&out).unwrap();
        assert_eq!(validated.fail_on, "medium");
        assert_eq!(validated.wasm_fail_on, "high");
        assert!(validated.rules.is_empty());
        assert!(validated.waivers.is_empty());
        let parsed: PolicyConfig = serde_json::from_str(&text).unwrap();
        assert_eq!(parsed.schema.as_deref(), Some(POLICY_SCHEMA_URL));
        validate_config(&parsed).unwrap();

        let err = init_config(&out, false).unwrap_err();
        let msg = format!("{err:#}");
        assert!(msg.contains("already exists"), "{msg}");
        assert!(msg.contains("--force"), "{msg}");

        std::fs::write(&out, "custom content").unwrap();
        init_config(&out, true).unwrap();
        assert_eq!(std::fs::read_to_string(&out).unwrap(), text);
        load_config(&out).unwrap();
    }
}
