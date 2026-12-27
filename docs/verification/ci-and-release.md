# CI, release and download verification (2026-12-18 UTC)

> **Status: historical v1.0.0-hackathon snapshot.** Current CI, release and
> live-site evidence for `v3.0.0` (runs `ci` 51632363857 / 51640935547,
> `Proofgate Demo` 51632363801 / 51640935512, Pages 51632363924, `release`
> 51633569544, 12 assets, live manifest `proofgate-dashboard/3` with 13
> bundles) is in
> [`docs/verification/v3-project-policy.md`](v3-project-policy.md) §10. See
> [`docs/verification/README.md`](README.md) for the document index.

All links below point to real GitHub Actions runs on `Soro-merge/proofgate`.

## Final commit and tag

- Final release tag: `v1.0.0-hackathon` → commit `c7a1670` (`Release: use explicit Intel and Apple Silicon macOS runner labels`).
- Main also contains docs/feature-guide commits after the tag; the release binaries were built from `c7a1670`.
- Earlier release attempt (`50336878624`) exposed a workflow bug: GitHub's `macos-latest` is now
  arm64, so the `guard-macos-x86_64` asset was byte-size-identical to the arm64 build. That release
  was deleted, the tag moved to `c7a1670` with explicit `macos-15-intel` (Intel) and
  `macos-15` (Apple Silicon) runner labels, and the release was recreated. The final release run
  below is the verified one.

## Green CI runs

| Workflow | Run | Commit | Result |
| --- | --- | --- | --- |
| `ci` | [#7](https://github.com/Soro-merge/proofgate/actions/runs/50335982919) | `e4e860d` | success — fmt, clippy, 17 tests, Stellar CLI 30.1.0 (prebuilt + checksum), contracts build, CLI build, `demo.sh`, structure check |
| `Proofgate Demo` | [#6](https://github.com/Soro-merge/proofgate/actions/runs/50335983362) | `e4e860d` | success — expected-fail, expected-pass, composite action pass/fail/offline-attest; 4 artifacts and finding annotations visible on run page |
| `ci` | [#8](https://github.com/Soro-merge/proofgate/actions/runs/50336425875) | `16ba39b` | success — adds `demo (clean fallback without prebuilt binary)` on Linux |
| `Proofgate Demo` | [main run](https://github.com/Soro-merge/proofgate/actions/runs/50337694814) | `62a8060` | success — adds `Composite Action (download release binary)`, downloading the real Linux release asset |
| `ci` | [main run](https://github.com/Soro-merge/proofgate/actions/runs/50337694847) | `62a8060` | success |
| `ci` | [main run](https://github.com/Soro-merge/proofgate/actions/runs/50338149713) | `c7a1670` | success |
| `Proofgate Demo` | [main run](https://github.com/Soro-merge/proofgate/actions/runs/50338149747) | `c7a1670` | success — all 6 jobs including release-binary download action |
| `release` | [tag run](https://github.com/Soro-merge/proofgate/actions/runs/50338435526) | `c7a1670` | success — all 5 jobs completed successfully |

## Final release assets verified by download

Release URL: https://github.com/Soro-merge/proofgate/releases/tag/v1.0.0-hackathon
(12 assets; downloaded to `%TEMP%\opencode\proofgate-release-check2`).

| Asset | SHA-256 (downloaded) | Check |
| --- | --- | --- |
| `guard-linux-x86_64` | `d87fd60bf9a5a5f1d00cc9f14ecbb95f8f9528d73bc00a0fe235d7b603b47279` | Matches `.sha256`; ELF magic `7f454c46`; ran in composite-action download job on Ubuntu |
| `guard-macos-x86_64` | `5d42d8e194ec2ca78d899249efb6ed2766edec815ee05309eb17376e489b3c6e` | Matches `.sha256`; Mach-O 64 magic `0xfeedfacf`, cputype `0x01000007` (x86_64); built on `macos-15-intel` |
| `guard-macos-aarch64` | `f88be1446f4951d54b0995e39b3a471d60c4d1c162962b007a2b9f1786bcd200` | Matches `.sha256`; Mach-O 64 magic `0xfeedfacf`, cputype `0x0100000c` (arm64); built on `macos-15` |
| `guard-windows-x86_64.exe` | `2901f7ced53e9a62cfa9f081334ec9a7746dcb73cd1ea48b756915cd97adad0d` | Matches `.sha256`; runs on Windows (`guard 0.1.0`) and scans remediated fixture (`verdict=pass`) |
| `registry.wasm` | `7543179791247f6a29408a26a86bde6f906de6a8cfb7c18329a7ef7597301162` | Matches `SHA256SUMS.txt` and `contracts/prebuilt/registry.wasm` |
| `guarded.wasm` | `368da719611f656639bcd9d95c79ea72bbc2cff5681fc28197380995c4c62b78` | Matches `SHA256SUMS.txt` and `contracts/prebuilt/guarded.wasm` |
| `candidate.wasm` | `69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51` | Matches `SHA256SUMS.txt` and `contracts/prebuilt/candidate.wasm` (the tested wasm hash) |

Checksum files for the CLI binaries were also verified against the downloaded files
(PowerShell `Get-FileHash -Algorithm SHA256`), and `SHA256SUMS.txt` was verified for
all three wasms. The Windows `.sha256` line uses the GNU `*filename` binary marker;
checksum comparison strips the marker.

Not verified: executing the macOS binaries on macOS hardware (build jobs succeeded
on native Intel/arm64 runners and headers were inspected, but this machine is Windows).

## Final logged-out clean clone with release binary

After the docs commit `403f3b7`, a fresh `git clone --depth 1` was made to
`%TEMP%\opencode\proofgate-final`. The Windows release asset
`guard-windows-x86_64.exe` was downloaded into `bin\guard.exe`, its SHA-256 was
verified (`2901f7ced53e9a62cfa9f081334ec9a7746dcb73cd1ea48b756915cd97adad0d`), and
`powershell -NoProfile -ExecutionPolicy Bypass -File scripts\demo.ps1` ran all six
stages using `bin/guard.exe` (no `cargo run` fallback) and printed `DEMO COMPLETE`.
Full output: `final-release-check-windows.log` in this directory.
