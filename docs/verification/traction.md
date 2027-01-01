# Traction evidence (independent audit)

Measurement windows:

- **Pass 1:** 2026-12-31 12:00–12:30 +01:00 (11:00–11:30 UTC), independent
  subagent audit of the local clone at `C:\Users\Devine\Desktop\help oc\proofgate`.
- **Pass 2 (this revision):** 2026-12-31 12:58–18:36 +01:00 (11:58–17:36 UTC),
  second independent subagent pass. Every figure from pass 1 was re-measured
  in pass 2; all matched. New facts (testnet-v3 on-chain verification) were
  added. Command-level detail lives in
  [`independent-audit.md`](independent-audit.md) sections A1–A9.

This file records only facts observed from git, the GitHub REST/GraphQL APIs,
the live GitHub Pages site, Stellar testnet Horizon, and the public DoraHacks
page. Nothing here is an estimate, projection or inferred user count.

## GitHub repository metadata (verified in both passes)

Sources: `gh repo view Soro-merge/proofgate` (GraphQL, authenticated as
`eleven-smg`) and `https://api.github.com/repos/Soro-merge/proofgate`
(PowerShell `Invoke-RestMethod`), 2026-12-31 12:58 +01:00.

| Field | Observed value |
| --- | --- |
| Full name | `Soro-merge/proofgate` |
| Visibility / fork / archived | public / not a fork / not archived |
| Created | 2026-12-18T00:14:39Z |
| Last push | 2026-12-29T19:20:16Z |
| Default branch | `main` |
| License | MIT |
| Description / homepage / topics | empty / empty / none set |
| Stars | **0** |
| Forks | **0** |
| Watchers / subscribers | **0** |
| Open issues | **0** |
| GitHub Pages | enabled (`has_pages: true`) |
| Discussions / Wiki / Issues | false / true / true |

### Local git state (pass 2, 12:58–13:00 +01:00)

- `git rev-parse HEAD` = `git ls-remote origin refs/heads/main` =
  `cab47a7dd914c4695224134a6c4bc94f4b07ec14` (2026-12-29T20:19:27+01:00).
- 55 commits, 186 tracked files, 4 tags.
- `git shortlog -sne HEAD`: one real account (`eleven-smg`, 41 commits) plus
  three local/noreply author identities (`Proofgate <dev@proofgate.local>` 12,
  `Proofgate <proofgate@users.noreply.github.com>` 1, `Upgrade Guard
  <dev@upgradeguard.local>` 1). GitHub's contributors API reports 1
  contributor (`eleven-smg`, 41). There are **no external contributors**.
- The working tree was dirty and actively changing during both audits (v3
  deployment work in progress, uncommitted). That is repository state, not
  traction evidence.

## Releases and download counts (GitHub API, re-verified 12:58 +01:00)

All four releases are published (not draft, not prerelease), 12 assets each:

| Tag | Published (UTC) | GitHub-reported asset downloads |
| --- | --- | --- |
| `v3.0.0` | 2026-12-24T17:22:19Z | 47 |
| `v2.0.0` | 2026-12-22T19:50:39Z | 22 |
| `v1.1.0-hardening` | 2026-12-19T12:03:37Z | 26 |
| `v1.0.0-hackathon` | 2026-12-18T16:29:12Z | 28 |
| **Total** | | **123** |

Interpretation limits: these are GitHub's per-asset download counters, not
unique users. The project's own CI/release workflows download assets during
verification, and unknown automated fetchers also count. They do **not**
establish real users, installs or adoption. No release exists after `v3.0.0`.

## GitHub Actions (public API, re-verified 12:58 +01:00)

`total_count: 101`. Five most recent runs, all `conclusion: success`:

| Run | Workflow | Commit | Created (UTC) |
| --- | --- | --- | --- |
| 52595185783 | `ci` | `cab47a7` | 2026-12-29T19:20:18Z |
| 52595185671 | `Proofgate Demo` | `cab47a7` | 2026-12-29T19:20:18Z |
| 52594364842 | `Proofgate Dashboard` | `7f42cad` | 2026-12-29T19:15:42Z |
| 52593722492 | `Proofgate Demo` | `7f42cad` | 2026-12-29T19:12:07Z |
| 52593722291 | `ci` | `7f42cad` | 2026-12-29T19:12:07Z |

These are the project's own CI runs, not external users or usage.

Not available: GitHub traffic endpoints (`traffic/views`, `traffic/clones`,
`traffic/referrers`) were not usable in pass 2 (`gh api` to `api.github.com`
hit a TLS handshake timeout; pass 1 recorded 401/404). No visitor, clone or
referrer statistics are available. The Pages site has no analytics of its own.

## Deployed links (verified live)

### GitHub Pages dashboard — https://soro-merge.github.io/proofgate/

Pass 2 HTTP checks (13:00 +01:00): `/` → 200 (title "Proofgate — read-only
upgrade safety dashboard"), `/style.css` → 200, `/app.js` → 200,
`/schemas/report.schema.json` → 200, `/data/vulnerable-fixture/report.json`
→ 200, `/data/manifest.json` → 200.

Manifest (live):

- `schema_version`: `proofgate-dashboard/3`
- `tool_version`: `3.0.0`
- `source_commit`: `7f42cad1998e441872adb2b4cb3d1d5f75292d98` — the parent of
  HEAD `cab47a7`; `git diff --stat 7f42cad..HEAD` touches only `DONE.md`
  (docs-only), so the live site is consistent with HEAD.
- `guard_binary_sha256`: `5b6a5e67…fb324c7` (the binary that produced the
  committed bundles; the dirty worktree's rebuilt `guard.exe` differs, which
  is expected and not a site defect).
- 13 bundles.

Artifact integrity, re-verified independently in pass 2 (completed 18:08:48
+01:00): all **32** artifacts referenced by the live manifest were downloaded
and SHA-256 + byte-length compared — **32 ok, 0 mismatched, 0 missing**.

**Not available:** any visit count, unique visitor count or user identity for
the live site. It is a static read-only page with no analytics; the only real
observation is that it responds HTTP 200 and its manifest/artifacts are intact.

### Stellar testnet — v3 deployment verified on-chain (new in pass 2)

`deployments/testnet-v3.json` and `docs/evidence/testnet-v3.md` (both still
uncommitted at audit time) record a live 2026-12-31 testnet deployment of
`registry-hardened` + `guarded-v2`:

- Registry: `CDINC6JF6JAIAAQDXIPTX3XGVSJ7CCFAJLYLVXXKY3XA4JIINWCKL3RM`
  (wasm `dcf9d98c…`)
- Guarded-v2 proof instance: `CBL24H4MXZWOTCRD4D7LLPPMIJOR7PNNQEYULRF4WFUQ63RWINXMKJNC`
  (wasm `1e97cd38…`), upgraded to candidate `69da5c21…` through the gate
- Active v3 instance: `CBFV3DBEMFUBJ3XGPQKW27GSWKE2ZERNG2H57ODEGZC44WF2GGXA2YAK`
- Policy: 2-of-3 attester quorum, separate 2-of-3 guardian rotation authority,
  `delay_ledgers=60`, `rotation_delay_ledgers=30`, admin excluded from attesting.

Pass 2 independent on-chain verification (Stellar CLI 30.1.0 + Horizon,
13:01–18:30 +01:00):

- `passing_count_bound` (read-only simulation) → **2** (quorum reached).
- `upgrade_allowed_bound` → **[true, 6538364]** with `UpgradeAllowed` event.
  Disclosure: the CLI submitted this view call as testnet tx
  `efe03a3f5a914de5dbaef93b5a09eca6c789ddc2649e5b7b8e21671af22361b5`
  (successful, ledger 6538964, source `guard-admin`). It changed no state;
  full disclosure in `independent-audit.md` A5.
- **All 13 recorded transactions** (9 final + 4 superseded-first-deploy) were
  queried on Horizon: every one `successful: true`, and the ledgers match the
  records exactly (attestations at 6538347/6538364, allowed upgrade at
  6538437, recorded_utc 11:17:27Z exact).
- The superseded first deployment (Soroban re-entry bug, `CBB4BCRY…` /
  `CCR6ZQR6…`) and its 4 transactions are recorded honestly in the JSON and
  verified on-chain as well.

Not re-verified: the claimed unattested-upgrade simulation rejection
(re-running it would require submitting a transaction; the audit did not), and
anything about mainnet — **no mainnet deployment exists**.

The earlier v1/v2 record (`deployments/testnet.json`, 2026-12-16) remains in
the repo; pass 2 did not re-query its transactions.

### DoraHacks Build 55387 — https://dorahacks.io/build/55387

- Pass 1 (12:10 UTC, logged out): HTTP 200, title "Proofgate | Buidls |
  DoraHacks", meta description "On-chain 2-of-3 attestation quorum and
  review-delay gate for Soroban upgrades, with a recomputing Rust CLI."
- Pass 2 (13:0x +01:00, logged out): **HTTP 405 "Human Verification"** (bot
  challenge) — the page could not be re-verified in that window.
- It is a JavaScript-rendered SPA, so submission status, views/likes, judge
  score or description edits are not visible in logged-out HTML in either
  pass. Those require the owner's DoraHacks login; the auditors did not sign
  in.
- Repository record: `docs/verification/dorahacks-submission.md` (2026-12-18
  submitted to Stellar Hacks: Full Orbit; 2026-12-25 note says v3.0.0 addendum
  pending owner action).

## What is real vs not available

| Claim | Status | Evidence |
| --- | --- | --- |
| Public GitHub repo exists, MIT, single maintainer | Verified (both passes) | GitHub GraphQL + REST + git |
| 0 stars, 0 forks, 0 watchers, 0 open issues | Verified at 2026-12-31 | GitHub API |
| 0 external contributors | Verified | Contributors API (1 account) |
| 4 releases, 12 assets each; 123 GitHub-reported asset downloads total | Verified as counters only | Releases API; includes automated downloads, not unique users |
| 101 Actions runs, latest 5 successful | Verified | Actions API |
| Live Pages dashboard up; manifest matches `7f42cad`; 32/32 artifacts intact | Verified (hashes re-computed in pass 2) | HTTP GETs + SHA-256 |
| Testnet-v3 deployment (registry-hardened + guarded-v2, 2-of-3 quorum, delay gate) | Verified on-chain | Horizon tx queries (13/13 successful) + live contract invokes |
| Unattested-upgrade rejection on testnet | **Recorded, not re-verified** | Would require submitting a tx |
| Site visitor/unique-user counts | **Not available** | No analytics; traffic endpoints unusable |
| DoraHacks page exists under Stellar Hacks: Full Orbit | Verified in pass 1 only (200 + title/meta); pass 2 hit a 405 bot challenge | Logged-out HTML |
| DoraHacks submission status, score, ranking, likes/views | **Not available** (owner login required) | SPA HTML exposes none logged out |
| External pilots, users, customers, design partners | **None known / zero recorded** | Repo docs, GitHub data; no evidence of adoption |
| Third-party security audit | **None** | No audit reports in repo or public data |
| Mainnet deployment | **None** | Testnet-only records |
| Stars/forks growth over time | **Not measured** | Single-day snapshots only |

No pilots, users, stars, forks, external audits, testimonials, rankings or
scores are claimed beyond the exact figures above. The only observable
external-action signal is GitHub's raw release-asset download counter (123
across four releases), which cannot be attributed to distinct people and is
not treated as user traction.