//! Black-box CLI tests for the compiled `guard` binary.
//!
//! Every test drives the real executable via `CARGO_BIN_EXE_guard`, uses
//! absolute paths derived from `CARGO_MANIFEST_DIR`, and keeps any temporary
//! output under the OS temp directory (removed on drop). No network, no shell.

use std::ffi::OsString;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

const TOOL_BANNER: &str = "guard 3.0.0";
const VULNERABLE_DIGEST: &str = "a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127";
const REMEDIATED_DIGEST: &str = "554570af687233d8e797b90a5cd0d2496b6612711eaf9f5b6eca9957722849e1";
const STRICT_VULNERABLE_POLICY_DIGEST: &str =
    "80e850b1e05a63dbbce05e6d60b6155def0f49990ab465bc993a8b64563d2f2d";
const CANDIDATE_WASM_HASH: &str =
    "69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51";

const CONTRACT_ID: &str = "CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F";
const ADMIN_ID: &str = "GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5";
const REGISTRY_ID: &str = "CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX";

static TEMP_COUNTER: AtomicU64 = AtomicU64::new(0);

struct GuardRun {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

fn run_guard(args: &[&str]) -> GuardRun {
    let output = Command::new(env!("CARGO_BIN_EXE_guard"))
        .args(args)
        .output()
        .expect("guard binary should start");
    GuardRun {
        code: output.status.code(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("..")
        .join("..")
        .canonicalize()
        .expect("repo root should resolve")
}

fn repo_path(parts: &[&str]) -> PathBuf {
    let mut path = repo_root();
    for part in parts {
        path.push(part);
    }
    path
}

fn s(path: &Path) -> &str {
    path.to_str().expect("test paths must be valid UTF-8")
}

fn strict_config() -> PathBuf {
    repo_path(&["examples", "policy", "strict.json"])
}

/// Temporary file or directory root that is removed when the test finishes.
struct TempPath {
    path: PathBuf,
}

impl TempPath {
    fn new(label: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock should be after the UNIX epoch")
            .as_nanos();
        let seq = TEMP_COUNTER.fetch_add(1, Ordering::Relaxed);
        let name = format!("proofgate-cli-{label}-{}-{seq}-{nanos}", std::process::id());
        TempPath {
            path: std::env::temp_dir().join(OsString::from(name)),
        }
    }

    fn path(&self) -> &Path {
        &self.path
    }

    fn child(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempPath {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Tiny serde-free JSON sanity check: starts/ends as an object, strings are
/// terminated, and `{}`/`[]` delimiters balance outside of string literals.
fn assert_balanced_json(text: &str) {
    let trimmed = text.trim();
    assert!(
        trimmed.starts_with('{'),
        "JSON should start with '{{': {trimmed}"
    );
    assert!(
        trimmed.ends_with('}'),
        "JSON should end with '}}': {trimmed}"
    );
    let mut stack: Vec<char> = Vec::new();
    let mut in_string = false;
    let mut escaped = false;
    for ch in trimmed.chars() {
        if in_string {
            if escaped {
                escaped = false;
            } else if ch == '\\' {
                escaped = true;
            } else if ch == '"' {
                in_string = false;
            }
            continue;
        }
        match ch {
            '"' => in_string = true,
            '{' | '[' => stack.push(ch),
            '}' => assert_eq!(stack.pop(), Some('{'), "unbalanced '}}' in JSON"),
            ']' => assert_eq!(stack.pop(), Some('['), "unbalanced ']' in JSON"),
            _ => {}
        }
    }
    assert!(!in_string, "JSON has an unterminated string");
    assert!(stack.is_empty(), "JSON has unclosed delimiters: {stack:?}");
}

#[test]
fn version_flag_prints_guard_3_0_0() {
    let run = run_guard(&["--version"]);
    assert_eq!(run.code, Some(0), "stderr: {}", run.stderr);
    assert_eq!(run.stdout.trim(), TOOL_BANNER);
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
}

#[test]
fn scan_vulnerable_exits_one_and_names_expected_rules() {
    let baseline = repo_path(&["fixtures", "vulnerable", "baseline"]);
    let candidate = repo_path(&["fixtures", "vulnerable", "candidate"]);
    let run = run_guard(&[
        "scan",
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout
            .contains("guard 3.0.0 | 1 file(s) | high=4 medium=2 low=0 | verdict=fail"),
        "stdout: {}",
        run.stdout
    );
    for rule in [
        "upgrade-unprotected",
        "auth-removed",
        "entrypoint-signature-changed",
        "entrypoint-removed",
        "storage-key-drift",
    ] {
        assert!(
            run.stdout.contains(rule),
            "missing rule `{rule}` in stdout: {}",
            run.stdout
        );
    }
    assert_eq!(
        run.stdout.matches("  [").count(),
        6,
        "expected six finding lines: {}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains(&format!("report_digest: {VULNERABLE_DIGEST}")),
        "stdout: {}",
        run.stdout
    );
}

#[test]
fn scan_remediated_exits_zero_with_no_findings() {
    let baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let run = run_guard(&[
        "scan",
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
    ]);

    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout
            .contains("guard 3.0.0 | 1 file(s) | high=0 medium=0 low=0 | verdict=pass"),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains(&format!("report_digest: {REMEDIATED_DIGEST}")),
        "stdout: {}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("  ["),
        "remediated scan should list no findings: {}",
        run.stdout
    );
}

#[test]
fn scan_json_format_emits_structured_report() {
    let vulnerable_baseline = repo_path(&["fixtures", "vulnerable", "baseline"]);
    let vulnerable_candidate = repo_path(&["fixtures", "vulnerable", "candidate"]);
    let run = run_guard(&[
        "scan",
        "--baseline",
        s(&vulnerable_baseline),
        "--candidate",
        s(&vulnerable_candidate),
        "--format",
        "json",
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert_balanced_json(&run.stdout);
    for needle in [
        "\"schema_version\": \"guard-report/1\"",
        "\"tool_version\": \"3.0.0\"",
        "\"findings\": [",
        "\"rule\": \"upgrade-unprotected\"",
        "\"rule\": \"auth-removed\"",
        "\"rule\": \"entrypoint-signature-changed\"",
        "\"rule\": \"entrypoint-removed\"",
        "\"rule\": \"storage-key-drift\"",
        "\"high\": 4",
        "\"medium\": 2",
        "\"verdict\": \"fail\"",
        &format!("\"report_digest\": \"{VULNERABLE_DIGEST}\""),
    ] {
        assert!(
            run.stdout.contains(needle),
            "missing `{needle}` in JSON stdout: {}",
            run.stdout
        );
    }

    let remediated_baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let remediated_candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let run = run_guard(&[
        "scan",
        "--baseline",
        s(&remediated_baseline),
        "--candidate",
        s(&remediated_candidate),
        "--format",
        "json",
    ]);

    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert_balanced_json(&run.stdout);
    for needle in [
        "\"findings\": []",
        "\"verdict\": \"pass\"",
        &format!("\"report_digest\": \"{REMEDIATED_DIGEST}\""),
    ] {
        assert!(
            run.stdout.contains(needle),
            "missing `{needle}` in JSON stdout: {}",
            run.stdout
        );
    }
}

#[test]
fn scan_sarif_format_is_sarif_2_1_0() {
    let baseline = repo_path(&["fixtures", "vulnerable", "baseline"]);
    let candidate = repo_path(&["fixtures", "vulnerable", "candidate"]);
    let run = run_guard(&[
        "scan",
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--format",
        "sarif",
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert_balanced_json(&run.stdout);
    for needle in [
        "\"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\"",
        "\"version\": \"2.1.0\"",
        "\"driver\"",
        "\"name\": \"Proofgate guard\"",
        "\"rules\": [",
        "\"ruleId\": \"upgrade-unprotected\"",
        "\"results\": [",
    ] {
        assert!(
            run.stdout.contains(needle),
            "missing `{needle}` in SARIF stdout: {}",
            run.stdout
        );
    }
}

#[test]
fn scan_out_and_sarif_out_write_files() {
    let tmp = TempPath::new("scan_out");
    let out_path = tmp.child("report.json");
    let sarif_path = tmp.child("report.sarif");
    let baseline = repo_path(&["fixtures", "vulnerable", "baseline"]);
    let candidate = repo_path(&["fixtures", "vulnerable", "candidate"]);
    let run = run_guard(&[
        "scan",
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--out",
        s(&out_path),
        "--sarif-out",
        s(&sarif_path),
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(
        run.stdout.contains("verdict=fail"),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stderr
            .contains(&format!("report written to {}", out_path.display())),
        "stderr: {}",
        run.stderr
    );
    assert!(
        run.stderr
            .contains(&format!("sarif written to {}", sarif_path.display())),
        "stderr: {}",
        run.stderr
    );

    let report_json = fs::read_to_string(out_path.as_path()).expect("report.json should exist");
    assert_balanced_json(&report_json);
    for needle in [
        "\"schema_version\": \"guard-report/1\"",
        "\"tool_version\": \"3.0.0\"",
        "\"verdict\": \"fail\"",
        &format!("\"report_digest\": \"{VULNERABLE_DIGEST}\""),
    ] {
        assert!(
            report_json.contains(needle),
            "missing `{needle}` in report.json: {report_json}"
        );
    }

    let sarif = fs::read_to_string(sarif_path.as_path()).expect("report.sarif should exist");
    assert_balanced_json(&sarif);
    assert!(sarif.contains("\"version\": \"2.1.0\""));
    assert!(sarif.contains("\"ruleId\": \"upgrade-unprotected\""));
}

#[test]
fn policy_strict_vulnerable_fails() {
    let config = strict_config();
    let baseline = repo_path(&["fixtures", "vulnerable", "baseline"]);
    let candidate = repo_path(&["fixtures", "vulnerable", "candidate"]);
    let run = run_guard(&[
        "policy",
        "check",
        "--config",
        s(&config),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--today",
        "2026-12-23",
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    for needle in [
        "policy check proofgate-policy-report/1 | fail_on=medium wasm_fail_on=high | evaluated_on=2026-12-23",
        "counts: high=4 medium=2 low=0 waived=0 ignored=0",
        &format!("scan: verdict=fail report_digest={VULNERABLE_DIGEST} findings=6"),
        "failures:",
        "6 finding(s) at or above fail_on=medium",
        &format!("policy_digest: {STRICT_VULNERABLE_POLICY_DIGEST}"),
        "verdict: fail",
    ] {
        assert!(
            run.stdout.contains(needle),
            "missing `{needle}` in policy output: {}",
            run.stdout
        );
    }
}

#[test]
fn policy_strict_remediated_passes() {
    let config = strict_config();
    let baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let run = run_guard(&[
        "policy",
        "check",
        "--config",
        s(&config),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--today",
        "2026-12-23",
    ]);

    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    for needle in [
        "policy check proofgate-policy-report/1 | fail_on=medium wasm_fail_on=high | evaluated_on=2026-12-23",
        "counts: high=0 medium=0 low=0 waived=0 ignored=0",
        &format!("scan: verdict=pass report_digest={REMEDIATED_DIGEST} findings=0"),
        "findings: none",
        "verdict: pass",
    ] {
        assert!(
            run.stdout.contains(needle),
            "missing `{needle}` in policy output: {}",
            run.stdout
        );
    }
    assert!(
        !run.stdout.contains("verdict: fail"),
        "passing policy should not report fail: {}",
        run.stdout
    );
}

#[test]
fn policy_sarif_format_contains_driver_and_rules() {
    let config = strict_config();
    let baseline = repo_path(&["fixtures", "vulnerable", "baseline"]);
    let candidate = repo_path(&["fixtures", "vulnerable", "candidate"]);
    let run = run_guard(&[
        "policy",
        "check",
        "--config",
        s(&config),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--format",
        "sarif",
        "--today",
        "2026-12-23",
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert_balanced_json(&run.stdout);
    for needle in [
        "\"$schema\": \"https://json.schemastore.org/sarif-2.1.0.json\"",
        "\"version\": \"2.1.0\"",
        "\"driver\"",
        "\"name\": \"Proofgate guard\"",
        "\"rules\": [",
        "\"ruleId\": \"auth-removed\"",
        "\"policy\": \"effective\"",
        &format!("\"policy_digest\": \"{STRICT_VULNERABLE_POLICY_DIGEST}\""),
    ] {
        assert!(
            run.stdout.contains(needle),
            "missing `{needle}` in policy SARIF stdout: {}",
            run.stdout
        );
    }
}

#[test]
fn policy_summary_out_writes_markdown_file() {
    let tmp = TempPath::new("policy_summary");
    let summary_path = tmp.child("policy-summary.md");
    let config = strict_config();
    let baseline = repo_path(&["fixtures", "vulnerable", "baseline"]);
    let candidate = repo_path(&["fixtures", "vulnerable", "candidate"]);
    let run = run_guard(&[
        "policy",
        "check",
        "--config",
        s(&config),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--format",
        "markdown",
        "--summary-out",
        s(&summary_path),
        "--today",
        "2026-12-23",
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(
        run.stderr.contains(&format!(
            "policy summary written to {}",
            summary_path.display()
        )),
        "stderr: {}",
        run.stderr
    );

    let markdown =
        fs::read_to_string(summary_path.as_path()).expect("policy summary file should exist");
    assert!(!markdown.trim().is_empty(), "summary must not be empty");
    assert!(markdown.ends_with('\n'), "summary should end with newline");
    for needle in [
        "# Proofgate policy check: FAIL",
        &format!("**Policy digest:** `{STRICT_VULNERABLE_POLICY_DIGEST}`"),
        "**Evaluated on:** 2026-12-23 | **Fail on:** medium | **Wasm fail on:** high | **Tool:** guard 3.0.0",
        "| Effective high | Effective medium | Effective low | Waived | Ignored | Wasm high | Wasm medium | Wasm low |",
        "| --- | --- | --- | --- | --- | --- | --- | --- |",
        "| 4 | 2 | 0 | 0 | 0 | 0 | 0 | 0 |",
        "## Effective findings",
        "| upgrade-unprotected | high | src/lib.rs:24 | upgrade |",
    ] {
        assert!(
            markdown.contains(needle),
            "missing `{needle}` in summary markdown: {markdown}"
        );
    }
    assert_eq!(
        run.stdout.trim_end(),
        markdown.trim_end(),
        "markdown stdout should match the --summary-out file"
    );
}

#[test]
fn policy_init_creates_starter_and_refuses_overwrite() {
    let tmp = TempPath::new("policy_init");
    let config_path = tmp.child("nested").join("proofgate.json");
    let run = run_guard(&["policy", "init", "--out", s(&config_path)]);

    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(&format!(
            "policy config written to {}",
            config_path.display()
        )),
        "stdout: {}",
        run.stdout
    );
    let first = fs::read_to_string(config_path.as_path()).expect("starter config should exist");
    assert!(
        first.ends_with('\n'),
        "starter config should end with newline"
    );
    assert_balanced_json(&first);
    for needle in [
        "\"$schema\": \"https://soro-merge.github.io/proofgate/schemas/policy.schema.json\"",
        "\"schema_version\": \"proofgate-policy/1\"",
        "\"fail_on\": \"medium\"",
        "\"rules\": {}",
        "\"wasm\": {",
        "\"fail_on\": \"high\"",
        "\"waivers\": []",
    ] {
        assert!(
            first.contains(needle),
            "missing `{needle}` in starter config: {first}"
        );
    }

    // Re-running without --force must fail with exit code 2 and leave the file alone.
    let run = run_guard(&["policy", "init", "--out", s(&config_path)]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "stdout: {}", run.stdout);
    assert!(
        run.stderr.contains("already exists"),
        "stderr: {}",
        run.stderr
    );
    assert!(run.stderr.contains("--force"), "stderr: {}", run.stderr);
    assert_eq!(
        fs::read_to_string(config_path.as_path()).expect("existing config should remain"),
        first
    );

    // --force overwrites the existing file with a fresh starter config.
    fs::write(config_path.as_path(), "not a policy config").expect("write sentinel");
    let run = run_guard(&["policy", "init", "--out", s(&config_path), "--force"]);
    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert_eq!(
        fs::read_to_string(config_path.as_path()).expect("forced config should exist"),
        first
    );

    // The generated starter config is accepted by `policy check` (round-trip).
    let baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let run = run_guard(&[
        "policy",
        "check",
        "--config",
        s(&config_path),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--today",
        "2026-12-23",
    ]);
    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(
        run.stdout.contains("verdict: pass"),
        "stdout: {}",
        run.stdout
    );
}

#[test]
fn invalid_format_exits_two_with_error_on_stderr() {
    let candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let run = run_guard(&["scan", "--candidate", s(&candidate), "--format", "bogus"]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "stdout: {}", run.stdout);
    assert!(
        run.stderr.starts_with("guard: error:"),
        "stderr: {}",
        run.stderr
    );
    assert!(
        run.stderr
            .contains("unknown --format `bogus`: expected one of text, json, sarif"),
        "stderr: {}",
        run.stderr
    );

    let config = strict_config();
    let baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let run = run_guard(&[
        "policy",
        "check",
        "--config",
        s(&config),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--format",
        "bogus",
    ]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "stdout: {}", run.stdout);
    assert!(
        run.stderr
            .contains("unknown --format `bogus`: expected one of text, json, sarif, markdown"),
        "stderr: {}",
        run.stderr
    );
}

#[test]
fn unknown_subcommand_exits_two() {
    let run = run_guard(&["not-a-real-command"]);
    assert_eq!(run.code, Some(2), "stderr: {}", run.stderr);
    assert!(run.stdout.is_empty(), "stdout: {}", run.stdout);
    assert!(
        run.stderr
            .contains("unrecognized subcommand 'not-a-real-command'"),
        "stderr: {}",
        run.stderr
    );
    assert!(run.stderr.contains("Usage:"), "stderr: {}", run.stderr);
}

#[test]
fn scan_missing_candidate_exits_two_with_io_error() {
    let missing = repo_path(&["fixtures", "does-not-exist-for-cli-test"]);
    let run = run_guard(&["scan", "--candidate", s(&missing)]);
    assert_eq!(
        run.code,
        Some(2),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stdout.is_empty(), "stdout: {}", run.stdout);
    assert!(
        run.stderr.starts_with("guard: error:"),
        "stderr: {}",
        run.stderr
    );
    assert!(
        run.stderr.contains("candidate path is not a directory"),
        "stderr: {}",
        run.stderr
    );
}

#[test]
fn verify_demo_receipt_succeeds() {
    let receipt = repo_path(&["docs", "demo", "receipt.json"]);
    let baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let wasm = repo_path(&["contracts", "prebuilt", "candidate.wasm"]);
    let run = run_guard(&[
        "verify",
        "--receipt",
        s(&receipt),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--wasm",
        s(&wasm),
    ]);

    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(
            "VERIFIED: every field in the receipt recomputes from the current source and wasm"
        ),
        "stdout: {}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("MISMATCH"),
        "stdout should not contain MISMATCH: {}",
        run.stdout
    );
    let match_lines = run
        .stdout
        .lines()
        .filter(|l| l.starts_with("MATCH"))
        .count();
    assert_eq!(match_lines, 7, "stdout: {}", run.stdout);
    for field in [
        "wasm_hash",
        "report_digest",
        "verdict",
        "severity.high",
        "severity.medium",
        "severity.low",
        "tool_version",
    ] {
        assert!(
            run.stdout
                .lines()
                .any(|line| line.starts_with(&format!("MATCH    {field}:"))),
            "missing MATCH line for `{field}` in stdout: {}",
            run.stdout
        );
    }
}

#[test]
fn verify_tampered_receipt_exits_one_with_mismatch() {
    let demo_receipt = repo_path(&["docs", "demo", "receipt.json"]);
    let raw = fs::read_to_string(demo_receipt.as_path()).expect("demo receipt should be readable");
    let forged_digest = "0".repeat(64);
    let original_digest = format!("\"report_digest\": \"{REMEDIATED_DIGEST}\"");
    assert!(
        raw.contains(&original_digest),
        "demo receipt should contain the remediated report digest"
    );
    let tampered = raw.replace(
        &original_digest,
        &format!("\"report_digest\": \"{forged_digest}\""),
    );
    assert_ne!(tampered, raw, "tampering must change the receipt");

    let tmp = TempPath::new("verify_tampered");
    fs::create_dir_all(tmp.path()).expect("temp dir should be created");
    let tampered_path = tmp.child("receipt.json");
    fs::write(tampered_path.as_path(), tampered).expect("tampered receipt should be written");

    let baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let wasm = repo_path(&["contracts", "prebuilt", "candidate.wasm"]);
    let run = run_guard(&[
        "verify",
        "--receipt",
        s(&tampered_path),
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--wasm",
        s(&wasm),
    ]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout.contains(&format!(
            "MISMATCH report_digest: receipt={forged_digest} recomputed={REMEDIATED_DIGEST}"
        )),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains(
            "MISMATCH: at least one receipt field does not recompute - do not trust this attestation"
        ),
        "stdout: {}",
        run.stdout
    );
    assert!(
        !run.stdout.contains("VERIFIED:"),
        "tampered receipt must not be VERIFIED: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains(&format!(
            "MATCH    wasm_hash: receipt={CANDIDATE_WASM_HASH} recomputed={CANDIDATE_WASM_HASH}"
        )),
        "unchanged fields should still MATCH: {}",
        run.stdout
    );
}

#[test]
fn attest_offline_writes_receipt_with_expected_fields() {
    let tmp = TempPath::new("attest_offline");
    let receipt_path = tmp.child("nested").join("receipt.json");
    let baseline = repo_path(&["fixtures", "remediated", "baseline"]);
    let candidate = repo_path(&["fixtures", "remediated", "candidate"]);
    let wasm = repo_path(&["contracts", "prebuilt", "candidate.wasm"]);
    let run = run_guard(&[
        "attest",
        "--baseline",
        s(&baseline),
        "--candidate",
        s(&candidate),
        "--wasm",
        s(&wasm),
        "--contract-id",
        CONTRACT_ID,
        "--admin-id",
        ADMIN_ID,
        "--attester",
        "guard-attester3",
        "--registry",
        REGISTRY_ID,
        "--out",
        s(&receipt_path),
    ]);

    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout
            .contains("guard 3.0.0 | 1 file(s) | high=0 medium=0 low=0 | verdict=pass"),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains(&format!("receipt written to {}", receipt_path.display())),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains(&format!("wasm_hash: {CANDIDATE_WASM_HASH}")),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains("(offline: not broadcast; re-run with --broadcast to publish)"),
        "stdout: {}",
        run.stdout
    );

    let receipt_json =
        fs::read_to_string(receipt_path.as_path()).expect("receipt file should exist");
    assert_balanced_json(&receipt_json);
    for needle in [
        "\"schema_version\": \"guard-receipt/1\"",
        "\"network\": \"testnet\"",
        &format!("\"registry\": \"{REGISTRY_ID}\""),
        &format!("\"contract_id\": \"{CONTRACT_ID}\""),
        &format!("\"admin_id\": \"{ADMIN_ID}\""),
        &format!("\"wasm_hash\": \"{CANDIDATE_WASM_HASH}\""),
        &format!("\"report_digest\": \"{REMEDIATED_DIGEST}\""),
        "\"tool_version\": \"3.0.0\"",
        "\"verdict\": \"pass\"",
        "\"invoke_command\": \"stellar contract invoke --id",
        "--source-account guard-attester3 --network testnet --",
    ] {
        assert!(
            receipt_json.contains(needle),
            "missing `{needle}` in receipt JSON: {receipt_json}"
        );
    }
}

#[test]
fn wasm_diff_reports_pass_and_breaking_change() {
    let guarded = repo_path(&["contracts", "prebuilt", "guarded.wasm"]);
    let candidate = repo_path(&["contracts", "prebuilt", "candidate.wasm"]);
    let run = run_guard(&["wasm", "diff", s(&guarded), s(&candidate)]);

    assert_eq!(
        run.code,
        Some(0),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout
            .contains("guard 3.0.0 | wasm diff | verdict=pass | changes=0"),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains(
            "candidate_sha256: 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51"
        ),
        "stdout: {}",
        run.stdout
    );

    let registry_timelock = repo_path(&["contracts", "prebuilt", "registry-timelock.wasm"]);
    let registry = repo_path(&["contracts", "prebuilt", "registry.wasm"]);
    let run = run_guard(&["wasm", "diff", s(&registry_timelock), s(&registry)]);

    assert_eq!(
        run.code,
        Some(1),
        "stdout: {}\nstderr: {}",
        run.stdout,
        run.stderr
    );
    assert!(run.stderr.is_empty(), "unexpected stderr: {}", run.stderr);
    assert!(
        run.stdout
            .contains("guard 3.0.0 | wasm diff | verdict=fail | changes=7"),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout
            .contains("[high] wasm-entrypoint-removed apply_rotation"),
        "stdout: {}",
        run.stdout
    );
    assert!(
        run.stdout.contains("wasm-type-removed RotationRequest"),
        "stdout: {}",
        run.stdout
    );
}

#[test]
fn malformed_source_file_produces_controlled_error_not_panic() {
    // Parse recovery: malformed files should not panic the whole scanner.
    // The scanner should produce a controlled error (exit 2) with stderr output.
    let malformed = repo_path(&["fixtures", "malformed"]);
    let run = run_guard(&["scan", s(&malformed)]);

    // The scanner should exit 2 (controlled error) rather than panic or crash
    assert_eq!(
        run.code,
        Some(2),
        "expected exit 2 for malformed source, got {:?}\nstdout: {}\nstderr: {}",
        run.code,
        run.stdout,
        run.stderr
    );
    // Should have a parse error message in stderr
    assert!(
        run.stderr.contains("parsing") || run.stderr.contains("malformed"),
        "expected parse error message in stderr: {}",
        run.stderr
    );
}
