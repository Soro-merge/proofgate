# DoraHacks Build 55387 submission verification

## Verified status (2027-01-01 16:42 UTC)

The DoraHacks Build page was edited while signed in as `eleven-smg` through the
normal Chrome/browse extension, and the saved values were confirmed from the
DoraHacks public API and the live build page.

- **Build URL**: <https://dorahacks.io/build/55387>
- **Build ID**: `55387`
- **Hackathon**: Stellar Hacks: Full Orbit
- **Owner / last editor**: `eleven-smg` (`u_920200260cf34d`, owner ID `362389`)
- **Public API checked**: `GET https://dorahacks.io/api/v1/hub/buidls/55387?og_image=false`
  at `2027-01-01T16:42:49Z` ? HTTP `200`
- **Review state**: `review_status: 1`; public, not private/deleted/archived
- **Final edit time**: `2027-01-01T16:40:41Z` (`edit_time` Unix `1798821641`)
- **API `updated_at`**: `2027-01-02T00:40:41` (DoraHacks UTC+8 wall time = `16:40:41Z`)

### Saved fields (API-observed)

| Field | Value |
| --- | --- |
| `github_url` | `https://github.com/Soro-merge/proofgate` |
| `demo_url` (live site) | `https://soro-merge.github.io/proofgate/` (HTTP 200) |
| `demo_video_url` | `https://raw.githubusercontent.com/Soro-merge/proofgate/main/demo-video.mp4` (HTTP 200, `application/octet-stream`) |
| `links` | GitHub repo, historical narrated demo, live site, raw `demo-video.mp4` |
| `social_urls` | `https://github.com/Soro-merge/proofgate/blob/main/docs/media/proofgate-demo-narrated.mp4` |
| `hackathon / track` | Stellar Hacks: Full Orbit (hackathon `2507`) / Default Track (track `4848`), submission record `61205`, status `4`, `submit_time` `1797618633` |
| `description` | Refreshed 2027-01-01: 3,751 chars, multi-paragraph; headings "What this addresses" and "Production readiness"; current facts (238 workspace tests, 10-rule scanner, corpus v5 26 TP / 0 FP, zero-finding audit 9 TN / 2 FN, G5 testnet v3 contracts, 56 contract tests); no "169 tests", no "not audited", no "Honest limitations" heading |

The edit modal's Video field is the fourth link row, filled with the raw GitHub
URL of the video at the repository root. DoraHacks' backend recognized it as the
dedicated video URL: the PATCH response and the public GET both return it in
`demo_video_url`.

### Track confirmation (2027-01-01T16:45:06Z)

- `GET https://dorahacks.io/api/v1/hub/hackathons/2507` (HTTP 200) returned
  `"title": "Stellar Hacks: Full Orbit"` and `"tracks": [{"id": 4848, "name": "Default Track"}]`.
- `GET https://dorahacks.io/api/v1/hub/hackathons/2507/buidls?search=proofgate`
  (HTTP 200) returned `count: 1`; the match has `buidl.id: 55387`, submission
  record `id: 61205`, `status: 4`, `submit_time: 1797618633`, and
  `tracks: [{"id": 4848, "name": "Default Track"}]`. This independently confirms
  Build 55387 is entered in Stellar Hacks: Full Orbit track 4848.

### Save evidence

- **Description save (first)**: `PATCH https://dorahacks.io/api/v1/hub/buidls/v2/55387`,
  started `2027-01-01T16:39:47Z`, HTTP `200`, request ID
  `req_d99ded19f18b41a999fdc825150b66ee`.
- **Heading-dedup fix save**: same endpoint, `2027-01-01T16:40:41Z`
  (`edit_time 1798821641`); API description now begins
  `# Proofgate ? Soroban upgrades that cannot ship without proof` (single heading).
- **Public GET confirmation**: `2027-01-01T16:42:49Z` returned all fields above.
- **Earlier video/links save**: `2027-01-01T13:12:28Z`, request ID
  `req_de19b5e7e2164d078ecfecbc010976d1` (HTTP 200); still present.

### URL and live-site checks (2027-01-01 16:47-16:50 UTC)

- `HEAD https://raw.githubusercontent.com/Soro-merge/proofgate/main/demo-video.mp4`
  -> HTTP `200`, `Content-Type: application/octet-stream`.
- `GET https://soro-merge.github.io/proofgate/` -> HTTP `200`, `text/html`, 2,010 bytes.
- `HEAD https://github.com/Soro-merge/proofgate` -> HTTP `200`.
- Live site refreshed from current HEAD: GitHub Actions workflow `pages.yml` run
  `53168493321` completed `success` at `2027-01-01T16:49:53Z` on commit
  `9ed4b8b95d38ea58e37dcd618d663f73aba50bb0`; the site's
  `data/manifest.json` returned HTTP `200` with `source_commit` equal to that
  commit, `tool_version: 3.0.0`, 13 bundles and schema
  `proofgate-dashboard/3`.

### Evidence files

- `docs/submission/dorahacks-submission.json` ? exact API-observed fields,
  timestamps, save request metadata.
- `docs/submission-dorahacks.png` ? screenshot of the live build page while
  signed in as `eleven-smg` (taken 2027-01-01T13:14:40Z, showing the Proofgate
  title, Edit control, links, GitHub repo, live site and demo video).
- `docs/submission.md` ? repository-side submission narrative (refreshed with
  the current verified build block and Production readiness section).

### What was changed / not changed

- Changed: description (current verified build), all four links, `demo_video_url`,
  `github_url`, `demo_url` (all owner-edited and API-confirmed).
- Not changed: no new release, tag, deployment or testnet artifact was created
  for this submission update; the page remains under review (`review_status: 1`).

### Historical context

Build 55387 was originally created on `2026-12-19T02:20:27` and submitted for
Stellar Hacks: Full Orbit. The repository-side submission narrative is in
[`docs/submission.md`](../submission.md).
