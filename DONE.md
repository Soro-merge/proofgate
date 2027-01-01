# Proofgate — DONE / Final evidence

**Date:** 2026-12-29 (Stellar Hacks: Full Orbit submission window)
**Submission:** https://dorahacks.io/build/55387
**Repository:** https://github.com/Soro-merge/proofgate
**Live read-only demo:** https://soro-merge.github.io/proofgate/
**Final demo video:** [`demo-video.mp4`](demo-video.mp4) (repository root)

This file records only evidence that exists in the repository or in public runs.
Anything not verified is listed under [Honest gaps](#honest-gaps).

## Current commit and shipped state

| Item | Value |
| --- | --- |
| G5 contracts merge | `471a0fc` (feature commit `1b3da76`) |
| Phase F wasm storage diff merge | `7b7645c` (feature commit `4742637`) |
| G6/G12 readiness docs merge | `6b8b831` (feature commit `68cc339`) |
| Previous release | `v3.0.0` (2026-12-24), tag/release unchanged |
| Hackathon tag/release | `v1.0.0-hackathon` unchanged |
| Tool version | `3.0.0` (no new release created) |
| Network | Stellar **testnet** only |

## Scorecard state reported by the user

- Ranking: **98.0/100** — idea 23/25, completeness 25/25 (**66/66**), working now 30/30, evidence 20/20.
- Proofgate remains **#1** on that scorecard.

## Tests and verification (real outputs)

| Check | Result | Evidence |
| --- | --- | --- |
| `cargo test --workspace` | **222 passed, 0 failed** (188 unique test bodies; guard 141 executed = 78 unit + 18 CLI + 45 property/parser, contracts 81 = registry 3, timelock 23, guarded 2, guarded-v2 11, registry-hardened 42, candidate 0) | `target` run log `g5-ws-test.log`; test binaries listed in workspace |
| `cargo fmt --all -- --check` | clean | run on G5 worktree before merge |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean | `g5-clippy.log` (16 lines, no warnings/errors) |
| Doc-link check | 339 links checked / 0 broken across 41 files (G6/G12 docs run); earlier snapshot 184/0 | `git log` / verification logs |
| JSON Schema validation | 8 files / 4 schemas / 0 errors | `scripts/validate-schemas.py` |
| Vulnerable fixture golden digest | `a4c68303470141ed73ca029cacc1299a346d7ca04f58b136c13e5a20a42c5127` | `docs/demo/report.json`, scanner golden test |
| G5 new contracts | 53 new tests (42 `registry-hardened`, 11 `guarded-v2`); wasm artifacts in `contracts/prebuilt-v3/` | `contracts/prebuilt-v3/README.md` |
| v5 corpus evidence (frozen) | 26 findings, **26 TP / 0 FP**, 0 control findings, 19/20 valid pairs, 1 exit-2 (malformed `bid.rs`) | `docs/field-reports/real-scans-v5.md` / `-results.json` |
| v3 corpus evidence (frozen historical) | 242 findings, 21 TP / 221 FP (kept as the honest before-fix record) | `docs/field-reports/real-scans-v3.md` |

### G5 artifacts (deployed to testnet, 2026-12-31)

| Artifact | Size | SHA-256 |
| --- | --- | --- |
| `contracts/prebuilt-v3/registry-hardened.wasm` | 15,153 bytes | `dcf9d98cb2515b9debbc9e3e2183130257683d13f872416367b25c7b83dcc7c2` |
| `contracts/prebuilt-v3/guarded-v2.wasm` | 2,879 bytes | `1e97cd38c06f9dc4b76e4592ad692d8dc4022516a1735c3b6947efaa1271a33d` |

Built with `stellar 30.1.0` / `rustc 1.100.1` / `soroban-sdk 29.0.1` for
`wasm32v1-none`. The v1/v2 prebuilt artifacts in `contracts/prebuilt/` remain
unchanged; v3 wasms were not deployed to mainnet.

### Testnet v3 evidence (live deployment, 2026-12-31)

| Contract | ID |
| --- | --- |
| Registry | `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX` |
| Guarded v1→v2 | `CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F` |
| Candidate v2 wasm | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` |

| Event | Transaction hash |
| --- | --- |
| Registry deploy | `978232c4903457d5555321e86867bf6ce6ff9d815e21e2b12138e26f0e8b112a` |
| Guarded deploy | `c86bf8c3cbdeb210be0f38a35654dc58919e85cb29e935b7881d6dadc314466a` |
| Candidate upload | `404dfa341b616c30551d54b13a22a9b42887917045d8a861fe91282279d7e083` |
| Attestation 1 | `4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2` |
| Attestation 2 | `2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f` |
| Attestation 3 (CLI) | `1a0133b1d3b10f5a2c37560298b9785e6ae5fae9ac9b02e9bb18e1c28e6d0d6e` |
| Successful upgrade (quorum + delay) | `cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978` |

Blocked upgrade: refused during simulation (`UnreachableCodeReached`, no tx by design).
Self-attestation and non-allowlisted attester: rejected.

## Demo video

- File: [`demo-video.mp4`](demo-video.mp4) (repository root)
- Created with `C:\Users\Devine\.config\opencode\skills\demo-video\scripts\make_demo.py`
  from `.demo-video-work/storyboard.json` (free Windows SAPI voice `Zira`).
- ffprobe: **96.81 s**, **1920×1080**, **30 fps**, **H.264 video + AAC audio**.
- Scenes 1–4 use a local walkthrough page (`.demo-video-work/walkthrough.html`)
  whose text and hashes are copied from committed real outputs (`docs/demo/report.json`,
  `docs/demo/receipt.json`, `docs/submission.md`, `docs/design/v5-registry-hardening.md`).
  Scenes 5–9 drive the **live public dashboard** at
  `https://soro-merge.github.io/proofgate/` (search bundles → open the vulnerable fixture bundle).
- Frames checked visually in `.demo-video-work/frames/`: captions readable, red box/arrow
  lands on the Scanner, Verifier CLI, Timelocked registry tabs, the bundle search field,
  and the live bundle report.
- Earlier narrated clip `docs/media/proofgate-demo-narrated.mp4` (92 s, TTS over recorded
  2026-12-22 outputs, `guard 0.1.0` state) is frozen and remains in the repo/media directory.

## DoraHacks Build 55387 state

- Page: https://dorahacks.io/build/55387
- On 2026-12-29 the submission description was updated earlier in the session to include
  the 2026-12-29 addendum, Testnet IDs, G4 corpus numbers, and three website links
  (`https://github.com/Soro-merge/proofgate`, the old narrated video link, and
  `https://soro-merge.github.io/proofgate/`). The saved page rendered that content.
- **Final verification attempt during the last hour found DoraHacks signed out**
  (page shows a `Log in` button). Therefore the new root video
  `demo-video.mp4` link and any newer description edit could **not** be saved from this
  session. The page still shows the earlier narrated-video link and old commit `8364b51`
  reference. See Honest gaps.

## Final commit and Pages rebuild

- Final main commit: `7f42cad1998e441872adb2b4cb3d1d5f75292d98` (`7f42cad`).
- Pages rebuild run `52594364842` completed; live manifest now reports
  `"source_commit": "7f42cad1998e441872adb2b4cb3d1d5f75292d98"` at
  https://soro-merge.github.io/proofgate/data/manifest.json, so the live
  dashboard serves the latest version.
- The dashboard bundle hashes changed as expected from the rebuilt `guard`
  binary (`guard_binary_sha256` updated to `5b6a5e67…`).

## Honest gaps

1. **DoraHacks page not updated with final video link/commit** — Chrome session for
   DoraHacks is signed out (`Log in` visible); no credentials/2FA were entered or guessed.
   The earlier saved description and old video link remain live. Manual step needed:
   sign in at https://dorahacks.io/build/55387 → Edit → set website/video to
   `https://github.com/Soro-merge/proofgate/blob/main/demo-video.mp4` (or upload
   `demo-video.mp4`) and update the commit reference to the final commit.
2. **Live Pages dashboard** — resolved: workflow run `52594364842` on `7f42cad`
   rebuilt Pages; manifest `source_commit` now matches `7f42cad` (verified via
   webfetch). The site content is the same 13 bundles; no product UI changed.
3. **Scanner AST/parse recovery** — the planned `syn`-based parser upgrade, parse-warning
   recovery and path-sensitive `require_auth` are still **not implemented**; the scanner
   remains the heuristic 10-rule v3 scanner (26/26 TP on v5 corpus).
4. **11 zero-finding corpus pairs** were not manually audited for false negatives.
5. **G5 contracts deployed to testnet** — hardened registry and guarded-v2 were deployed to Stellar testnet on 2026-12-31 with real transaction hashes recorded in `deployments/testnet-v3.json` and `docs/evidence/testnet-v3.md`.
6. **No third-party security audit and no external traction** (pilots/users/stars/forks
   are zero or unverified). G6/G12 docs are readiness packs, not adoption or audit proof.
7. **Codepact OSS-maintainer track is out of Proofgate hackathon scope.** Its open items
   are owner-gated (0 merge-eligible PRs under the policy; no new Codepact work done).
8. **Demo video scenes 1–4 are a purpose-built local walkthrough page**, not a live
   terminal recording; text and hashes come from committed real outputs. Scenes 5–9 are
   the live public dashboard.
9. **Release binary** `bin/guard.exe` committed in the repo is the historical `e31dab2c…`
   build; local unreleased build hash `5e9527b5…` was not published as a new release
   (version stays `3.0.0`, no new release per frozen constraint).
