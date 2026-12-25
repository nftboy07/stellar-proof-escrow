#!/usr/bin/env bash
# ProofEscrow end-to-end demo on Stellar TESTNET (never mainnet).
#
# One command:  ./scripts/demo.sh
#
# It generates throwaway testnet identities (admin/buyer/seller/verifier)
# under ./.stellar-config/ (gitignored — keys never leave this machine), funds
# them from friendbot, builds + deploys the contract against the native
# XLM Stellar Asset Contract, then runs two escrows:
#   1. verifier attests PASS  -> seller is paid
#   2. verifier attests FAIL  -> buyer is refunded
#   3. nobody attests         -> claim_timeout refunds the buyer
# Re-running reuses the identities and deploys a fresh contract instance.
set -euo pipefail
cd "$(dirname "$0")/.."

export PATH="$HOME/.cargo/bin:$PATH"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-2}"
STELLAR="${STELLAR_BIN:-stellar}"
CONFIG_DIR="$PWD/.stellar-config"
NETWORK=testnet
# Native XLM Stellar Asset Contract on testnet.
TOKEN="${TOKEN:-CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC}"

s() { "$STELLAR" --config-dir "$CONFIG_DIR" "$@"; }

echo "== identities (throwaway testnet keys, stored only in .stellar-config/) =="
for name in admin buyer seller verifier; do
  if ! s keys public-key "$name" >/dev/null 2>&1; then
    s keys generate "$name" >/dev/null
  fi
  # Friendbot funding is idempotent enough for a demo; ignore "already funded".
  s keys fund "$name" --network "$NETWORK" >/dev/null 2>&1 || true
  echo "$name: $(s keys public-key "$name")"
done
ADMIN=$(s keys public-key admin)
BUYER=$(s keys public-key buyer)
SELLER=$(s keys public-key seller)
VERIFIER=$(s keys public-key verifier)

if [ "${SKIP_TESTS:-0}" != "1" ]; then
  echo "== unit tests =="
  cargo test --quiet
fi

echo "== build wasm =="
s contract build
WASM=$(ls -t target/wasm32v1-none/release/*.wasm | head -1)
echo "wasm: $WASM"

echo "== deploy (constructor: admin + native XLM SAC) =="
CONTRACT_ID=$(s contract deploy --wasm "$WASM" --source admin --network "$NETWORK" \
  -- --admin "$ADMIN" --token "$TOKEN")
echo "contract: $CONTRACT_ID"

invoke() { # invoke <source> <fn> [args...]
  local source=$1; shift
  s contract invoke --id "$CONTRACT_ID" --source "$source" --network "$NETWORK" -- "$@"
}
balance() { # balance <address> -> stroops, read-only simulation
  s contract invoke --id "$TOKEN" --source admin --network "$NETWORK" --send=no \
    -- balance --id "$1"
}

# Synthetic demo evidence: hash of a pretend scope document, and of the
# verifier's pretend reports. In production these are SHA-256 digests of
# the real scope/report files, exchanged off-chain.
EVIDENCE_HASH=$(printf 'demo-scope: audit example-contract v1' | sha256sum | cut -d' ' -f1)
REPORT_PASS_HASH=$(printf 'demo-report: all checks passed' | sha256sum | cut -d' ' -f1)
REPORT_FAIL_HASH=$(printf 'demo-report: critical issue found' | sha256sum | cut -d' ' -f1)
DEADLINE=$(( $(date +%s) + 3600 ))

echo "== escrow 1: buyer locks 25 XLM, verifier attests PASS =="
echo "seller balance before: $(balance "$SELLER") stroops"
ID1=$(invoke buyer create_escrow --buyer "$BUYER" --seller "$SELLER" \
  --verifier "$VERIFIER" --amount 250000000 \
  --evidence_hash "$EVIDENCE_HASH" --deadline "$DEADLINE")
echo "escrow id: $ID1"
invoke verifier attest --verifier "$VERIFIER" --id "$ID1" \
  --report_hash "$REPORT_PASS_HASH" --passed true
echo "escrow state: $(invoke admin get_escrow --id "$ID1")"
echo "seller balance after:  $(balance "$SELLER") stroops (paid)"

echo "== escrow 2: buyer locks 10 XLM, verifier attests FAIL =="
echo "buyer balance before: $(balance "$BUYER") stroops"
ID2=$(invoke buyer create_escrow --buyer "$BUYER" --seller "$SELLER" \
  --verifier "$VERIFIER" --amount 100000000 \
  --evidence_hash "$EVIDENCE_HASH" --deadline "$DEADLINE")
echo "escrow id: $ID2"
invoke verifier attest --verifier "$VERIFIER" --id "$ID2" \
  --report_hash "$REPORT_FAIL_HASH" --passed false
echo "escrow state: $(invoke admin get_escrow --id "$ID2")"
echo "buyer balance after:  $(balance "$BUYER") stroops (refunded, minus fees)"

echo "== escrow 3: buyer locks 1 XLM, nobody attests, timeout refunds =="
SHORT_DEADLINE=$(( $(date +%s) + 45 ))
ID3=$(invoke buyer create_escrow --buyer "$BUYER" --seller "$SELLER" \
  --verifier "$VERIFIER" --amount 10000000 \
  --evidence_hash "$EVIDENCE_HASH" --deadline "$SHORT_DEADLINE")
echo "escrow id: $ID3 (waiting for its 45s deadline to pass...)"
sleep 55
# Permissionless: even the seller can trigger it, funds only go to buyer.
invoke seller claim_timeout --id "$ID3"
echo "escrow state: $(invoke admin get_escrow --id "$ID3")"

echo
echo "Done. Contract: $CONTRACT_ID"
echo "Explorer: https://stellar.expert/explorer/testnet/contract/$CONTRACT_ID"
