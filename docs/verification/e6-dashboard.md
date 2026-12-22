# E6 — read-only hosted dashboard: deployment and verification (2026-12-22)

Post-v1 item E6. Everything below was executed for real on 2026-12-22. The
dashboard is a **static, read-only** site: no backend, no write endpoints, no
wallet, no transactions. Every report it shows is produced by the real `guard`
CLI at build time from committed fixtures and prebuilt wasms.

## 1. What shipped

| Artifact | Purpose |
| --- | --- |
| `site/index.html`, `site/style.css`, `site/app.js` | Dependency-free frontend (hash routing, `textContent` only, no `innerHTML`). Fetches same-origin JSON from `data/`. |
| `scripts/build-site.py` | Generator. Runs `guard scan`, `guard attest` (offline), `guard verify`, `guard wasm diff`; asserts the expected exit code, verdict, finding count and severity counts for every bundle; writes `public/data/manifest.json` plus the raw artifacts. |
| `.github/workflows/pages.yml` | Builds `guard`, runs the generator, uploads and deploys the result to GitHub Pages. |
| `.github/workflows/ci.yml` | Also runs the generator as a CI check, so a wrong bundle fails CI. |
| `.gitignore` | `/public` and `__pycache__/` are generated, never committed. |
| `docs/media/dashboard-home.png`, `docs/media/dashboard-tampered.png` | Screenshots captured from the deployed site. |

The generator is deterministic: no timestamps are embedded. The only
platform-dependent value is the receipt's `tool_binary_hash`, which is the hash
of the `guard` binary built for that deployment; the manifest records both the
binary hash and the source commit so the build is traceable.

Pages is enabled for the repository with build type `workflow`
(`gh api -X POST repos/Soro-merge/proofgate/pages -f build_type=workflow`), so
only the workflow can publish; there is no branch-based publishing.

## 2. Commit and CI evidence

- Commit `df1886e8b5ae594922bac14700bc3766622b04d3` on `main`.
- `ci` run [50940903223](https://github.com/Soro-merge/proofgate/actions/runs/50940903223) — success (includes the dashboard generator step).
- `Proofgate Dashboard` run [50940903311](https://github.com/Soro-merge/proofgate/actions/runs/50940903311) — success (built and deployed the site).
- `Proofgate Demo` run [50940903199](https://github.com/Soro-merge/proofgate/actions/runs/50940903199) — success.

Live site: <https://soro-merge.github.io/proofgate/> (HTTP 200).

Deployed manifest (`https://soro-merge.github.io/proofgate/data/manifest.json`,
fetched 2026-12-22):

```json
{
  "schema_version": "proofgate-dashboard/1",
  "tool_version": "0.1.0",
  "source_commit": "df1886e8b5ae594922bac14700bc3766622b04d3",
  "guard_binary_sha256": "099fa4337f0b916b2d60b0e94056fe8f791dd98ccecea04040bc8a81a60bf322"
}
```

`source_commit` matches the pushed commit, so the deployed page was generated
from the code in that commit.

## 3. The seven bundles (all real `guard` output)

| # | Bundle id | Command | Exit | Expected result |
| --- | --- | --- | --- | --- |
| 1 | `vulnerable-fixture` | `guard scan` | 1 | `fail`, 6 findings (4 high, 2 medium) |
| 2 | `remediated-fixture` | `guard scan` | 0 | `pass`, 0 findings |
| 3 | `remediated-attestation` | `guard scan`, `guard attest` (no `--broadcast`), `guard verify` | 0, 0 | `pass`, 7 `MATCH` lines, `VERIFIED` |
| 4 | `tampered-receipt` | `guard verify` on a copy with `report_digest` = 64 zeros | 1 | `MISMATCH report_digest`, "do not trust this attestation" |
| 5 | `wasm-registry-upgrade` | `guard wasm diff registry.wasm registry-timelock.wasm` | 0 | `pass`, 7 changes, 0 high |
| 6 | `wasm-guarded-doc-only` | `guard wasm diff guarded.wasm candidate.wasm` | 0 | `pass`, 0 changes (identical interface) |
| 7 | `wasm-registry-downgrade` | `guard wasm diff registry-timelock.wasm registry.wasm` | 1 | `fail`, 7 changes, 7 high |

Bundle 3 is explicitly offline: `guard attest` ran without `--broadcast`, so no
network submission happened and the page states that. Bundle 4 is the negative
control for bundle 3.

## 4. Verification method

Verification was done in two rounds on the same day, both against the deployed
site:

**Round 1 — headless Chromium (before the interactive browser tooling came
back).** The in-app browser and the Chrome extension were unavailable at that
point (the browser subsystem failed after server restarts; the extension
reported `paired-offline`), so the installed Google Chrome was driven in
headless mode:

```powershell
& "C:\Program Files\Google\Chrome\Application\chrome.exe" --headless=new --disable-gpu `
  --user-data-dir <fresh-profile> --virtual-time-budget=12000 --enable-logging=stderr `
  --dump-dom <url> > <route>.html 2> <route>.console.txt
```

`--dump-dom` gives the fully rendered DOM after the app's fetches resolve, and
`--enable-logging=stderr` captures console messages and page errors. Each route's
DOM was then checked for expected content, and the console capture was scanned
for `CONSOLE`/`ERROR` lines. Screenshots were captured with `--screenshot` at
1280×2400.

**Round 2 — in-app browser interactive session (after the browser subsystem
reconnected).** The live site was opened in the in-app browser and driven
through the app: the home page was checked for real data, the Tampered receipt
card was activated, the browser Back action was used, the wasm-registry-downgrade
card was activated, and the "← All reports" link was used to return home. The
console was read for errors on each view and a full-page screenshot of the
tampered receipt view was captured. Note on method: one pointer click on the
card ref failed (`DOM.getNodeForLocation: No node found at given location`), so
card/link activation was dispatched as an in-page `click()` on the anchor; Back
used the browser's Back action. That is a real page-navigation click through the
app's own link handler, but not a pointer gesture.

## 5. Results

### Local server (`public/` served on `127.0.0.1:8799`) — 9 routes

`/`, `#/vulnerable-fixture`, `#/remediated-fixture`, `#/remediated-attestation`,
`#/tampered-receipt`, `#/wasm-registry-upgrade`, `#/wasm-guarded-doc-only`,
`#/wasm-registry-downgrade`, `#/no-such-bundle`.

All nine rendered the expected content, including:

- home cards with `6 findings`, `0 findings`, `7 changes`, `0 changes`,
  `receipt · verified`, `receipt rejected`, and PASS/FAIL badges;
- attestation detail with `VERIFIED`, `MATCH`, the real contract id
  `CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX` and the report
  digest `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51`;
- tampered detail with `REJECTED`, `MISMATCH report_digest` and `exit 1`;
- wasm detail views with the expected change names
  (`wasm-entrypoint-removed`, `wasm-type-removed`, …);
- the unknown-id route rendering "Report not found" with the requested id.

Console: **zero** `CONSOLE`/`ERROR` lines on every route.

### Deployed site (`https://soro-merge.github.io/proofgate/`) — 6 routes

`/`, `#/vulnerable-fixture`, `#/remediated-attestation`, `#/tampered-receipt`,
`#/wasm-registry-downgrade`, `#/no-such-bundle`.

Same checks, same results: expected content present on every route, and
**zero** `CONSOLE`/`ERROR` lines in every capture. This confirms the deployed
build (not just the local one) renders real data and is free of script errors.

The two committed screenshots were captured from the deployed site:
`docs/media/dashboard-home.png` (home, all seven cards) and
`docs/media/dashboard-tampered.png` (tampered receipt, REJECTED).

### In-app browser session (`https://soro-merge.github.io/proofgate/`)

- **Home** rendered the build information (tool version `0.1.0`, guard binary
  SHA-256 starting `099fa4337f0b…`, source commit `df1886e8b5ae…`) and all seven
  bundle cards with `7 bundles`, PASS/FAIL badges and the real stats (`6 findings`,
  `0 findings`, `receipt · verified`, `receipt rejected`).
- **Activating the Tampered receipt card** opened `#/tampered-receipt` with
  `VERIFICATION MISMATCH`, `FAIL`, `guard verify (tampered) exit 1`, the
  `REJECTED / Do not trust this attestation` panel, the rejected receipt table
  (`Report digest` = 64 zeros, `Tool binary hash` =
  `099fa4337f0b916b2d60b0e94056fe8f791dd98ccecea04040bc8a81a60bf322` matching
  the deployed manifest), and the verification log with `MATCH` lines plus
  `MISMATCH report_digest`.
- **Back** returned to the home list, which re-rendered the seven cards.
- **Activating the wasm-registry-downgrade card** opened
  `#/wasm-registry-downgrade` with `WASM INTERFACE DIFF`, `FAIL`, `exit 1`,
  baseline wasm SHA-256 `c34acd35…` and the `HIGH` `wasm-entrypoint-removed`
  rows (e.g. `apply_rotation`).
- **Activating "← All reports"** returned to the home list.
- **Console errors: 0** on every view in this session.

### Guided dashboard tour (`docs/tour/dashboard-onboarding.html`)

A self-contained single HTML file (both screenshots embedded as data URIs) with
8 steps of numbered callouts over the real controls. Loaded in headless Chromium
from `file://`: step 1 rendered (`Step 1 / 8`, 3 markers, 3 callout entries,
embedded image) with zero console errors. A temporary copy with a scripted
harness exercised Next click → step 2, Next click → step 3, ArrowRight → step 4,
ArrowLeft → step 3, Back click → step 2, Back click → step 1 (`prev` disabled at
step 1), and clicking the last dot → step 8 (`next` disabled at step 8); counters,
titles, marker counts and callout counts matched every step, zero console errors.
The in-app browser preview crashed when opening the local file (473 KB HTML with
embedded images), so the tour was verified in headless Chromium instead.

## 6. Limitations and honest caveats

- **Pointer click vs. in-page click.** In the in-app session, one pointer click
  on the card ref failed with `DOM.getNodeForLocation: No node found at given
  location`, so card and link activation was dispatched as an in-page `click()`
  on the anchor (the app's own navigation handler). Back used the browser's Back
  action. No literal pointer-driven click-through succeeded, and the other six
  routes were verified by direct route loads rather than clicking each card.
- **Platform-dependent receipt hash.** `tool_binary_hash` in the attestation
  receipt is the hash of the binary that generated it. The deployed receipt
  therefore differs from a locally generated one. The manifest publishes both
  the hash and the source commit, and the page says the receipt was produced at
  build time.
- **Read-only by design.** There is no hosted attestation service and no way to
  submit, sign or broadcast from the page. Anyone who wants a receipt runs the
  CLI locally (`guard attest`) or the included GitHub Action.
- **No mainnet claim.** Nothing here touches mainnet; the testnet evidence lives
  in `docs/evidence/testnet.md` and `docs/verification/e4-attester-rotation-proof.md`.

## 7. Reproduce

```bash
# build the guard binary from source (needs the wasm subcommands, so not bin/guard.exe)
cargo build --release -p guard

# generate the site from committed fixtures
python scripts/build-site.py --guard target/release/guard --out public --commit "$(git rev-parse HEAD)"

# serve and open
python -m http.server 8799 --directory public
```

The generator exits non-zero if any bundle's exit code, verdict, finding count
or severity count differs from what is expected, so a silent regression cannot
produce a green dashboard.
