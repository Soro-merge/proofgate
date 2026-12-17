#!/usr/bin/env bash
# Reproduce the BLOCKED upgrade: a wasm hash with no attestation quorum.
# Safe and read-only: the transaction is rejected in simulation, so nothing is
# submitted and nothing on-chain changes.
set -uo pipefail

HASH="${1:-0000000000000000000000000000000000000000000000000000000000000001}"
GUARDED="CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F"

echo "Attempting to upgrade $GUARDED to unattested wasm hash $HASH"
echo "(expected: rejected in simulation, no transaction submitted)"
echo

stellar contract invoke \
  --id "$GUARDED" \
  --source-account guard-admin \
  --network testnet \
  -- upgrade --new_wasm_hash "$HASH"
STATUS=$?

echo
if [ "$STATUS" -ne 0 ]; then
  echo "RESULT: upgrade rejected as expected (exit $STATUS)."
  echo "The guarded contract still runs its previous wasm. No tx was submitted."
  exit 0
else
  echo "RESULT: upgrade unexpectedly succeeded - the guard is not working."
  exit 1
fi
