# DoraHacks Build 55387 submission verification

## Verified status (2027-01-01 13:15 UTC)

The DoraHacks Build page was edited while signed in as `eleven-smg` through the
normal Chrome/browse extension, and the saved values were confirmed from the
DoraHacks public API and the live build page.

- **Build URL**: <https://dorahacks.io/build/55387>
- **Build ID**: `55387`
- **Hackathon**: Stellar Hacks: Full Orbit
- **Owner / last editor**: `eleven-smg` (`u_920200260cf34d`, owner ID `362389`)
- **Public API checked**: `GET https://dorahacks.io/api/v1/hub/buidls/55387?og_image=false`
  at `2027-01-01T13:15:18.421Z` → HTTP `200`
- **Review state**: `review_status: 1`; public, not private/deleted/archived
- **Edit time**: `2027-01-01T13:12:28Z` (`edit_time` Unix `1798809148`)
- **API `updated_at`**: `2027-01-01T21:12:28` (DoraHacks UTC+8 wall time = `13:12:28Z`)

### Saved fields (API-observed)

| Field | Value |
| --- | --- |
| `github_url` | `https://github.com/Soro-merge/proofgate` |
| `demo_url` (live site) | `https://soro-merge.github.io/proofgate/` |
| `demo_video_url` | `https://raw.githubusercontent.com/Soro-merge/proofgate/main/demo-video.mp4` |
| `links` | GitHub repo, historical narrated demo, live site, and the new `demo-video.mp4` raw link |
| `social_urls` | `https://github.com/Soro-merge/proofgate/blob/main/docs/media/proofgate-demo-narrated.mp4` |

The edit modal's Video field was added as the fourth link row and filled with the
raw GitHub URL of the video at the repository root (the file was verified to
exist, SHA-256 and size available in the repo). DoraHacks' backend recognized it
as the dedicated video URL: the `PATCH /api/v1/hub/buidls/v2/55387` response and
the subsequent public GET both return it in `demo_video_url`.

### Save evidence

- **PATCH request**: `https://dorahacks.io/api/v1/hub/buidls/v2/55387`
- **Started**: `2027-01-01T13:12:28.182Z`
- **Response**: HTTP `200`, request ID `req_de19b5e7e2164d078ecfecbc010976d1`
- **PATCH response body**: contained `demo_video_url` set to the raw video URL and four `links` entries.
- **Subsequent public GET**: repeated 2 minutes later at `13:15:18Z`; same values.

### Evidence files

- `docs/submission/dorahacks-submission.json` — exact API-observed fields, timestamps, save request metadata.
- `docs/submission-dorahacks.png` — screenshot of the live build page while signed in as `eleven-smg`, showing the Proofgate title, Edit control, new demo video link, GitHub repo, live site, and historical narrated demo link.

### What was not changed

- The Build description (which includes the 2026-12-29 v3 update) was left as-is; this edit only populated the video/links fields.
- No new release, tag, deployment, or testnet artifact was created for this submission update.
- The historical narrated demo link remains in the links list alongside the new `demo-video.mp4` link; both point to files present in the repository.

### Historical context

Build 55387 was originally created on `2026-12-19T02:20:27` and submitted for
Stellar Hacks: Full Orbit. The repository-side submission narrative is in
[`docs/submission.md`](../submission.md).
