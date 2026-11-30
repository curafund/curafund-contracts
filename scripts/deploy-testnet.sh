#!/usr/bin/env bash
# Deploy the registry and the wallet to Stellar testnet and record their ids
# in deployments/testnet.json.
#
# Needs: Stellar CLI 28.1.0, Python 3, network access to testnet and
# friendbot. Keys live in the Stellar CLI's own config directory, never in
# this repo.
#
# Environment (all optional):
#   ADMIN       CLI identity of the plan admin        (default curafund-admin)
#   USDC_ASSET  CODE:ISSUER of the plan asset. Default: a test "USDC" issued
#               by the CLI identity curafund-usdc-issuer, created here,
#               because Circle's testnet USDC faucet cannot be scripted.
#
# Usage: scripts/deploy-testnet.sh
set -euo pipefail

cd "$(dirname "$0")/.."
NETWORK=testnet
ADMIN="${ADMIN:-curafund-admin}"
ISSUER_ID="curafund-usdc-issuer"
PYTHON="${PYTHON:-python3}"
WASM_DIR=target/wasm32v1-none/release
OUT=deployments/testnet.json

step() { printf '\n==> %s\n' "$*"; }

# Creates and funds a CLI identity on testnet unless it exists.
ensure_identity() {
  if ! stellar keys address "$1" >/dev/null 2>&1; then
    stellar keys generate "$1" --network "$NETWORK" --fund >/dev/null
  fi
  stellar keys address "$1"
}

step "Accounts"
ADMIN_ADDRESS=$(ensure_identity "$ADMIN")
echo "admin   $ADMIN_ADDRESS"

if [ -z "${USDC_ASSET:-}" ]; then
  ISSUER_ADDRESS=$(ensure_identity "$ISSUER_ID")
  USDC_ASSET="USDC:$ISSUER_ADDRESS"
  ASSET_SOURCE="$ISSUER_ID"
else
  ASSET_SOURCE="$ADMIN"
fi
echo "asset   $USDC_ASSET"

step "Plan asset contract"
ASSET_ID=$(stellar contract id asset --asset "$USDC_ASSET" --network "$NETWORK")
# Deploying the Stellar Asset Contract fails if it already exists; that is fine.
stellar contract asset deploy --asset "$USDC_ASSET" --source "$ASSET_SOURCE" \
  --network "$NETWORK" >/dev/null 2>&1 || true
echo "asset contract $ASSET_ID"

step "Build"
stellar contract build --quiet
"$PYTHON" scripts/check-wasm-sizes.py

step "Deploy registry"
REGISTRY_ID=$(stellar contract deploy --wasm "$WASM_DIR/curafund_registry.wasm" \
  --source "$ADMIN" --network "$NETWORK" -- --admin "$ADMIN_ADDRESS")
echo "registry $REGISTRY_ID"

step "Deploy wallet"
WALLET_ID=$(stellar contract deploy --wasm "$WASM_DIR/curafund_wallet.wasm" \
  --source "$ADMIN" --network "$NETWORK" -- \
  --admin "$ADMIN_ADDRESS" --registry "$REGISTRY_ID" --asset "$ASSET_ID")
echo "wallet   $WALLET_ID"

step "Write $OUT"
mkdir -p deployments
"$PYTHON" - "$OUT" "$ADMIN_ADDRESS" "$USDC_ASSET" "$ASSET_ID" "$REGISTRY_ID" "$WALLET_ID" <<'PY'
import datetime, json, sys
out, admin, asset, asset_id, registry, wallet = sys.argv[1:]
code, issuer = asset.split(":", 1)
record = {
    "network": "testnet",
    "deployed_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%dT%H:%M:%SZ"),
    "admin": admin,
    "asset": {"code": code, "issuer": issuer, "contract": asset_id},
    "registry": registry,
    "wallet": wallet,
}
with open(out, "w", encoding="utf-8", newline="\n") as handle:
    json.dump(record, handle, indent=2)
    handle.write("\n")
PY
cat "$OUT"
