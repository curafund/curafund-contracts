#!/usr/bin/env bash
# Scripted clinic visit on testnet, against deployments/testnet.json:
# a sponsor funds a new patient's plan, the clinic requests a consultation
# at the plan price, the patient approves, and the clinic is paid at once.
# Exits non-zero if any balance or status is not what the spec says.
#
# Needs: Stellar CLI 28.1.0, Python 3, sha256sum, network access to testnet
# and friendbot, and a deployment made by scripts/deploy-testnet.sh with its
# default test USDC (the issuer identity mints the sponsor's USDC).
#
# Every run uses a new patient, so the yearly limits never get in the way.
# The clinic, sponsor and plan are created on the first run and reused.
#
# Usage: scripts/visit-testnet.sh
set -euo pipefail

cd "$(dirname "$0")/.."
NETWORK=testnet
ADMIN="${ADMIN:-curafund-admin}"
ISSUER_ID="curafund-usdc-issuer"
CLINIC_ID="curafund-clinic"
SPONSOR_ID="curafund-sponsor"
PATIENT_ID="curafund-patient-$(date -u +%Y%m%d%H%M%S)"
PYTHON="${PYTHON:-python3}"
USDC=10000000 # 1 USDC in the asset's smallest unit
PLAN=basic
SERVICES='[{"code":"consult","price":"50000000","max_per_year":6},{"code":"malaria_test","price":"20000000","max_per_year":4}]'
PRICE=$((5 * USDC))

step() { printf '\n==> %s\n' "$*"; }
fail() { printf 'FAILED: %s\n' "$*" >&2; exit 1; }

field() {
  "$PYTHON" -c 'import json,sys; d=json.load(open(sys.argv[1])); [d:=d[k] for k in sys.argv[2:]]; print(d)' \
    deployments/testnet.json "$@"
}
REGISTRY=$(field registry)
WALLET=$(field wallet)
ASSET=$(field asset contract)
LINE="$(field asset code):$(field asset issuer)"

# invoke SOURCE CONTRACT FUNCTION [ARGS...]; prints the result without quotes.
invoke() {
  local source=$1 contract=$2
  shift 2
  stellar contract invoke --quiet --network "$NETWORK" --source "$source" \
    --id "$contract" -- "$@" | tr -d '"'
}

ensure_identity() {
  if ! stellar keys address "$1" >/dev/null 2>&1; then
    stellar keys generate "$1" --network "$NETWORK" --fund >/dev/null
  fi
  stellar keys address "$1"
}

trust_usdc() {
  stellar tx new change-trust --quiet --source "$1" --line "$LINE" --network "$NETWORK" >/dev/null
}

hash_of() { printf '%s' "$1" | sha256sum | cut -d' ' -f1; }

step "Accounts"
CLINIC=$(ensure_identity "$CLINIC_ID")
SPONSOR=$(ensure_identity "$SPONSOR_ID")
PATIENT=$(ensure_identity "$PATIENT_ID")
trust_usdc "$CLINIC_ID"
trust_usdc "$SPONSOR_ID"
echo "clinic  $CLINIC"
echo "sponsor $SPONSOR"
echo "patient $PATIENT"

step "Admin registers the clinic and the $PLAN plan (first run only)"
if [ "$(invoke "$ADMIN" "$REGISTRY" is_clinic --clinic "$CLINIC")" != "true" ]; then
  invoke "$ADMIN" "$REGISTRY" add_clinic --clinic "$CLINIC" \
    --name_hash "$(hash_of 'Lekki Family Clinic')" >/dev/null
fi
if [ "$(invoke "$ADMIN" "$REGISTRY" get_plan --plan_id "$PLAN")" = "null" ]; then
  invoke "$ADMIN" "$REGISTRY" create_plan --plan_id "$PLAN" --services "$SERVICES" >/dev/null
fi
echo "clinic registered: $(invoke "$ADMIN" "$REGISTRY" is_clinic --clinic "$CLINIC")"

step "Sponsor receives 10 test USDC"
invoke "$ISSUER_ID" "$ASSET" mint --to "$SPONSOR" --amount $((10 * USDC)) >/dev/null

step "Patient enrolls and the sponsor funds 10 USDC"
invoke "$PATIENT_ID" "$WALLET" enroll --patient "$PATIENT" --plan_id "$PLAN" >/dev/null
invoke "$SPONSOR_ID" "$WALLET" fund --sponsor "$SPONSOR" --patient "$PATIENT" \
  --amount $((10 * USDC)) >/dev/null
BALANCE=$(invoke "$PATIENT_ID" "$WALLET" balance --patient "$PATIENT")
[ "$BALANCE" = $((10 * USDC)) ] || fail "balance after funding is $BALANCE"
echo "patient balance $BALANCE"

step "Clinic requests a consultation"
CLINIC_BEFORE=$(invoke "$CLINIC_ID" "$ASSET" balance --id "$CLINIC")
CLAIM=$(invoke "$CLINIC_ID" "$WALLET" request_claim --clinic "$CLINIC" --patient "$PATIENT" \
  --service consult --receipt_hash "$(hash_of "receipt for $PATIENT_ID")")
echo "claim $CLAIM: $(invoke "$PATIENT_ID" "$WALLET" claim --claim_id "$CLAIM")"

step "Patient approves claim $CLAIM"
invoke "$PATIENT_ID" "$WALLET" approve_claim --patient "$PATIENT" --claim_id "$CLAIM" >/dev/null

step "Check the outcome"
STATUS=$(invoke "$PATIENT_ID" "$WALLET" claim --claim_id "$CLAIM" |
  grep -o 'status:[A-Za-z]*' | cut -d: -f2)
BALANCE=$(invoke "$PATIENT_ID" "$WALLET" balance --patient "$PATIENT")
CLINIC_AFTER=$(invoke "$CLINIC_ID" "$ASSET" balance --id "$CLINIC")
USAGE=$(invoke "$PATIENT_ID" "$WALLET" usage --patient "$PATIENT" --service consult \
  --year "$(date -u +%Y)")
echo "claim status   $STATUS"
echo "patient left   $BALANCE"
echo "clinic paid    $((CLINIC_AFTER - CLINIC_BEFORE))"
echo "consults used  $USAGE"
[ "$STATUS" = "Paid" ] || fail "claim status is $STATUS"
[ "$BALANCE" = $((10 * USDC - PRICE)) ] || fail "patient balance is $BALANCE"
[ $((CLINIC_AFTER - CLINIC_BEFORE)) = "$PRICE" ] || fail "clinic was paid $((CLINIC_AFTER - CLINIC_BEFORE))"
[ "$USAGE" = 1 ] || fail "usage is $USAGE"
printf '\nVisit flow passed: claim %s paid %s to the clinic at the plan price.\n' "$CLAIM" "$PRICE"
