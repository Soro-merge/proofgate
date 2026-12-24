#!/usr/bin/env python3
"""Build Proofgate's read-only hosted report dashboard.

Runs the real `guard` CLI against committed fixtures and wasm artifacts, writes
the raw outputs into `<out>/data/`, copies the static frontend from `site/`,
and records artifact hashes, exit codes and reproducible commands in
`<out>/data/manifest.json`.

Scan bundles also carry the SARIF 2.1.0 output (`report.sarif`) and policy
bundles record `guard policy check` reports evaluated on a fixed `--today`
date so every artifact is reproducible.

Static site only: nothing here talks to a network or a chain. `guard attest`
is run WITHOUT --broadcast, so receipts are offline demonstrations.
"""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parent.parent
STATIC_FILES = ("index.html", "style.css", "app.js")
DASHBOARD_SCHEMA = "proofgate-dashboard/3"
TODAY = "2026-12-23"
RULE_IDS = (
    "upgrade-unprotected",
    "auth-removed",
    "auth-added",
    "storage-key-drift",
    "storage-key-type-changed",
    "entrypoint-removed",
    "entrypoint-visibility-changed",
    "entrypoint-signature-changed",
    "enum-variant-drift",
    "entrypoint-type-changed",
)
WASM_RULE_IDS = (
    "wasm-entrypoint-removed",
    "wasm-entrypoint-signature-changed",
    "wasm-entrypoint-added",
    "wasm-type-removed",
    "wasm-type-changed",
    "wasm-type-extended",
    "wasm-type-added",
    "wasm-event-removed",
    "wasm-event-changed",
    "wasm-event-added",
)
SCHEMA_FILES = (
    "policy-report.schema.json",
    "policy.schema.json",
    "receipt.schema.json",
    "report.schema.json",
)

BASELINE_REMEDIATED = "fixtures/remediated/baseline"
CANDIDATE_REMEDIATED = "fixtures/remediated/candidate"
BASELINE_VULNERABLE = "fixtures/vulnerable/baseline"
CANDIDATE_VULNERABLE = "fixtures/vulnerable/candidate"
WASM_CANDIDATE = "contracts/prebuilt/candidate.wasm"
CONTRACT_ID = "CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F"
ADMIN_ID = "GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5"
REGISTRY_ID = "CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX"
ATTESTER_ALIAS = "dashboard-offline"


def fail(message: str) -> "NoReturn":  # type: ignore[name-defined]
    print(f"build-site: error: {message}", file=sys.stderr)
    raise SystemExit(1)


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as fh:
        for chunk in iter(lambda: fh.read(65536), b""):
            h.update(chunk)
    return h.hexdigest()


class Guard:
    def __init__(self, binary: Path) -> None:
        self.binary = binary
        self.display_version = ""
        self.sha256 = sha256_file(binary)

    def run(self, args: list[str], expect_exit: int, label: str) -> subprocess.CompletedProcess[str]:
        proc = subprocess.run(
            [str(self.binary), *args],
            cwd=REPO_ROOT,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
        if proc.returncode != expect_exit:
            fail(
                f"{label}: expected exit {expect_exit}, got {proc.returncode}\n"
                f"stdout:\n{proc.stdout}\nstderr:\n{proc.stderr}"
            )
        return proc


def write_text(path: Path, text: str) -> None:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_text(text, encoding="utf-8", newline="\n")


def artifact(out_dir: Path, rel_path: str, role: str, label: str) -> dict[str, object]:
    path = out_dir / rel_path
    if not path.is_file():
        fail(f"expected artifact missing: {rel_path}")
    return {
        "role": role,
        "label": label,
        "path": rel_path,
        "sha256": sha256_file(path),
        "bytes": path.stat().st_size,
    }


def load_json(path: Path) -> dict:
    try:
        return json.loads(path.read_text(encoding="utf-8"))
    except (OSError, json.JSONDecodeError) as exc:
        fail(f"cannot read JSON artifact {path}: {exc}")


def validate_policy_sarif(bundle_id: str, sarif: dict, report: dict, tool_version: str) -> None:
    if sarif.get("version") != "2.1.0":
        fail(f"{bundle_id}: expected policy SARIF version 2.1.0, got {sarif.get('version')!r}")
    runs = sarif.get("runs")
    if not isinstance(runs, list) or len(runs) != 1:
        fail(f"{bundle_id}: expected exactly one policy SARIF run")
    run = runs[0]
    driver = (run.get("tool") or {}).get("driver") or {}
    if driver.get("version") != tool_version:
        fail(
            f"{bundle_id}: expected policy SARIF driver version {tool_version}, "
            f"got {driver.get('version')!r}"
        )
    rules = driver.get("rules") or []
    if len(rules) != 20:
        fail(f"{bundle_id}: expected 20 policy SARIF rules, got {len(rules)}")
    if [rule.get("id") for rule in rules[:10]] != list(RULE_IDS):
        fail(f"{bundle_id}: policy SARIF scan rule catalogue mismatch")
    if [rule.get("id") for rule in rules[10:]] != list(WASM_RULE_IDS):
        fail(f"{bundle_id}: policy SARIF wasm rule catalogue mismatch")
    if (run.get("automationDetails") or {}).get("id") != "guard-policy/":
        fail(f"{bundle_id}: policy SARIF automationDetails.id is not guard-policy/")
    scan = report.get("scan") or {}
    findings = scan.get("findings", [])
    waived = scan.get("waived", [])
    ignored = scan.get("ignored", [])
    wasm = report.get("wasm")
    wasm_changes = wasm.get("changes", []) if isinstance(wasm, dict) else []
    results = run.get("results") or []
    expected_results = len(findings) + len(waived) + len(wasm_changes)
    if len(results) != expected_results:
        fail(
            f"{bundle_id}: policy SARIF results ({len(results)}) != "
            f"effective ({len(findings)}) + waived ({len(waived)}) + wasm ({len(wasm_changes)})"
        )
    props = run.get("properties") or {}
    expected_props = {
        "schema_version": "proofgate-policy-sarif/1",
        "policy_schema_version": report.get("policy_schema_version"),
        "policy_verdict": report.get("verdict"),
        "policy_digest": report.get("policy_digest"),
        "fail_on": report.get("fail_on"),
        "wasm_fail_on": report.get("wasm_fail_on"),
        "evaluated_on": TODAY,
        "effective_count": len(findings),
        "waived_count": len(waived),
        "ignored_count": len(ignored),
        "wasm_change_count": len(wasm_changes),
    }
    for key, expected in expected_props.items():
        if props.get(key) != expected:
            fail(
                f"{bundle_id}: policy SARIF run properties {key} expected {expected!r}, "
                f"got {props.get(key)!r}"
            )
    suppressed = [result for result in results if "suppressions" in result]
    if len(suppressed) != len(waived):
        fail(f"{bundle_id}: policy SARIF suppressions ({len(suppressed)}) != waived ({len(waived)})")
    waived_by_id = {(item.get("finding") or {}).get("id"): item for item in waived}
    for result in suppressed:
        rprops = result.get("properties") or {}
        finding_id = rprops.get("findingId")
        waiver = waived_by_id.get(finding_id)
        if waiver is None:
            fail(f"{bundle_id}: policy SARIF suppressed result has unknown findingId {finding_id!r}")
        suppression = result["suppressions"][0]
        if suppression.get("kind") != "external" or suppression.get("status") != "accepted":
            fail(f"{bundle_id}: policy SARIF suppression kind/status mismatch for {finding_id}")
        if suppression.get("justification") != waiver.get("reason"):
            fail(f"{bundle_id}: policy SARIF suppression justification mismatch for {finding_id}")
        if rprops.get("policy") != "waived" or rprops.get("waiverIndex") != waiver.get("waiver_index"):
            fail(f"{bundle_id}: policy SARIF waived result properties mismatch for {finding_id}")
    for result in results:
        rprops = result.get("properties") or {}
        rule_index = result.get("ruleIndex")
        if rprops.get("policy") == "wasm":
            if result.get("ruleId") not in WASM_RULE_IDS:
                fail(f"{bundle_id}: policy SARIF wasm result has unknown ruleId {result.get('ruleId')!r}")
            if not isinstance(rule_index, int) or rule_index < 10 or rule_index > 19:
                fail(f"{bundle_id}: policy SARIF wasm result has invalid ruleIndex {rule_index!r}")
            if result["ruleId"] != WASM_RULE_IDS[rule_index - 10]:
                fail(f"{bundle_id}: policy SARIF wasm ruleIndex does not match ruleId")
        else:
            if result.get("ruleId") not in RULE_IDS:
                fail(f"{bundle_id}: policy SARIF result has unknown scan ruleId {result.get('ruleId')!r}")
            if not isinstance(rule_index, int) or rule_index < 0 or rule_index > 9:
                fail(f"{bundle_id}: policy SARIF scan result has invalid ruleIndex {rule_index!r}")
            if result["ruleId"] != RULE_IDS[rule_index]:
                fail(f"{bundle_id}: policy SARIF scan ruleIndex does not match ruleId")
    wasm_results = [r for r in results if (r.get("properties") or {}).get("policy") == "wasm"]
    if len(wasm_results) != len(wasm_changes):
        fail(
            f"{bundle_id}: policy SARIF wasm results ({len(wasm_results)}) != "
            f"wasm changes ({len(wasm_changes)})"
        )


def policy_bundle(
    *,
    out_dir: Path,
    guard: Guard,
    bundle_id: str,
    title: str,
    summary: str,
    notes: str,
    config_rel: str,
    baseline: str,
    candidate: str,
    baseline_wasm: str | None,
    candidate_wasm: str | None,
    expect_exit: int,
    tool_version: str,
) -> tuple[dict[str, object], dict]:
    """Run `guard policy check`, compare stdout to --out, and build the bundle."""
    report_rel = f"data/{bundle_id}/policy-report.json"
    config_out_rel = f"data/{bundle_id}/policy.json"
    sarif_rel = f"data/{bundle_id}/policy-report.sarif"
    summary_rel = f"data/{bundle_id}/policy-summary.md"
    config_src = REPO_ROOT / config_rel
    if not config_src.is_file():
        fail(f"{bundle_id}: policy config missing: {config_rel}")
    write_text(out_dir / config_out_rel, config_src.read_text(encoding="utf-8"))

    check_args = [
        "policy",
        "check",
        "--config",
        config_rel,
        "--baseline",
        baseline,
        "--candidate",
        candidate,
    ]
    if (baseline_wasm is None) != (candidate_wasm is None):
        fail(f"{bundle_id}: baseline_wasm and candidate_wasm must be provided together")
    if baseline_wasm is not None and candidate_wasm is not None:
        check_args += [
            "--baseline-wasm",
            baseline_wasm,
            "--candidate-wasm",
            candidate_wasm,
        ]
    run_args = [
        *check_args,
        "--format",
        "json",
        "--out",
        str(out_dir / report_rel),
        "--sarif-out",
        str(out_dir / sarif_rel),
        "--summary-out",
        str(out_dir / summary_rel),
        "--today",
        TODAY,
    ]
    proc = guard.run(run_args, expect_exit, f"policy check {bundle_id}")
    try:
        printed = json.loads(proc.stdout)
    except json.JSONDecodeError as exc:
        fail(f"{bundle_id}: policy stdout was not JSON: {exc}\nstdout:\n{proc.stdout}")
    report = load_json(out_dir / report_rel)
    if printed != report:
        fail(f"{bundle_id}: stdout JSON differs from --out artifact")
    if report.get("evaluated_on") != TODAY:
        fail(f"{bundle_id}: expected evaluated_on {TODAY}, got {report.get('evaluated_on')}")
    policy_sarif = load_json(out_dir / sarif_rel)
    validate_policy_sarif(bundle_id, policy_sarif, report, tool_version)
    summary_text = (out_dir / summary_rel).read_text(encoding="utf-8")
    verdict_word = str(report.get("verdict", "")).upper()
    if not summary_text.startswith(f"# Proofgate policy check: {verdict_word}\n"):
        fail(f"{bundle_id}: policy summary heading mismatch")
    if str(report.get("policy_digest", "")) not in summary_text:
        fail(f"{bundle_id}: policy summary does not contain the policy digest")

    bundle: dict[str, object] = {
        "id": bundle_id,
        "title": title,
        "kind": "policy",
        "summary": summary,
        "notes": notes,
        "commands": ["guard " + " ".join([*check_args, "--today", TODAY])],
        "artifacts": [
            artifact(out_dir, report_rel, "policy-report", "policy-report.json"),
            artifact(out_dir, config_out_rel, "policy-config", "policy.json"),
            artifact(out_dir, sarif_rel, "policy-sarif", "Policy SARIF 2.1.0"),
            artifact(out_dir, summary_rel, "policy-summary", "Policy summary (Markdown)"),
        ],
        "results": [{"label": "guard policy check", "exit_code": expect_exit}],
    }
    return bundle, report


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--guard",
        default=str(REPO_ROOT / "target" / "release" / ("guard.exe" if os.name == "nt" else "guard")),
        help="path to the built guard CLI binary",
    )
    parser.add_argument("--site", default=str(REPO_ROOT / "site"), help="static frontend source directory")
    parser.add_argument("--out", default=str(REPO_ROOT / "public"), help="output directory for the site")
    parser.add_argument(
        "--commit",
        default=os.environ.get("GITHUB_SHA", ""),
        help="source commit recorded in the manifest (defaults to $GITHUB_SHA or empty)",
    )
    opts = parser.parse_args()

    guard_bin = Path(opts.guard).resolve()
    if not guard_bin.is_file():
        fail(f"guard binary not found: {guard_bin} (build it with `cargo build -p guard`)")
    site_dir = Path(opts.site).resolve()
    for name in STATIC_FILES:
        if not (site_dir / name).is_file():
            fail(f"static frontend file missing: {site_dir / name}")

    out_dir = Path(opts.out).resolve()
    if out_dir == Path(out_dir.anchor) or out_dir == REPO_ROOT:
        fail(f"refusing to write dashboard into {out_dir}")
    out_dir.mkdir(parents=True, exist_ok=True)
    data_dir = out_dir / "data"
    if data_dir.exists():
        shutil.rmtree(data_dir)
    data_dir.mkdir(parents=True)

    for name in STATIC_FILES:
        shutil.copyfile(site_dir / name, out_dir / name)

    guard = Guard(guard_bin)
    version_proc = subprocess.run(
        [str(guard_bin), "--version"],
        cwd=REPO_ROOT,
        capture_output=True,
        text=True,
        encoding="utf-8",
        errors="replace",
        check=False,
    )
    if version_proc.returncode != 0:
        fail(f"`guard --version` failed: {version_proc.stderr}")
    version_text = version_proc.stdout.strip()
    if not version_text.startswith("guard "):
        fail(f"unexpected `guard --version` output: {version_text!r}")

    bundles: list[dict[str, object]] = []

    # --- 1 + 2: scan reports (vulnerable must fail, remediated must pass) ----
    scan_specs = [
        (
            "vulnerable-fixture",
            "Vulnerable fixture pair (expected fail)",
            "The vulnerable baseline/candidate fixture pair. guard scan must reject it with named upgrade hazards.",
            "",
            BASELINE_VULNERABLE,
            CANDIDATE_VULNERABLE,
            1,
            "fail",
            6,
            None,
            1,
        ),
        (
            "remediated-fixture",
            "Remediated fixture pair (expected pass)",
            "The remediated baseline/candidate fixture pair. guard scan must report zero hazards and pass.",
            "",
            BASELINE_REMEDIATED,
            CANDIDATE_REMEDIATED,
            0,
            "pass",
            0,
            None,
            1,
        ),
        (
            "scan-auth-helper",
            "Helper-delegated auth + cfg(test) exclusion (expected pass)",
            (
                "fixtures/auth-helper: entry points call auth::require_admin in src/auth.rs, and a "
                "#[cfg(test)] module holds an auth-less swap helper and a reordered DataKey enum. "
                "Both test-only items are ignored and helper auth resolves transitively, so guard scan "
                "passes with 0 findings."
            ),
            (
                "Source-level name-based analysis across the tree: calls resolve by function name, "
                "auth is transitive through helper calls, and #[cfg(test)] / #[cfg(all(test, ...))] "
                "items plus tests/ trees, tests.rs and test.rs files are excluded with line numbers "
                "preserved. No control-flow, module-path or external-helper analysis is performed."
            ),
            "fixtures/auth-helper/baseline",
            "fixtures/auth-helper/candidate",
            0,
            "pass",
            0,
            None,
            2,
        ),
        (
            "scan-entrypoint-type-changed",
            "Entry-point type change, same arity (expected pass with 2 medium findings)",
            (
                "fixtures/type-break: pay changes its second parameter from i128 to u64 and tally "
                "changes its return type from i128 to u64. Parameter counts and require_auth are "
                "unchanged, so the v3 entrypoint-type-changed rule reports both as medium findings "
                "while the scan verdict stays pass (fail_on high)."
            ),
            (
                "The new entrypoint-type-changed rule compares whitespace-normalised parameter type "
                "lists and return types for public entry points present in both trees with the same "
                "parameter count. This fixture is the regression control for the old blind spot: "
                "same-arity ABI type changes."
            ),
            "fixtures/type-break/baseline",
            "fixtures/type-break/candidate",
            0,
            "pass",
            2,
            "entrypoint-type-changed",
            1,
        ),
    ]
    for (
        bundle_id,
        title,
        summary,
        notes,
        baseline,
        candidate,
        expect_exit,
        expect_verdict,
        expect_findings,
        expect_rule,
        expect_files,
    ) in scan_specs:
        rel = f"data/{bundle_id}/report.json"
        guard.run(
            ["scan", "--baseline", baseline, "--candidate", candidate, "--out", str(out_dir / rel)],
            expect_exit,
            f"scan {bundle_id}",
        )
        report = load_json(out_dir / rel)
        if report.get("verdict") != expect_verdict:
            fail(f"{bundle_id}: expected verdict {expect_verdict}, got {report.get('verdict')}")
        if len(report.get("findings", [])) != expect_findings:
            fail(f"{bundle_id}: expected {expect_findings} findings, got {len(report.get('findings', []))}")
        report_summary = report.get("summary") or {}
        if report_summary.get("files_scanned") != expect_files:
            fail(
                f"{bundle_id}: expected files_scanned {expect_files}, "
                f"got {report_summary.get('files_scanned')!r}"
            )
        if expect_rule is not None:
            for finding in report.get("findings", []):
                if finding.get("rule") != expect_rule or finding.get("severity") != "medium":
                    fail(f"{bundle_id}: expected only medium {expect_rule} findings")
            if report_summary.get("medium") != expect_findings or report_summary.get("high") != 0:
                fail(f"{bundle_id}: expected summary medium={expect_findings} high=0")

        sarif_rel = f"data/{bundle_id}/report.sarif"
        guard.run(
            [
                "scan",
                "--baseline",
                baseline,
                "--candidate",
                candidate,
                "--format",
                "sarif",
                "--sarif-out",
                str(out_dir / sarif_rel),
            ],
            expect_exit,
            f"scan sarif {bundle_id}",
        )
        sarif = load_json(out_dir / sarif_rel)
        if sarif.get("version") != "2.1.0":
            fail(f"{bundle_id}: expected SARIF version 2.1.0, got {sarif.get('version')!r}")
        runs = sarif.get("runs")
        if not isinstance(runs, list) or len(runs) != 1:
            fail(f"{bundle_id}: expected exactly one SARIF run")
        driver = (runs[0].get("tool") or {}).get("driver") or {}
        if driver.get("version") != version_text.split()[1]:
            fail(
                f"{bundle_id}: expected SARIF driver version {version_text.split()[1]}, "
                f"got {driver.get('version')!r}"
            )
        driver_rules = driver.get("rules") or []
        if [rule.get("id") for rule in driver_rules] != list(RULE_IDS):
            fail(f"{bundle_id}: SARIF rule catalogue does not match the 10-rule catalogue")
        sarif_results = runs[0].get("results") or []
        if len(sarif_results) != len(report.get("findings", [])):
            fail(
                f"{bundle_id}: SARIF results ({len(sarif_results)}) do not match "
                f"report findings ({len(report.get('findings', []))})"
            )
        for result in sarif_results:
            if result.get("ruleId") not in RULE_IDS:
                fail(f"{bundle_id}: SARIF result has unknown ruleId {result.get('ruleId')!r}")
            if result.get("ruleIndex") != RULE_IDS.index(result.get("ruleId")):
                fail(f"{bundle_id}: SARIF result ruleIndex does not match the rule catalogue")

        bundles.append(
            {
                "id": bundle_id,
                "title": title,
                "kind": "scan",
                "summary": summary,
                "notes": notes,
                "commands": [
                    f"guard scan --baseline {baseline} --candidate {candidate}",
                    (
                        f"guard scan --baseline {baseline} --candidate {candidate} "
                        "--format sarif --sarif-out report.sarif"
                    ),
                ],
                "artifacts": [
                    artifact(out_dir, rel, "report", "report.json"),
                    artifact(out_dir, sarif_rel, "sarif", "report.sarif"),
                ],
                "results": [{"label": "guard scan", "exit_code": expect_exit}],
            }
        )

    # --- 3: offline attestation + verification of the remediated pair --------
    attest_id = "remediated-attestation"
    attest_report_rel = f"data/{attest_id}/report.json"
    attest_receipt_rel = f"data/{attest_id}/receipt.json"
    attest_verify_rel = f"data/{attest_id}/verify.txt"
    guard.run(
        ["scan", "--baseline", BASELINE_REMEDIATED, "--candidate", CANDIDATE_REMEDIATED, "--out", str(out_dir / attest_report_rel)],
        0,
        "scan for attestation bundle",
    )
    attest_args = [
        "attest",
        "--baseline",
        BASELINE_REMEDIATED,
        "--candidate",
        CANDIDATE_REMEDIATED,
        "--wasm",
        WASM_CANDIDATE,
        "--contract-id",
        CONTRACT_ID,
        "--admin-id",
        ADMIN_ID,
        "--attester",
        ATTESTER_ALIAS,
        "--registry",
        REGISTRY_ID,
        "--out",
        str(out_dir / attest_receipt_rel),
    ]
    guard.run(attest_args, 0, "offline attestation")
    receipt = load_json(out_dir / attest_receipt_rel)
    report = load_json(out_dir / attest_report_rel)
    if receipt.get("verdict") != "pass" or receipt.get("report_digest") != report.get("report_digest"):
        fail("attestation receipt does not bind the remediated report digest/verdict")
    verify_proc = guard.run(
        [
            "verify",
            "--receipt",
            str(out_dir / attest_receipt_rel),
            "--baseline",
            BASELINE_REMEDIATED,
            "--candidate",
            CANDIDATE_REMEDIATED,
            "--wasm",
            WASM_CANDIDATE,
        ],
        0,
        "verify offline attestation",
    )
    if "VERIFIED: every field in the receipt recomputes" not in verify_proc.stdout:
        fail("verify output missing the VERIFIED line")
    if "MISMATCH" in verify_proc.stdout:
        fail("verify output unexpectedly contains MISMATCH")
    write_text(out_dir / attest_verify_rel, verify_proc.stdout)
    bundles.append(
        {
            "id": attest_id,
            "title": "Offline attestation + independent verification (remediated pair)",
            "kind": "attestation",
            "summary": "An offline attestation receipt for the remediated pair, then guard verify recomputing every field from source and wasm.",
            "notes": (
                "Offline only: guard attest was run WITHOUT --broadcast, so nothing was submitted to a "
                "network and no on-chain claim is made. The receipt's tool_binary_hash reflects the "
                "guard binary built for this deployment."
            ),
            "commands": [
                (
                    "guard attest --baseline "
                    f"{BASELINE_REMEDIATED} --candidate {CANDIDATE_REMEDIATED} --wasm {WASM_CANDIDATE} "
                    f"--contract-id {CONTRACT_ID} --admin-id {ADMIN_ID} --attester {ATTESTER_ALIAS} "
                    f"--registry {REGISTRY_ID} --out out/receipt.json"
                ),
                (
                    f"guard verify --receipt out/receipt.json --baseline {BASELINE_REMEDIATED} "
                    f"--candidate {CANDIDATE_REMEDIATED} --wasm {WASM_CANDIDATE}"
                ),
            ],
            "artifacts": [
                artifact(out_dir, attest_report_rel, "report", "report.json"),
                artifact(out_dir, attest_receipt_rel, "receipt", "receipt.json"),
                artifact(out_dir, attest_verify_rel, "verify", "verify.txt"),
            ],
            "results": [
                {"label": "guard attest (offline)", "exit_code": 0},
                {"label": "guard verify", "exit_code": 0},
            ],
        }
    )

    # --- 4: tampered copy of that receipt must be rejected --------------------
    tampered_id = "tampered-receipt"
    tampered_receipt_rel = f"data/{tampered_id}/receipt.json"
    tampered_verify_rel = f"data/{tampered_id}/verify.txt"
    tampered = json.loads(json.dumps(receipt))
    tampered["report_digest"] = "0" * 64
    write_text(out_dir / tampered_receipt_rel, json.dumps(tampered, indent=2, ensure_ascii=False) + "\n")
    tampered_proc = guard.run(
        [
            "verify",
            "--receipt",
            str(out_dir / tampered_receipt_rel),
            "--baseline",
            BASELINE_REMEDIATED,
            "--candidate",
            CANDIDATE_REMEDIATED,
            "--wasm",
            WASM_CANDIDATE,
        ],
        1,
        "verify tampered receipt",
    )
    if "MISMATCH report_digest:" not in tampered_proc.stdout:
        fail("tampered receipt verification did not report MISMATCH report_digest")
    if "do not trust this attestation" not in tampered_proc.stdout:
        fail("tampered receipt verification missing rejection verdict line")
    write_text(out_dir / tampered_verify_rel, tampered_proc.stdout)
    bundles.append(
        {
            "id": tampered_id,
            "title": "Tampered receipt (rejected)",
            "kind": "verify-mismatch",
            "summary": "A copy of the offline receipt with report_digest replaced by 64 zeros. guard verify must reject it.",
            "notes": (
                "Generated from the same offline receipt by replacing only the report_digest field with "
                "64 zero characters. guard verify recomputes the digest from source and reports MISMATCH, "
                "exiting 1. This is the negative control for the attestation bundle above."
            ),
            "commands": [
                (
                    f"guard verify --receipt out/tampered.json --baseline {BASELINE_REMEDIATED} "
                    f"--candidate {CANDIDATE_REMEDIATED} --wasm {WASM_CANDIDATE}"
                )
            ],
            "artifacts": [
                artifact(out_dir, tampered_receipt_rel, "receipt", "receipt.json"),
                artifact(out_dir, tampered_verify_rel, "verify", "verify.txt"),
            ],
            "results": [{"label": "guard verify (tampered)", "exit_code": 1}],
        }
    )

    # --- 5-7: wasm interface diffs (E5) ---------------------------------------
    wasm_specs = [
        (
            "wasm-registry-upgrade",
            "Wasm interface diff: registry v1 -> registry-timelock v2 (compatible)",
            "Compares the compiled registry v1 and rotation-timelock v2 wasms. The v2 additions are reported as low-severity compatible changes.",
            "contracts/prebuilt/registry.wasm",
            "contracts/prebuilt/registry-timelock.wasm",
            0,
            "pass",
            7,
            0,
        ),
        (
            "wasm-guarded-doc-only",
            "Wasm interface diff: guarded -> doc-only candidate (identical interface)",
            "Compares the compiled guarded wasm with the candidate wasm whose only difference is a doc string. The interfaces must be identical.",
            "contracts/prebuilt/guarded.wasm",
            "contracts/prebuilt/candidate.wasm",
            0,
            "pass",
            0,
            0,
        ),
        (
            "wasm-registry-downgrade",
            "Wasm interface diff: registry-timelock v2 -> registry v1 (breaking)",
            "The reverse comparison: taking the v2 interface back to v1 removes entry points and a public type, so the diff fails.",
            "contracts/prebuilt/registry-timelock.wasm",
            "contracts/prebuilt/registry.wasm",
            1,
            "fail",
            7,
            7,
        ),
    ]
    for bundle_id, title, summary, baseline, candidate, expect_exit, expect_verdict, expect_changes, expect_high in wasm_specs:
        rel = f"data/{bundle_id}/diff.json"
        proc = guard.run(
            ["wasm", "diff", baseline, candidate, "--format", "json", "--out", str(out_dir / rel)],
            expect_exit,
            f"wasm diff {bundle_id}",
        )
        # The JSON written to --out must match what was printed to stdout.
        try:
            printed = json.loads(proc.stdout)
        except json.JSONDecodeError as exc:
            fail(f"{bundle_id}: wasm diff stdout was not JSON: {exc}")
        diff = load_json(out_dir / rel)
        if printed != diff:
            fail(f"{bundle_id}: stdout JSON differs from --out artifact")
        if diff.get("verdict") != expect_verdict:
            fail(f"{bundle_id}: expected verdict {expect_verdict}, got {diff.get('verdict')}")
        changes = diff.get("changes", [])
        if len(changes) != expect_changes:
            fail(f"{bundle_id}: expected {expect_changes} changes, got {len(changes)}")
        high_count = sum(1 for c in changes if c.get("severity") == "high")
        if high_count != expect_high:
            fail(f"{bundle_id}: expected {expect_high} high changes, got {high_count}")
        bundles.append(
            {
                "id": bundle_id,
                "title": title,
                "kind": "wasm-diff",
                "summary": summary,
                "notes": (
                    "Compares the exported interface (contractspecv0) only. Internal storage layout is "
                    "not recoverable from wasm; see docs/research/wasm-storage-layout.md."
                ),
                "commands": [f"guard wasm diff {baseline} {candidate}"],
                "artifacts": [artifact(out_dir, rel, "diff", "diff.json")],
                "results": [{"label": "guard wasm diff", "exit_code": expect_exit}],
            }
        )

    # --- 8-10: policy-as-code gate (E12) ---------------------------------------
    strict_bundle, strict_report = policy_bundle(
        out_dir=out_dir,
        guard=guard,
        bundle_id="policy-strict-vulnerable",
        title="Policy gate (strict): vulnerable pair fails",
        summary=(
            "examples/policy/strict.json sets fail_on=medium and is evaluated against the "
            "vulnerable fixture pair. The policy gate must fail with 6 effective findings."
        ),
        notes=(
            "The strict policy fails at fail_on=medium, which is stricter than the scanner's "
            "default high threshold (the scan itself also fails on high findings). This is an "
            "offline local policy evaluation only: no chain or registry interaction is involved."
        ),
        config_rel="examples/policy/strict.json",
        baseline=BASELINE_VULNERABLE,
        candidate=CANDIDATE_VULNERABLE,
        baseline_wasm=None,
        candidate_wasm=None,
        expect_exit=1,
        tool_version=version_text.split()[1],
    )
    if strict_report.get("verdict") != "fail":
        fail(f"policy-strict-vulnerable: expected verdict fail, got {strict_report.get('verdict')!r}")
    strict_scan = strict_report.get("scan") or {}
    if len(strict_scan.get("findings", [])) != 6:
        fail(
            "policy-strict-vulnerable: expected 6 effective findings, "
            f"got {len(strict_scan.get('findings', []))}"
        )
    if len(strict_scan.get("waived", [])) != 0:
        fail("policy-strict-vulnerable: expected 0 waived findings")
    if len(strict_scan.get("ignored", [])) != 0:
        fail("policy-strict-vulnerable: expected 0 ignored findings")
    if strict_report.get("wasm") is not None:
        fail("policy-strict-vulnerable: expected wasm to be null")
    if not strict_report.get("failures"):
        fail("policy-strict-vulnerable: expected non-empty failures")
    bundles.append(strict_bundle)

    remediated_bundle, remediated_report = policy_bundle(
        out_dir=out_dir,
        guard=guard,
        bundle_id="policy-remediated-pass",
        title="Policy gate (remediated pair + compatible wasm diff) passes",
        summary=(
            "examples/policy/strict.json on the remediated fixture pair with the guarded -> "
            "candidate wasm diff. The policy gate must pass with zero findings and zero wasm changes."
        ),
        notes=(
            "The strict policy (fail_on=medium) passes on the remediated pair and the wasm "
            "interface gate passes with zero changes between contracts/prebuilt/guarded.wasm and "
            "contracts/prebuilt/candidate.wasm. Offline local policy evaluation only; no chain "
            "or registry interaction is involved."
        ),
        config_rel="examples/policy/strict.json",
        baseline=BASELINE_REMEDIATED,
        candidate=CANDIDATE_REMEDIATED,
        baseline_wasm="contracts/prebuilt/guarded.wasm",
        candidate_wasm="contracts/prebuilt/candidate.wasm",
        expect_exit=0,
        tool_version=version_text.split()[1],
    )
    if remediated_report.get("verdict") != "pass":
        fail(
            "policy-remediated-pass: expected verdict pass, "
            f"got {remediated_report.get('verdict')!r}"
        )
    remediated_scan = remediated_report.get("scan") or {}
    if len(remediated_scan.get("findings", [])) != 0:
        fail(
            "policy-remediated-pass: expected 0 effective findings, "
            f"got {len(remediated_scan.get('findings', []))}"
        )
    remediated_wasm = remediated_report.get("wasm")
    if not isinstance(remediated_wasm, dict):
        fail("policy-remediated-pass: expected wasm diff report, got null")
    if remediated_wasm.get("verdict") != "pass":
        fail(
            f"policy-remediated-pass: expected wasm verdict pass, got {remediated_wasm.get('verdict')!r}"
        )
    if len(remediated_wasm.get("changes", [])) != 0:
        fail(
            "policy-remediated-pass: expected 0 wasm changes, "
            f"got {len(remediated_wasm.get('changes', []))}"
        )
    if remediated_report.get("failures"):
        fail("policy-remediated-pass: expected empty failures")
    bundles.append(remediated_bundle)

    waiver_bundle, waiver_report = policy_bundle(
        out_dir=out_dir,
        guard=guard,
        bundle_id="policy-waiver-demo",
        title="Policy waiver applied: one hazard waived, the rest still fail",
        summary=(
            "examples/policy/waiver-demo.json waives upgrade-unprotected in src/lib.rs "
            "(function upgrade) until 2027-12-31. Evaluated on 2026-12-23, the waiver moves one "
            "finding to waived and the remaining 5 findings still fail the gate."
        ),
        notes=(
            "A waiver is an explicit, auditable suppression with a mandatory reason and expiry "
            "date. This demo is evaluated with --today 2026-12-23 while the waiver expires "
            "2027-12-31, so it is active: one upgrade-unprotected finding in src/lib.rs "
            "(function upgrade) is waived and the remaining 5 hazards still fail the strict "
            "fail_on=medium gate. Offline local policy evaluation only; no chain or registry "
            "interaction is involved."
        ),
        config_rel="examples/policy/waiver-demo.json",
        baseline=BASELINE_VULNERABLE,
        candidate=CANDIDATE_VULNERABLE,
        baseline_wasm=None,
        candidate_wasm=None,
        expect_exit=1,
        tool_version=version_text.split()[1],
    )
    if waiver_report.get("verdict") != "fail":
        fail(f"policy-waiver-demo: expected verdict fail, got {waiver_report.get('verdict')!r}")
    waiver_scan = waiver_report.get("scan") or {}
    if len(waiver_scan.get("findings", [])) != 5:
        fail(
            f"policy-waiver-demo: expected 5 effective findings, got {len(waiver_scan.get('findings', []))}"
        )
    waived = waiver_scan.get("waived", [])
    if len(waived) != 1:
        fail(f"policy-waiver-demo: expected 1 waived finding, got {len(waived)}")
    if waived[0].get("waiver_index") != 0:
        fail(
            f"policy-waiver-demo: expected waived[0].waiver_index 0, got {waived[0].get('waiver_index')!r}"
        )
    if len(waiver_scan.get("ignored", [])) != 0:
        fail("policy-waiver-demo: expected 0 ignored findings")
    if waiver_report.get("wasm") is not None:
        fail("policy-waiver-demo: expected wasm to be null")
    if not waiver_report.get("failures"):
        fail("policy-waiver-demo: expected non-empty failures")
    if waiver_report.get("expired_waivers"):
        fail("policy-waiver-demo: expected no expired waivers on 2026-12-23")
    bundles.append(waiver_bundle)

    type_break_bundle, type_break_report = policy_bundle(
        out_dir=out_dir,
        guard=guard,
        bundle_id="policy-entrypoint-type-changed",
        title="Policy gate (strict): same-arity entry-point type changes fail",
        summary=(
            "examples/policy/strict.json (fail_on=medium) evaluated on fixtures/type-break: "
            "the scanner reports 2 medium entrypoint-type-changed findings and the policy gate "
            "fails on them even though the standalone scan verdict is pass."
        ),
        notes=(
            "The standalone scan uses the default high threshold, so the new medium "
            "entrypoint-type-changed findings pass the scan (exit 0). The strict policy sets "
            "fail_on=medium, so the same two findings fail the policy gate (exit 1). The policy "
            "SARIF document carries both results with ruleIndex 9 and warning level. Offline "
            "local policy evaluation only; no chain or registry interaction is involved."
        ),
        config_rel="examples/policy/strict.json",
        baseline="fixtures/type-break/baseline",
        candidate="fixtures/type-break/candidate",
        baseline_wasm=None,
        candidate_wasm=None,
        expect_exit=1,
        tool_version=version_text.split()[1],
    )
    if type_break_report.get("verdict") != "fail":
        fail(
            "policy-entrypoint-type-changed: expected verdict fail, "
            f"got {type_break_report.get('verdict')!r}"
        )
    type_break_scan = type_break_report.get("scan") or {}
    type_break_findings = type_break_scan.get("findings", [])
    if len(type_break_findings) != 2:
        fail(
            "policy-entrypoint-type-changed: expected 2 effective findings, "
            f"got {len(type_break_findings)}"
        )
    if type_break_report.get("counts", {}).get("medium") != 2:
        fail("policy-entrypoint-type-changed: expected counts.medium == 2")
    if any(f.get("rule") != "entrypoint-type-changed" for f in type_break_findings):
        fail("policy-entrypoint-type-changed: expected only entrypoint-type-changed findings")
    if len(type_break_scan.get("waived", [])) != 0 or len(type_break_scan.get("ignored", [])) != 0:
        fail("policy-entrypoint-type-changed: expected no waived or ignored findings")
    if type_break_report.get("wasm") is not None:
        fail("policy-entrypoint-type-changed: expected wasm to be null")
    if not type_break_report.get("failures"):
        fail("policy-entrypoint-type-changed: expected non-empty failures")
    bundles.append(type_break_bundle)

    schema_src_dir = REPO_ROOT / "schemas"
    out_schema_dir = out_dir / "schemas"
    if out_schema_dir.exists():
        shutil.rmtree(out_schema_dir)
    out_schema_dir.mkdir(parents=True)
    schema_names = sorted(path.name for path in schema_src_dir.glob("*.schema.json"))
    if tuple(schema_names) != SCHEMA_FILES:
        fail(f"expected schemas {SCHEMA_FILES}, found {schema_names}")
    for name in SCHEMA_FILES:
        shutil.copyfile(schema_src_dir / name, out_schema_dir / name)

    manifest = {
        "schema_version": DASHBOARD_SCHEMA,
        "tool_version": version_text.split()[1],
        "guard_binary_sha256": guard.sha256,
        "source_commit": opts.commit,
        "bundles": bundles,
    }
    write_text(data_dir / "manifest.json", json.dumps(manifest, indent=2, ensure_ascii=False) + "\n")

    print(f"build-site: wrote {len(bundles)} bundles to {out_dir}")
    print(f"build-site: manifest {data_dir / 'manifest.json'}")
    print(f"build-site: guard {version_text.split()[1]} sha256={guard.sha256}")
    for bundle in bundles:
        exits = ",".join(f"{r['label']}={r['exit_code']}" for r in bundle["results"])  # type: ignore[index]
        print(f"  - {bundle['id']} [{bundle['kind']}] {exits}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
