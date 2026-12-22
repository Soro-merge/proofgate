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
DASHBOARD_SCHEMA = "proofgate-dashboard/2"
TODAY = "2026-12-22"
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
) -> tuple[dict[str, object], dict]:
    """Run `guard policy check`, compare stdout to --out, and build the bundle."""
    report_rel = f"data/{bundle_id}/policy-report.json"
    config_out_rel = f"data/{bundle_id}/policy.json"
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
            BASELINE_VULNERABLE,
            CANDIDATE_VULNERABLE,
            1,
            "fail",
            6,
        ),
        (
            "remediated-fixture",
            "Remediated fixture pair (expected pass)",
            "The remediated baseline/candidate fixture pair. guard scan must report zero hazards and pass.",
            BASELINE_REMEDIATED,
            CANDIDATE_REMEDIATED,
            0,
            "pass",
            0,
        ),
    ]
    for bundle_id, title, summary, baseline, candidate, expect_exit, expect_verdict, expect_findings in scan_specs:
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
        sarif_results = runs[0].get("results") or []
        if len(sarif_results) != len(report.get("findings", [])):
            fail(
                f"{bundle_id}: SARIF results ({len(sarif_results)}) do not match "
                f"report findings ({len(report.get('findings', []))})"
            )
        for result in sarif_results:
            if result.get("ruleId") not in RULE_IDS:
                fail(f"{bundle_id}: SARIF result has unknown ruleId {result.get('ruleId')!r}")

        bundles.append(
            {
                "id": bundle_id,
                "title": title,
                "kind": "scan",
                "summary": summary,
                "notes": "",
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
            "(function upgrade) until 2027-12-31. Evaluated on 2026-12-22, the waiver moves one "
            "finding to waived and the remaining 5 findings still fail the gate."
        ),
        notes=(
            "A waiver is an explicit, auditable suppression with a mandatory reason and expiry "
            "date. This demo is evaluated with --today 2026-12-22 while the waiver expires "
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
        fail("policy-waiver-demo: expected no expired waivers on 2026-12-22")
    bundles.append(waiver_bundle)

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
