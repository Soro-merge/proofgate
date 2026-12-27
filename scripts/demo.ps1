# Proofgate - one-command demo (PowerShell).
# Default mode is OFFLINE REPLAY of the recorded testnet deployment.
# Usage: powershell -ExecutionPolicy Bypass -File scripts/demo.ps1 [-Live]
param([switch]$Live)

$ErrorActionPreference = 'Stop'
Set-Location (Join-Path $PSScriptRoot '..')
$root = (Get-Location).Path

Write-Host "== Proofgate demo =="
Write-Host "root: $root"
Write-Host ("mode: " + ($(if ($Live) { 'live' } else { 'offline replay' })))

$guardExe = $null
if (Test-Path "$root/bin/guard.exe") { $guardExe = "$root/bin/guard.exe" }
elseif (Test-Path "$root/bin/guard") { $guardExe = "$root/bin/guard" }
$useCargo = $false
if (-not $guardExe) {
    if (Get-Command cargo -ErrorAction SilentlyContinue) {
        $useCargo = $true
        Write-Host 'No prebuilt binary found; using cargo run -p guard (Rust required).'
    } else {
        Write-Host 'No prebuilt binary in bin/ and no Rust toolchain found.'
        Write-Host 'Either download the release binary into bin/, or install Rust: https://rustup.rs'
        exit 2
    }
} else {
    Write-Host "guard: $guardExe"
}

# The v3 demo needs the 3.x CLI (the archived v1.0.0-hackathon asset is guard
# 0.1.0 and does not understand the v2/v3 rules or the policy subcommand).
$guardVersion = (& {
    if ($script:useCargo) { cargo run --quiet -p guard -- --version }
    else { & $script:guardExe --version }
} 2>$null | Select-Object -First 1)
if ("$guardVersion" -notmatch '^guard 3\.') {
    Write-Host "Proofgate demo needs guard 3.x (found: $guardVersion)."
    Write-Host 'Download the v3.0.0 asset for your OS from https://github.com/Soro-merge/proofgate/releases/latest'
    Write-Host 'and put it in bin/ (guard on Linux/macOS, guard.exe on Windows).'
    exit 2
}
Write-Host "version: $guardVersion"

# Automatic $args preserves every subcommand argument exactly as passed.
function Invoke-Guard {
    if ($script:useCargo) {
        & cargo run --quiet -p guard -- @args
    } else {
        & $script:guardExe @args
    }
    return $LASTEXITCODE
}
function Step($msg) { Write-Host ""; Write-Host "---- $msg ----" }

$BASELINE = 'fixtures/remediated/baseline'
$CANDIDATE = 'fixtures/remediated/candidate'
$WASM = 'contracts/prebuilt/candidate.wasm'
$CONTRACT = 'CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F'
$ADMIN = 'GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5'
$REGISTRY = 'CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX'

Step '1/6 scan the VULNERABLE pair (must fail with named findings)'
Invoke-Guard scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate
$v = $LASTEXITCODE
if ($v -ne 1) { Write-Host "expected exit code 1, got $v"; exit 1 }

Step '2/6 scan the REMEDIATED pair (must pass)'
Invoke-Guard scan --baseline $BASELINE --candidate $CANDIDATE
if ($LASTEXITCODE -ne 0) { Write-Host "remediated pair must pass"; exit 1 }

Step '3/6 build the attestation receipt (offline)'
Invoke-Guard attest --baseline $BASELINE --candidate $CANDIDATE --wasm $WASM --contract-id $CONTRACT --admin-id $ADMIN --attester guard-attester3 --registry $REGISTRY --out out/receipt.json

Step '4/6 verify the receipt by recomputation (must be all MATCH)'
Invoke-Guard verify --receipt out/receipt.json --baseline $BASELINE --candidate $CANDIDATE --wasm $WASM
if ($LASTEXITCODE -ne 0) { Write-Host "verification of the untampered receipt failed"; exit 1 }

Step '5/6 sabotage: a tampered receipt must FAIL verification'
$receipt = Get-Content out/receipt.json -Raw | ConvertFrom-Json
$receipt.report_digest = '0' * 64
$receipt | ConvertTo-Json -Depth 8 | Set-Content out/tampered.json
Invoke-Guard verify --receipt out/tampered.json --baseline $BASELINE --candidate $CANDIDATE --wasm $WASM
if ($LASTEXITCODE -ne 1) { Write-Host "tampered receipt must fail with exit code 1"; exit 1 }

Step '6/6 on-chain evidence (testnet)'
Write-Host 'registry:  CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX'
Write-Host 'guarded:   CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F'
Write-Host 'attested candidate wasm hash: 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51'
Write-Host 'attestation txs:'
Write-Host '  https://stellar.expert/explorer/testnet/tx/4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2'
Write-Host '  https://stellar.expert/explorer/testnet/tx/2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f'
Write-Host 'allowed upgrade tx (version is now 2):'
Write-Host '  https://stellar.expert/explorer/testnet/tx/cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978'
Write-Host 'unattested upgrade: REJECTED in simulation (UnreachableCodeReached), no tx exists -'
Write-Host '  reproduce it with scripts/reproduce-blocked-upgrade.sh'

if ($Live) {
    $stellarCmd = Get-Command stellar -ErrorAction SilentlyContinue
    if (-not $stellarCmd) {
        $candidate = "C:\Program Files (x86)\Stellar CLI\stellar.exe"
        if (Test-Path $candidate) { $stellarCmd = $candidate }
    }
    if (-not $stellarCmd) {
        Write-Host '-Live requested but the Stellar CLI is not on PATH.'
        Write-Host 'Install: winget install --id Stellar.StellarCLI'
        exit 2
    }
    Step 'LIVE: broadcast a fresh attestation from guard-attester3'
    $env:PATH = "$env:PATH;C:\Program Files (x86)\Stellar CLI"
    Invoke-Guard attest --baseline $BASELINE --candidate $CANDIDATE --wasm $WASM --contract-id $CONTRACT --admin-id $ADMIN --attester guard-attester3 --registry $REGISTRY --out out/receipt-live.json --broadcast
}

Write-Host ''
Write-Host 'DEMO COMPLETE'
if ($Live) {
    Write-Host 'On-chain attestation was broadcast in this run.'
} else {
    Write-Host 'OFFLINE REPLAY: scan/verify ran locally; on-chain IDs and tx hashes are the'
    Write-Host 'recorded testnet deployment from 2026-12-16, not new transactions from this run.'
}
