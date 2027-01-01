# Proofgate — DONE / Final evidence

**Date:** 2027-01-01 (Stellar Hacks: Full Orbit submission window)
**Submission:** https://dorahacks.io/build/55387
**Repository:** https://github.com/Soro-merge/proofgate
**Live read-only demo:** https://soro-merge.github.io/proofgate/
**Final demo video:** [`demo-video.mp4`](demo-video.mp4) (repository root)

This file records only evidence that exists in the repository or in public runs.
Anything not verified is listed under [Production readiness](#production-readiness).

## Current commit and shipped state

| Item | Value |
| --- | --- |
| Last code/evidence commit before final docs | `5f14c72` (2027-01-01, corpus zero-finding audit) |
| Final docs update | HEAD of `main` / `origin/main` (this file + submission evidence + trackers) |
| Previous release | `v3.0.0` (2026-12-24), tag/release unchanged |
| Hackathon tag/release | `v1.0.0-hackathon` unchanged |
| Tool version | `3.0.0` (no new release created) |
| Network | Stellar **testnet** + historical v1/v2 |

## Scorecard state reported by the user

- Ranking: **98.0/100** — idea 23/25, completeness 25/25 (**66/66**), working now 30/30, evidence 20/20.
- Proofgate remains **#1** on that scorecard. (User-reported; not independently verified in this repository.)

## Tests and verification (real outputs, re-run 2027-01-01)

| Check | Result | Evidence |
| --- | --- | --- |
| `cargo test --workspace` | **238 passed, 0 failed** (guard 154 = 81 unit + 19 CLI + 54 parser_props; contracts 84 = registry 3, registry-timelock 23, guarded 2, guarded-v2 11, registry-hardened 45, candidate 0; candidate lib suite reports 0 tests) | fresh full workspace run log (`cargo test --workspace`, exit code 0 for test binaries) |
| `cargo fmt --all -- --check` | clean (exit 0) | fresh run 2027-01-01 |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean (exit 0) | fresh run 2027-01-01 (`Finished dev profile`) |
| Doc-link check | 378 links checked / 0 broken across 45 files (re-run after this update) | `python scripts/check-doc-links.py` |
| JSON Schema validation | 8 files / 4 schemas / 0 errors | `python scripts/validate-schemas.py` |
| Live site rebuild | GitHub Actions Pages run `53168493321` success `2027-01-01T16:49:53Z` on `9ed4b8b`; `manifest.json` served `source_commit=9ed4b8b95d38ea58e37dcd618d663f73aba50bb0`, `tool_version=3.0.0`, 13 bundles | `gh run view 53168493321`, live manifest HTTP 200 |

## Testnet v3 deployment (live, 2026-12-31)

| Contract | Address |
| --- | --- |
| `registry-hardened` | `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM` |
| `guarded-v2` proof | `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC` |
| `guarded-v2` active v3 | `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK` |

| Event | Transaction hash |
| --- | --- |
| Registry deploy | `ba378b5ece18455d81c5e9e5c7fb6d57baecf1fac8df1021498c1aa68436f0e6` |
| Guarded deploy | `63d6dbeb06358a60149fc59558960ce308aaf1d403c208d1423b1762cca419b0` |
| Attestation 1 | `04aa1beac70de6003ad5790e21bfd00eb911627f2c2339a7ae5aff47ac69f337` |
| Attestation 2 | `37bea2ec8eddb1445ce55482db61d3e0cc822410b69800ba6a4b9cb9292e5045` |
| Upgrade (quorum + delay) | `32034812dad49504b447a39abaae5d342268bf465c84896a034579f5132c86ab` |

See `deployments/testnet-v3.json` and `docs/evidence/testnet-v3.md` for full details
(attestation ledgers 6538347 / 6538364, quorum ledger 6538364, earliest upgrade
ledger 6538424, upgrade ledger 6538437, and the superseded first deploy that
exposed the Soroban re-entry bug).

## Contract commits (2026-12-31)

| Commit | Changes |
| --- | --- |
| `6d33995` | registry-hardened: add `upgrade_allowed_for` to prevent re-entry |
| `6547235` | guarded-v2: use `upgrade_allowed_for` with stored admin |
| `065a1fb` | prebuilt-v3: add live testnet WASM hashes (v3 deployment) |

## G5 artifacts (prebuilt-v3)

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `contracts/prebuilt-v3/registry-hardened.wasm` | 15,153 bytes | `dcf9d98cb2515b9debbc9e3e2183130257683d13f872416367b25c7b83dcc7c2` |
| `contracts/prebuilt-v3/guarded-v2.wasm` | 2,879 bytes | `1e97cd38c06f9dc4b76e4592ad692d8dc4022516a1735c3b6947efaa1271a33d` |

Built with `stellar 30.1.0` / `rustc 1.100.1` / `soroban-sdk 29.0.1` for
`wasm32v1-none`. The v1/v2 prebuilt artifacts in `contracts/prebuilt/` remain
unchanged; v3 wasms were not deployed to mainnet.

## Corpus zero-finding audit (2026-01-01)

All 11 v5 corpus pairs that produced 0 findings were manually audited against
their pinned SHAs: **9 true negatives, 2 false negatives, 0 not audited**.
The two false negatives are `Kinlock-Org/kinlock-contracts` (persisted `Lock`
struct field `payee_id` changed `BytesN<32>` → `Option<BytesN<32>>` mid-life) and
`Stellar-Policy-Pay/contracts` (persisted `Policy`/`State` structs gained fields
inserted mid-struct; no migration). Both are persisted-layout hazards of the
kind the `DataKey`-only `storage-key-type-changed` rule misses. Details and
file:line evidence: `docs/verification/corpus-zero-finding-audit.md`.

## Demo video

- File: [`demo-video.mp4`](demo-video.mp4) (repository root, 4,116,608 bytes)
- Created with `C:\Users\Devine\.config\opencode\skills\demo-video\scripts\make_demo.py`
  from `.demo-video-work/storyboard.json` (free Windows SAPI voice `Zira`).
- Duration: **96.81 s**, **1920×1080**, **30 fps**, **H.264 video + AAC audio**.
- Scenes 1–4 use a local walkthrough page (`.demo-video-work/walkthrough.html`)
  whose text and hashes are copied from committed real outputs.
- Scenes 5–9 drive the **live public dashboard** at
  `https://soro-merge.github.io/proofgate/` (search bundles → open the vulnerable fixture bundle).

## DoraHacks Build 55387 — confirmed saved (2027-01-01)

Verified against the DoraHacks public API
(`GET https://dorahacks.io/api/v1/hub/buidls/55387?og_image=false`, HTTP `200`,
`2027-01-01T13:15:18.421Z`) and the live build page while signed in as
`eleven-smg` (owner ID `362389`).

| Field | Saved value |
| --- | --- |
| `github_url` | `https://github.com/Soro-merge/proofgate` |
| `demo_url` (live site) | `https://soro-merge.github.io/proofgate/` |
| `demo_video_url` | `https://raw.githubusercontent.com/Soro-merge/proofgate/main/demo-video.mp4` |
| `links` | GitHub repo; historical narrated demo (`docs/media/proofgate-demo-narrated.mp4` blob); live site; raw `demo-video.mp4` |
| `social_urls` | `https://github.com/Soro-merge/proofgate/blob/main/docs/media/proofgate-demo-narrated.mp4` |
| `review_status` | `1` (public, not private/deleted/archived; under review) |
| `hackathon / track` | Stellar Hacks: Full Orbit (hackathon 2507) / Default Track (track 4848); submission record 61205, status 4 |
| `last_editor` | `eleven-smg` |
| `edit_time` | `2027-01-01T16:40:41Z` (Unix `1798821641`) ? description refreshed after 16:39:47Z first save |

- **Save request**: `PATCH https://dorahacks.io/api/v1/hub/buidls/v2/55387`,
  started `2027-01-01T13:12:28.182Z`, HTTP `200`, request ID
  `req_de19b5e7e2164d078ecfecbc010976d1`; PATCH response and subsequent public
  GET both return the raw URL in `demo_video_url`.
- The raw URL is used because DoraHacks classifies `github.com` links as Git
  links (even when the path ends in `.mp4`); the `raw.githubusercontent.com`
  URL is classified as video and populates the dedicated `demo_video_url` field.
- **Track verified 2027-01-01T16:45:06Z**: `/api/v1/hub/hackathons/2507` lists
  `tracks: [{id: 4848, name: "Default Track"}]`; `/api/v1/hub/hackathons/2507/buidls?search=proofgate`
  returns count `1` with `buidl.id 55387`, `tracks: [{id: 4848, name: "Default Track"}]`,
  submission record `61205`, status `4`, `submit_time` `1797618633`.
- **Evidence files**: `docs/verification/dorahacks-submission.md`,
  `docs/submission/dorahacks-submission.json`, `docs/submission-dorahacks.png`
  (live page screenshot taken 2027-01-01T13:14:40Z).
- **Description refreshed (2027-01-01 16:40:41Z)**: the Build description now
  reflects the current verified build (guard 3.0.0, 238 workspace tests, 10-rule
  scanner, corpus v5 26 TP / 0 FP, zero-finding audit 9 TN / 2 FN, G5 testnet v3
  contracts and 56 contract tests). It uses "What this addresses" and
  "Production readiness" headings; the stale 2026-12-29 snapshot (169 tests,
  "11 zero-finding pairs not audited", "Honest limitations") was removed.
  First description save PATCH request ID `req_d99ded19f18b41a999fdc825150b66ee`
  (HTTP 200, 16:39:47Z); heading-dedup fix saved at 16:40:41Z; public API
  verified at 16:42:49Z.
- **URL checks 2027-01-01**: `demo_video_url` raw `demo-video.mp4` HEAD HTTP 200
  (`application/octet-stream`); live `demo_url` GET HTTP 200 (text/html, 2,010
  bytes); repo HEAD HTTP 200. Public API and signed-in page still show
  `review_status: 1` and `last_editor: eleven-smg`.
- No new release, tag, deployment or testnet artifact was created for this
  submission update.

## Production readiness

1. **DoraHacks page is under review** (`review_status: 1`) ? no outcome yet. The
   video, links and description were refreshed and API-confirmed on 2027-01-01;
   hackathon 2507 track 4848 (Default Track) and submission record 61205 confirmed
   from the hackathon BUIDL API at 2027-01-01T16:45:06Z.
2. **Scanner AST / parse recovery not shipped** — the scanner remains the
   heuristic 10-rule v3 scanner. Unwired path-sensitive auth code was removed
   in `87815ca` (no dead code left behind); `syn` AST extraction and enum
   parsing remain partially used, but there is no per-file parse recovery and
   malformed source still exits `2` with `guard: error: ...`.
3. **Corpus false negatives not fixed** — the zero-finding audit found 2 false
   negatives among 11 pairs (`Kinlock-Org/kinlock-contracts`,
   `Stellar-Policy-Pay/contracts`); the `DataKey`-only storage rule is
   unchanged.
4. **No mainnet deployment** — v3 wasms deployed to testnet only.
5. **No third-party security audit and no external traction** (0 stars,
   0 forks, 123 package downloads, no pilot users). G6/G12 docs are readiness
   packs; the user-reported hackathon scorecard above is not an external audit.

## Project status

- Repository: all intended changes committed and pushed to `origin/main`.
- Verification: 238 workspace tests passed, fmt/clippy clean, doc links 0
  broken, schemas 0 errors (all re-run 2027-01-01).
- Submission: DoraHacks Build 55387 video, links and refreshed description
  confirmed saved via API and live page (screenshot committed).
- Trackers: `STATE.json`, `QUEUE.json`, `PROGRESS.md` at repository root.
