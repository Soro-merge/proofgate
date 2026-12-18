# Clean-clone verification — Windows PowerShell

Executed 2026-12-18 against a fresh shallow clone of the public repository, not the working copy.

## Environment

- Windows, PowerShell
- Rust 1.100.1 via `stable-x86_64-pc-windows-gnu` (MinGW GCC already installed)
- No prebuilt `guard.exe` in the clone (`bin/` is intentionally gitignored), so the demo exercised
  the `cargo run -p guard` fallback rather than a locally built binary copied from the working repo.
- Commit cloned: `dcc801e` (before the constructor false-positive fix; scanner behavior for the demo
  fixtures is unchanged by that later fix).

## Commands

```powershell
git clone --depth 1 https://github.com/Soro-merge/proofgate.git `
  C:\Users\Devine\AppData\Local\Temp\opencode\proofgate-clean
Set-Location C:\Users\Devine\AppData\Local\Temp\opencode\proofgate-clean
$env:RUSTUP_TOOLCHAIN = "stable-x86_64-pc-windows-gnu"
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\demo.ps1
```

## Result

PASS. All six demo stages completed: vulnerable scan failed with findings, remediated scan passed,
receipt built, receipt verified by recomputation, tampered receipt rejected, and testnet evidence printed.
The full captured output is in `clean-clone-windows.log` in this directory.

## Environment issue encountered (not hidden)

The first run, before setting `RUSTUP_TOOLCHAIN`, selected the default Windows MSVC toolchain and failed
with `link.exe not found` while compiling `proc-macro2`. Setting the documented GNU host toolchain for this
machine fixed it. On Windows machines with MSVC Build Tools, no override is required. Linux and macOS use
`rust-toolchain.toml` directly and do not need this workaround.

## What this does and does not prove

- Proves the demo works from a fresh public clone with no copied local artifacts.
- Does not yet prove a toolchain-free judge path: the clone used cargo because release binaries have not
  been published. That separate requirement stays open until a release is produced and downloaded.
- Does not yet prove the bash path on Linux. It is verified separately in CI/clean-room work.
