#!/usr/bin/env bash
# Proofgate - one-command demo.
#
# Default mode is OFFLINE REPLAY: it uses the real testnet contract IDs and
# transaction hashes recorded in deployments/testnet.json, and says so.
# Pass --live to also publish a fresh attestation (requires the Stellar CLI
# and the guard-attester3 testnet identity).
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT="$(pwd)"
LIVE="${1:-offline}"

echo "== Proofgate demo =="
echo "root: $ROOT"
echo "mode: $LIVE"

# ---- pick a guard binary: prebuilt first, cargo fallback --------------------
if [ -x "$ROOT/bin/guard" ]; then
  GUARD=("$ROOT/bin/guard")
elif [ -x "$ROOT/bin/guard.exe" ]; then
  GUARD=("$ROOT/bin/guard.exe")
else
  if ! command -v cargo >/dev/null 2>&1; then
    echo "No prebuilt binary and no Rust toolchain found."
    echo "Install Rust: https://rustup.rs  (or use the release binary in bin/)"
    exit 2
  fi
  GUARD=(cargo run --quiet -p guard --)
fi
echo "guard: ${GUARD[*]}"

# The v3 demo needs the 3.x CLI (the archived v1.0.0-hackathon asset is guard
# 0.1.0 and does not understand the v2/v3 rules or the policy subcommand).
GUARD_VERSION="$("${GUARD[@]}" --version 2>/dev/null || true)"
case "$GUARD_VERSION" in
  "guard 3."*) ;;
  *)
    echo "Proofgate demo needs guard 3.x (found: ${GUARD_VERSION:-no version output})."
    echo "Download the v3.0.0 asset for your OS from https://github.com/Soro-merge/proofgate/releases/latest"
    echo "and put it in bin/ (guard on Linux/macOS, guard.exe on Windows)."
    exit 2
    ;;
esac
echo "version: $GUARD_VERSION"

step() { echo; echo "---- $* ----"; }

step "1/6 scan the VULNERABLE pair (must fail with named findings)"
set +e
"${GUARD[@]}" scan --baseline fixtures/vulnerable/baseline --candidate fixtures/vulnerable/candidate
VULN=$?
set -e
if [ "$VULN" -ne 1 ]; then
  echo "expected exit code 1 for the vulnerable pair, got $VULN"
  exit 1
fi

step "2/6 scan the REMEDIATED pair (must pass)"
"${GUARD[@]}" scan --baseline fixtures/remediated/baseline --candidate fixtures/remediated/candidate

step "3/6 build the attestation receipt (offline)"
"${GUARD[@]}" attest \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm \
  --contract-id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
  --admin-id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 \
  --attester guard-attester3 \
  --registry CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX \
  --out out/receipt.json

step "4/6 verify the receipt by recomputation (must be all MATCH)"
"${GUARD[@]}" verify \
  --receipt out/receipt.json \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm

step "5/6 sabotage: a tampered receipt must FAIL verification"
python - "$ROOT/out/receipt.json" <<'PY' 2>/dev/null || cp out/receipt.json out/tampered.json
import json,sys
p=sys.argv[1]
r=json.load(open(p))
r['report_digest']='0'*64
json.dump(r,open('out/tampered.json','w'),indent=2)
PY
set +e
"${GUARD[@]}" verify \
  --receipt out/tampered.json \
  --baseline fixtures/remediated/baseline \
  --candidate fixtures/remediated/candidate \
  --wasm contracts/prebuilt/candidate.wasm
TAMPER=$?
set -e
if [ "$TAMPER" -ne 1 ]; then
  echo "expected exit code 1 for the tampered receipt, got $TAMPER"
  exit 1
fi

step "6/6 on-chain evidence (testnet)"
echo "registry:  CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX"
echo "guarded:   CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F"
echo "attested candidate wasm hash: 69da5c2132225df061293e06f40a08b1b5e093e807f6f7b941c2ba0572d1ac51"
echo "attestation txs:"
echo "  https://stellar.expert/explorer/testnet/tx/4bf9df74b046522e6ca12843da1503ee53c7167617f7fa27ff5b2882abccacb2"
echo "  https://stellar.expert/explorer/testnet/tx/2c9b6d2e241a94fe8cc7c148d1c9078b12f5715125eed94f03f6a5fc8e0f654f"
echo "allowed upgrade tx (version is now 2):"
echo "  https://stellar.expert/explorer/testnet/tx/cf4de2506acaf86ad4a3416dcb6e65bfd9f30e6b94b3218b50c85abca5d75978"
echo "unattested upgrade: REJECTED in simulation (UnreachableCodeReached), no tx exists -"
echo "  reproduce it with scripts/reproduce-blocked-upgrade.sh"

if [ "$LIVE" = "--live" ]; then
  if ! command -v stellar >/dev/null 2>&1; then
    echo "--live requested but the Stellar CLI is not on PATH."
    echo "Install: winget install --id Stellar.StellarCLI  (or brew install stellar-cli)"
    exit 2
  fi
  step "LIVE: broadcast a fresh attestation from guard-attester3"
  "${GUARD[@]}" attest \
    --baseline fixtures/remediated/baseline \
    --candidate fixtures/remediated/candidate \
    --wasm contracts/prebuilt/candidate.wasm \
    --contract-id CDUQ4WEWL3HBWVKMUAYFC4T4ANRE73ZA5V4O4KQGXINVDTYQ5YEXL26F \
    --admin-id GDJE3HMO2GU3SYDC6J2OOUWC22GPJN7JYYUOIIDVTPPWXK7YL3YTW7B5 \
    --attester guard-attester3 \
    --registry CBEQFVNL5Q3MXKGVFZ4H3GNAPISJJJ7DAOLIEYNXGCKNMRNACPNB5WZX \
    --out out/receipt-live.json \
    --broadcast
fi

echo
echo "DEMO COMPLETE"
if [ "$LIVE" = "--live" ]; then
  echo "On-chain attestation was broadcast in this run."
else
  echo "OFFLINE REPLAY: scan/verify ran locally; on-chain IDs and tx hashes are the"
  echo "recorded testnet deployment from 2026-12-16, not new transactions from this run."
fi
