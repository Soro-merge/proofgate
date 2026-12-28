#!/usr/bin/env python3
"""Reproducible real-world corpus scan for guard 3.0.0 (Proofgate G4).

Clones a pinned list of public Soroban (Stellar) Rust contract repositories
(blobless, no checkout), materialises two real refs (release tags or real
commits) per repository as plain directory trees, runs the real
`guard.exe scan --baseline ... --candidate ... --format json`, and records the
raw stdout/stderr/exit code plus a machine-readable summary.

The scan is a *diff* between two real states of the same repository. Findings
are classified by hand in docs/field-reports/real-scans-v3.md; this script
only produces raw evidence and never edits repository files.

Usage (from the proofgate repo root):
    python scripts/corpus-scan-v3.py
    python scripts/corpus-scan-v3.py --only OpenZeppelin/stellar-contracts
    python scripts/corpus-scan-v3.py --work-dir D:/scratch/corpus-v3 --keep-trees

Requirements: git on PATH, guard.exe built at target/release/guard.exe
(or pass --guard), network access to github.com, Python 3.11+.
"""

from __future__ import annotations

import argparse
from collections import Counter
import concurrent.futures
from datetime import datetime, timezone
import hashlib
import io
import json
import os
import shutil
import subprocess
import sys
import tarfile
from pathlib import Path

EXPECTED_VERSION = "guard 3.0.0"
EXPECTED_GUARD_SHA256 = (
    "e31dab2cb637421fdeb6e800b9dc82ce3cb05adaaeb2b716571eb4ce3f2c5489"
)

# Each entry: repository, human label for the pair, base ref, candidate ref.
# refs use git rev syntax (tags or commit-ish like `abc1234^`). When the
# repository is cloned, the script resolves and records the full 40-char SHAs.
REPOS = [
    {
        "repo": "OpenZeppelin/stellar-contracts",
        "base_ref": "v0.8.0",
        "cand_ref": "v0.9.0-rc.1",
        "kind": "consecutive release tags (v0.8.0 -> v0.9.0-rc.1)",
    },
    {
        "repo": "blend-capital/blend-contracts-v2",
        "base_ref": "c19abee^",
        "cand_ref": "c19abee",
        "kind": "real merge commit PR #52 (auction-entry-max) vs first parent",
    },
    {
        "repo": "blend-capital/blend-contracts",
        "base_ref": "1c1daba^1",
        "cand_ref": "1c1daba",
        "kind": "real merge commit PR #225 (map-env-bug) vs first parent",
    },
    {
        "repo": "soroswap/core",
        "base_ref": "fdc28f6^",
        "cand_ref": "fdc28f6",
        "kind": "real commit add_get_reserves_with_pair vs parent",
    },
    {
        "repo": "stellar/soroban-examples",
        "base_ref": "v22.0.1",
        "cand_ref": "v23.0.0",
        "kind": "consecutive release tags (v22.0.1 -> v23.0.0)",
    },
    {
        "repo": "stellar/soroban-example-dapp",
        "base_ref": "ceb40b8^",
        "cand_ref": "ceb40b8",
        "kind": "real commit preview-11 build update vs parent",
    },
    {
        "repo": "Trustless-Work/trustlesswork-smart-contract-stellar",
        "base_ref": "22a0b23^",
        "cand_ref": "22a0b23",
        "kind": "real security fix (freeze milestone status) vs parent",
    },
    {
        "repo": "script3/soroban-governor",
        "base_ref": "v1.1.0",
        "cand_ref": "v1.1.1",
        "kind": "consecutive release tags (v1.1.0 -> v1.1.1)",
    },
    {
        "repo": "axelarnetwork/axelar-amplifier-stellar",
        "base_ref": "213994e^",
        "cand_ref": "213994e",
        "kind": "real feature commit (add transfer_mintership, C2) vs parent",
    },
    {
        "repo": "Stellar-Sentinel/sentinel-contracts",
        "base_ref": "60d5116^1",
        "cand_ref": "60d5116",
        "kind": "real merge commit (contracts PR #191) vs first parent",
    },
    {
        "repo": "Stellar-Kolo/kolo-contracts",
        "base_ref": "87acbc3^",
        "cand_ref": "87acbc3",
        "kind": "real feature commit (partial payouts) vs parent",
    },
    {
        "repo": "Stellar-tradehub/stellar-trade-contracts",
        "base_ref": "fec1a7e^",
        "cand_ref": "fec1a7e",
        "kind": "real commit (rebrand contracts as Stellar Trade) vs parent",
    },
    {
        "repo": "Meet-hybrid/soroban-forge",
        "base_ref": "8014435^",
        "cand_ref": "8014435",
        "kind": "real feature commit (marketplace royalty delay) vs parent",
    },
    {
        "repo": "Pactwright/Pactwright-contracts",
        "base_ref": "d8cd197^1",
        "cand_ref": "d8cd197",
        "kind": "real contract security fix (bind pact_id, audit H-02) vs first parent",
    },
    {
        "repo": "yieldstream-org/yieldstream-contract",
        "base_ref": "22e8533^",
        "cand_ref": "22e8533",
        "kind": "real feature commit (add vesting contract) vs parent",
    },
    {
        "repo": "Kinlock-Org/kinlock-contracts",
        "base_ref": "bindings-v0.1.0",
        "cand_ref": "bindings-v0.2.0",
        "kind": "consecutive release tags (bindings-v0.1.0 -> bindings-v0.2.0)",
    },
    {
        "repo": "D-Indexer/Indexer-Contract",
        "base_ref": "d6fee20^1",
        "cand_ref": "d6fee20",
        "kind": "real merge commit (PR #436) vs first parent",
    },
    {
        "repo": "Stellar-Policy-Pay/contracts",
        "base_ref": "1c28689^",
        "cand_ref": "1c28689",
        "kind": "real feature commit (daily budgets, CCTP bridge, x402) vs parent",
    },
    {
        "repo": "Reflector-Network/reflector-contract",
        "base_ref": "v6.0.1",
        "cand_ref": "v7.1.0",
        "kind": "consecutive release tags (v6.0.1 -> v7.1.0)",
    },
    {
        "repo": "QuickLendX/quicklendx-protocol",
        "base_ref": "7f89336^",
        "cand_ref": "7f89336",
        "kind": "real commit (remove flat verification module) vs parent",
    },
]


def slug(repo: str) -> str:
    return repo.replace("/", "__")


def run(cmd, cwd=None, timeout=900):
    return subprocess.run(
        cmd, cwd=cwd, capture_output=True, timeout=timeout
    )


def git(repo_dir: Path, *args, timeout=900):
    return run(["git", "-C", str(repo_dir), *args], timeout=timeout)


def git_text(repo_dir: Path, *args):
    p = git(repo_dir, *args)
    if p.returncode != 0:
        raise RuntimeError(
            f"git {' '.join(args)} failed: {p.stderr.decode('utf-8', 'replace')[:400]}"
        )
    return p.stdout.decode("utf-8", "replace").strip()


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with open(path, "rb") as fh:
        for chunk in iter(lambda: fh.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def check_guard(guard: Path):
    if not guard.is_file():
        sys.exit(f"guard binary not found: {guard}")
    ver = run([str(guard), "--version"])
    version = ver.stdout.decode("utf-8", "replace").strip()
    digest = sha256_file(guard)
    print(f"guard: {guard}")
    print(f"  --version: {version}")
    print(f"  sha256:    {digest}")
    if version != EXPECTED_VERSION:
        sys.exit(
            f"unexpected guard version {version!r} (expected {EXPECTED_VERSION!r}); aborting"
        )
    if digest != EXPECTED_GUARD_SHA256:
        print(
            "WARNING: guard binary sha256 differs from the scan binary recorded in "
            f"real-scans-v3.md ({EXPECTED_GUARD_SHA256}); results are not the same build."
        )
    return version, digest


def ensure_clone(repo_dir: Path, url: str):
    if (repo_dir / ".git").exists():
        return
    repo_dir.parent.mkdir(parents=True, exist_ok=True)
    p = run(
        [
            "git",
            "clone",
            "--filter=blob:none",
            "--no-checkout",
            "--quiet",
            url,
            str(repo_dir),
        ],
        timeout=1200,
    )
    if p.returncode != 0:
        raise RuntimeError(
            f"clone failed {url}: {p.stderr.decode('utf-8', 'replace')[:400]}"
        )


def resolve_sha(repo_dir: Path, ref: str) -> str:
    p = git(repo_dir, "rev-parse", f"{ref}^{{commit}}")
    if p.returncode != 0:
        # Try fetching the ref from origin (tags/heads that moved or were not cloned).
        git(repo_dir, "fetch", "--filter=blob:none", "--tags", "--quiet", "origin")
        p = git(repo_dir, "rev-parse", f"{ref}^{{commit}}")
    if p.returncode != 0:
        raise RuntimeError(
            f"cannot resolve {ref}: {p.stderr.decode('utf-8', 'replace')[:300]}"
        )
    return p.stdout.decode().strip()


def materialize(repo_dir: Path, sha: str, dest: Path, attempts: int = 3):
    last_err = ""
    for attempt in range(attempts):
        if dest.exists():
            shutil.rmtree(dest)
        dest.mkdir(parents=True, exist_ok=True)
        p = git(repo_dir, "archive", "--format=tar", sha, timeout=1800)
        if p.returncode == 0:
            with tarfile.open(fileobj=io.BytesIO(p.stdout), mode="r:") as tf:
                for member in tf.getmembers():
                    # Defensive: refuse absolute paths or parent traversal.
                    name = member.name.replace("\\", "/")
                    if name.startswith("/") or ".." in Path(name).parts:
                        continue
                    tf.extract(member, path=dest)
            return
        last_err = p.stderr.decode("utf-8", "replace")[:300]
        if "promisor" in last_err or "Connection" in last_err or "RPC failed" in last_err or "early EOF" in last_err:
            continue  # transient network failure while fetching blobs; retry
        break
    raise RuntimeError(f"git archive {sha} failed: {last_err}")


def scan_one(entry: dict, args, guard: Path, work: Path, results_dir: Path):
    repo = entry["repo"]
    s = slug(repo)
    repo_dir = work / "repos" / s
    record = {
        "repo": repo,
        "url": f"https://github.com/{repo}",
        "kind": entry["kind"],
        "base_ref": entry["base_ref"],
        "cand_ref": entry["cand_ref"],
    }
    try:
        ensure_clone(repo_dir, record["url"])
        base_sha = resolve_sha(repo_dir, entry["base_ref"])
        cand_sha = resolve_sha(repo_dir, entry["cand_ref"])
        record["base_sha"] = base_sha
        record["cand_sha"] = cand_sha
        record["base_date"] = git_text(repo_dir, "log", "-1", "--format=%ad", "--date=short", base_sha)
        record["cand_date"] = git_text(repo_dir, "log", "-1", "--format=%ad", "--date=short", cand_sha)
        record["cand_subject"] = git_text(repo_dir, "log", "-1", "--format=%s", cand_sha)

        names = git_text(
            repo_dir, "-c", "diff.renames=false", "diff", "--name-only", base_sha, cand_sha
        )
        changed = [n for n in names.splitlines() if n]
        record["changed_files_total"] = len(changed)
        record["changed_rs_files"] = [n for n in changed if n.endswith(".rs")]

        base_tree = work / "trees" / s / "base"
        cand_tree = work / "trees" / s / "cand"
        materialize(repo_dir, base_sha, base_tree)
        materialize(repo_dir, cand_sha, cand_tree)

        cmd = [
            str(guard),
            "scan",
            "--baseline",
            str(base_tree),
            "--candidate",
            str(cand_tree),
            "--format",
            "json",
        ]
        p = run(cmd, timeout=1800)
        record["exit_code"] = p.returncode
        stdout = p.stdout.decode("utf-8", "replace")
        stderr = p.stderr.decode("utf-8", "replace")
        record["stderr"] = stderr.strip()
        raw_path = results_dir / f"{s}.json"
        raw_path.write_text(stdout, encoding="utf-8")
        if stderr.strip():
            (results_dir / f"{s}.stderr.txt").write_text(stderr, encoding="utf-8")
        record["raw_result"] = str(raw_path)
        try:
            rep = json.loads(stdout)
        except Exception as exc:  # parse error / usage error output is not JSON
            rep = None
            record["json_parse_error"] = str(exc)
        if rep is not None:
            record["verdict"] = rep.get("verdict")
            record["summary"] = rep.get("summary")
            record["report_digest"] = rep.get("report_digest")
            record["findings"] = rep.get("findings", [])
            record["ok"] = True
        else:
            record["verdict"] = None
            record["findings"] = []
            record["ok"] = False
            record["error"] = (
                stderr.strip() or f"guard emitted no JSON report (exit {p.returncode})"
            )

        if args.self_scan:
            # Control: scan the baseline tree against itself. Any finding here is
            # independent of the repository change (duplicate-name matching or
            # the candidate-only upgrade-unprotected check).
            cmd_self = [
                str(guard),
                "scan",
                "--baseline",
                str(base_tree),
                "--candidate",
                str(base_tree),
                "--format",
                "json",
            ]
            ps = run(cmd_self, timeout=1800)
            self_dir = results_dir / "selfscan"
            self_dir.mkdir(parents=True, exist_ok=True)
            self_path = self_dir / f"{s}.json"
            self_path.write_text(ps.stdout.decode("utf-8", "replace"), encoding="utf-8")
            record["self_scan_exit_code"] = ps.returncode
            record["self_scan_result"] = str(self_path)
            try:
                self_rep = json.loads(ps.stdout.decode("utf-8", "replace"))
                record["self_scan_findings_count"] = len(self_rep.get("findings", []))
                record["self_scan_rules"] = sorted(
                    {f.get("rule", "") for f in self_rep.get("findings", [])}
                )
            except Exception as exc:
                record["self_scan_json_parse_error"] = str(exc)

        if not args.keep_trees:
            shutil.rmtree(work / "trees" / s, ignore_errors=True)
    except Exception as exc:
        record["ok"] = False
        record["error"] = str(exc)
    return record


EVIDENCE_NOTE = (
    "Raw guard 3.0.0 results from scripts/corpus-scan-v3.py on 20 pinned real-world "
    "Soroban repo pairs. Classification of each finding (TP/FP) is manual and lives in "
    "docs/field-reports/real-scans-v3.md. exit_code 2 = scan failed (parse error)."
)


def consolidate(records, version, digest):
    """Build the committed evidence document (docs/field-reports/real-scans-v3-results.json)."""
    results = []
    for r in sorted(records, key=lambda x: [e["repo"] for e in REPOS].index(x["repo"]) if x["repo"] in [e["repo"] for e in REPOS] else 999):
        findings = r.get("findings") or []
        ok = bool(r.get("ok"))
        item = {
            "repo": r["repo"],
            "url": r.get("url") or f"https://github.com/{r['repo']}",
            "pair_kind": r.get("kind", ""),
            "base_ref": r.get("base_ref", ""),
            "cand_ref": r.get("cand_ref", ""),
            "base_sha": r.get("base_sha"),
            "cand_sha": r.get("cand_sha"),
            "base_date": r.get("base_date"),
            "cand_date": r.get("cand_date"),
            "cand_subject": r.get("cand_subject"),
            "changed_rs_files": r.get("changed_rs_files") or [],
            "exit_code": r.get("exit_code"),
            "ok": ok,
            "verdict": r.get("verdict"),
        }
        if ok:
            item["summary"] = r.get("summary")
            item["report_digest"] = r.get("report_digest")
            item["findings"] = findings
        if r.get("stderr"):
            item["stderr"] = r["stderr"]
        if not ok:
            item["error"] = r.get("error", "")
        item["finding_count"] = len(findings)
        item["rules"] = dict(sorted(Counter(f.get("rule", "") for f in findings).items()))
        results.append(item)
    return {
        "schema": "proofgate-corpus-v3/1",
        "note": EVIDENCE_NOTE,
        "tool": "guard",
        "version": version,
        "guard_sha256": digest,
        "scan_platform": sys.platform,
        "python": sys.version.split()[0],
        "repo_count": len(results),
        "results": results,
    }


def main():
    here = Path(__file__).resolve().parent
    default_repo_root = here.parent
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--guard", default=str(default_repo_root / "target" / "release" / "guard.exe"))
    ap.add_argument(
        "--work-dir",
        default=os.path.join(os.environ.get("TEMP", "/tmp"), "opencode", "corpus-v3"),
    )
    ap.add_argument("--only", action="append", default=[], help="scan only these repo slugs/names")
    ap.add_argument("--keep-trees", action="store_true", help="keep extracted base/cand trees")
    ap.add_argument(
        "--self-scan",
        action="store_true",
        help="also run guard with baseline==base tree (control for baseline-independent findings)",
    )
    ap.add_argument("--jobs", type=int, default=1, help="parallel repositories (default 1)")
    ap.add_argument(
        "--evidence-out",
        default=None,
        help="write the consolidated evidence JSON (schema proofgate-corpus-v3/1) for this run's "
        "pairs; use on a full run to regenerate docs/field-reports/real-scans-v3-results.json",
    )
    args = ap.parse_args()

    guard = Path(args.guard).resolve()
    version, digest = check_guard(guard)

    work = Path(args.work_dir)
    results_dir = work / "results"
    results_dir.mkdir(parents=True, exist_ok=True)

    entries = REPOS
    if args.only:
        wanted = set()
        for o in args.only:
            wanted.add(o)
            wanted.add(slug(o))
        entries = [e for e in REPOS if e["repo"] in wanted or slug(e["repo"]) in wanted]
        if not entries:
            sys.exit(f"--only matched no repositories: {args.only}")

    records = []
    if args.jobs > 1:
        with concurrent.futures.ThreadPoolExecutor(args.jobs) as ex:
            futs = [ex.submit(scan_one, e, args, guard, work, results_dir) for e in entries]
            for fut in futs:
                records.append(fut.result())
    else:
        for e in entries:
            rec = scan_one(e, args, guard, work, results_dir)
            records.append(rec)
            status = "ok" if rec.get("ok") else f"ERROR {rec.get('error')}"
            print(
                f"{rec['repo']}: exit={rec.get('exit_code')} "
                f"findings={len(rec.get('findings', [])) if rec.get('ok') else '?'} {status}",
                flush=True,
            )

    records.sort(key=lambda r: r["repo"])
    summary = {
        "tool": "guard",
        "version": version,
        "guard_sha256": digest,
        "date": datetime.now(timezone.utc).date().isoformat(),
        "scan_platform": sys.platform,
        "python": sys.version.split()[0],
        "results": records,
    }
    summary_path = results_dir / "summary.json"
    summary_path.write_text(json.dumps(summary, indent=2), encoding="utf-8")
    if args.evidence_out:
        evidence_path = Path(args.evidence_out)
        evidence_path.parent.mkdir(parents=True, exist_ok=True)
        evidence_path.write_text(
            json.dumps(consolidate(records, version, digest), indent=1, ensure_ascii=False) + "\n",
            encoding="utf-8",
        )
        print(f"evidence json: {evidence_path}")

    print("\n=== Summary ===")
    total_findings = 0
    for r in records:
        if not r.get("ok"):
            print(f"{r['repo']}: ERROR {r.get('error')}")
            continue
        n = len(r.get("findings", []))
        total_findings += n
        self_n = r.get("self_scan_findings_count", "-") if args.self_scan else "-"
        print(
            f"{r['repo']}: exit={r['exit_code']} verdict={r.get('verdict')} "
            f"findings={n} self_scan_findings={self_n} rs_changed={len(r['changed_rs_files'])} "
            f"({r['base_sha'][:8]}..{r['cand_sha'][:8]})"
        )
    failed = [r["repo"] for r in records if not r.get("ok")]
    print(f"repositories scanned: {len(records) - len(failed)} of {len(records)}; total findings: {total_findings}")
    if failed:
        print("pairs that failed (no JSON verdict, recorded as failures): " + ", ".join(failed))
    print(f"summary json: {summary_path}")
    # Non-zero when any pair failed (exit 2 / clone error) so CI shells notice.
    return 0 if not failed else 1


if __name__ == "__main__":
    sys.exit(main())
