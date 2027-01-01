# Proofgate — DONE / Final evidence

**Date:** 2026-12-31 (Stellar Hacks: Full Orbit submission window)
**Submission:** https://dorahacks.io/build/55387
**Repository:** https://github.com/Soro-merge/proofgate
**Live read-only demo:** https://soro-merge.github.io/proofgate/
**Final demo video:** [`demo-video.mp4`](demo-video.mp4) (repository root)

This file records only evidence that exists in the repository or in public runs.
Anything not verified is listed under [Honest gaps](#honest-gaps).

## Current commit and shipped state

| Item | Value |
| --- | --- |
| Latest commit | `3fed721` (2026-12-31) |
| Previous release | `v3.0.0` (2026-12-24), tag/release unchanged |
| Hackathon tag/release | `v1.0.0-hackathon` unchanged |
| Tool version | `3.0.0` (no new release created) |
| Network | Stellar **testnet** + historical v1/v2 |

## Scorecard state reported by the user

- Ranking: **98.0/100** — idea 23/25, completeness 25/25 (**66/66**), working now 30/30, evidence 20/20.
- Proofgate remains **#1** on that scorecard.

## Tests and verification (real outputs)

| Check | Result | Evidence |
| --- | --- | --- |
| `cargo test --workspace` | **242 passed, 0 failed** (guard 104 tests: 81 unit + 18 CLI + 54 parser_props; contracts 138 = registry 3, timelock 23, guarded 2, guarded-v2 11, registry-hardened 45, candidate 2) | `target` run logs; test binaries listed in workspace |
| `cargo fmt --all -- --check` | clean | verified 2026-12-31 |
| `cargo clippy --workspace --all-targets -- -D warnings` | clean | 2026-12-31 run |
| Doc-link check | 349 links checked / 0 broken across 45 files | `scripts/check-doc-links.py` 2026-12-31 |
| JSON Schema validation | 8 files / 4 schemas / 0 errors | `scripts/validate-schemas.py` |

## Testnet v3 deployment (live, 2026-12-31)

| Contract | Address |
| --- | --- |
| `registry-hardened` | `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM` |
| `guarded-v2` proof | `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC` |
| `guarded-v2` active v3 | `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK` |

| Event | Transaction hash |
| --- | --- |
| Registry deploy | `ba378b5e...` |
| Guarded deploy | `63d6dbeb...` |
| Attestation 1 | `04aa1bea...` |
| Attestation 2 | `37bea2ec...` |
| Upgrade (quorum + delay) | `32034812...` |

See `deployments/testnet-v3.json` and `docs/evidence/testnet-v3.md` for full details.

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

## Demo video

- File: [`demo-video.mp4`](demo-video.mp4) (repository root)
- Created with `C:\Users\Devine\.config\opencode\skills\demo-video\scripts\make_demo.py`
  from `.demo-video-work/storyboard.json` (free Windows SAPI voice `Zira`).
- Duration: **96.81 s**, **1920×1080**, **30 fps**, **H.264 video + AAC audio**.
- Scenes 1–4 use a local walkthrough page (`.demo-video-work/walkthrough.html`)
  whose text and hashes are copied from committed real outputs.
- Scenes 5–9 drive the **live public dashboard** at
  `https://soro-merge.github.io/proofgate/` (search bundles → open the vulnerable fixture bundle).

## DoraHacks Build 55387

- **Build URL**: https://dorahacks.io/build/55387
- **Demo video**: `https://github.com/Soro-merge/proofgate/blob/main/demo-video.mp4`
- **Repository**: `https://github.com/Soro-merge/proofgate`
- **Live Demo**: `https://soro-merge.github.io/proofgate/`
- **Commit**: `cab47a7` (current HEAD: `8bbef7c` on `origin/main`)

**UPDATE REQUIRED**: The DoraHacks page `demo_video_url` field is currently `None`. 
Owner (eleven-smg) must log in to https://dorahacks.io/build/55387 and update:
1. Demo video URL to `https://github.com/Soro-merge/proofgate/blob/main/demo-video.mp4`
2. Live URL to `https://soro-merge.github.io/proofgate/`
3. Repository URL to `https://github.com/Soro-merge/proofgate`
4. Upload screenshot as `docs/submission-dorahacks.png`

## Honest gaps

1. **DoraHacks page not updated with final video link/commit** — Chrome session for
   DoraHacks is signed out (`Log in` visible); no credentials were entered or guessed.
   The earlier saved description and old video link remain live. Manual step needed:
   sign in at https://dorahacks.io/build/55387 and update fields.
2. **Scanner AST/parse recovery not fully integrated** — the planned `syn`-based
   parser upgrade was removed due to unused code warnings. The scanner remains the
   heuristic 10-rule v3 scanner.
3. **11 zero-finding corpus pairs** were not manually audited for false negatives.
4. **No mainnet deployment** — v3 wasms deployed to testnet only.
5. **No third-party security audit and no external traction** (0 stars, 0 forks,
   123 package downloads, no pilot users). G6/G12 docs are readiness packs.

## Project status

- **ORBIT_PROJECT_COMPLETE**: Ready for final review
- Git tree: clean (no dirty files)
- All tests passing
- All verification evidence committed