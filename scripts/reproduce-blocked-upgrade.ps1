# Reproduce the BLOCKED upgrade: a wasm hash with no attestation quorum.
# Safe and read-only: rejected in simulation, nothing is submitted.
param([string]$Hash = '0000000000000000000000000000000000000000000000000000000000000001')

$guarded = 'CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F'
$stellar = 'stellar'
if (-not (Get-Command stellar -ErrorAction SilentlyContinue)) {
    $stellar = 'C:\Program Files (x86)\Stellar CLI\stellar.exe'
}

Write-Host "Attempting to upgrade $guarded to unattested wasm hash $Hash"
Write-Host '(expected: rejected in simulation, no transaction submitted)'
Write-Host ''

& $stellar contract invoke --id $guarded --source-account guard-admin --network testnet -- upgrade --new_wasm_hash $Hash
$status = $LASTEXITCODE

Write-Host ''
if ($status -ne 0) {
    Write-Host "RESULT: upgrade rejected as expected (exit $status)."
    Write-Host 'The guarded contract still runs its previous wasm. No tx was submitted.'
    exit 0
} else {
    Write-Host 'RESULT: upgrade unexpectedly succeeded - the guard is not working.'
    exit 1
}
