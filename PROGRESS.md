# Proofgate progress

Last updated: 2027-01-01 (final submission window; deadline 2027-01-01 17:00 UTC).

## Status

- **Phase:** final submission — code, evidence, docs, testnet proof, and
  DoraHacks Build 55387 video/links are complete and verified.
- **Machine-readable state:** [`STATE.json`](STATE.json) and
  [`QUEUE.json`](QUEUE.json) (both valid JSON).
- **Final evidence record:** [`DONE.md`](DONE.md).

## Completed evidence

- **Workspace verification (2027-01-01):** `cargo test --workspace` → **238
  passed, 0 failed** (guard 154 = 81 unit + 19 CLI + 54 parser_props; contracts
  84 = registry 3, registry-timelock 23, guarded 2, guarded-v2 11,
  registry-hardened 45, candidate 0). `cargo fmt --all -- --check` clean;
  `cargo clippy --workspace --all-targets -- -D warnings` clean;
  `python scripts/check-doc-links.py` 378 links checked, 0 broken across 45
  files; `python scripts/validate-schemas.py` 8 files / 4 schemas / 0 errors.
- **Testnet v3 (2026-12-31):** `registry-hardened`
  `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM`, `guarded-v2`
  proof `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC`, active
  `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK`. Evidence:
  `deployments/testnet-v3.json`, `docs/evidence/testnet-v3.md`.
- **G5 contract fixes:** `6d33995`, `6547235`, `065a1fb` (upgrade re-entry
  fixed with `upgrade_allowed_for` + stored admin).
- **Corpus zero-finding audit (2026-01-01):** 11/11 pairs audited, 9 true
  negatives, 2 false negatives (`Kinlock-Org/kinlock-contracts`,
  `Stellar-Policy-Pay/contracts`), 0 not audited. Evidence:
  `docs/verification/corpus-zero-finding-audit.md`.
- **DoraHacks Build 55387 (2027-01-01):** saved as owner `eleven-smg`; public API
  (16:42:49Z) confirms `demo_video_url` =
  `https://raw.githubusercontent.com/Soro-merge/proofgate/main/demo-video.mp4`,
  `github_url` = `https://github.com/Soro-merge/proofgate`, `demo_url` =
  `https://soro-merge.github.io/proofgate/`, four `links` entries, and refreshed
  description (3,751 chars; "What this addresses" + "Production readiness";
  238 tests; 26 TP / 0 FP; audit 9 TN / 2 FN; G5 testnet contracts). Save
  requests: `req_d99ded19f18b41a999fdc825150b66ee` (16:39:47Z) and final edit
  `edit_time 1798821641` (16:40:41Z).
  Evidence: `docs/verification/dorahacks-submission.md`,
  `docs/submission/dorahacks-submission.json`, `docs/submission-dorahacks.png`.

## Current defects / honest gaps

1. DoraHacks Build 55387 is under review (`review_status: 1`); video, links and
   the refreshed description (2027-01-01T16:40:41Z) are API-confirmed. No outcome yet.
2. Scanner remains the heuristic 10-rule v3 scanner with partial `syn` AST
   extraction; path-sensitive `require_auth` and per-file parse recovery are
   not shipped (unwired auth code removed in `87815ca`).
3. The 2 corpus false negatives remain unfixed (`DataKey`-only storage rule).
4. No mainnet deployment (testnet only).
5. No third-party security audit and no external traction (0 stars, 0 forks,
   123 package downloads, no pilots); the 98.0/100 scorecard is user-reported.

## Exact next actions

- None required before the deadline. All verification is re-run, evidence is
  committed, and the repository is pushed to `origin/main`.
- Optional (owner): paste the v3 addendum text from `docs/submission.md` into
  the DoraHacks Build 55387 description; it is not required for the submitted
  fields.

## Decisions needed from user

- None.
