# Handoff

The state of this repo for whoever works on it next, human or agent. Rewrite this file at the end of every working session; do not append a diary. Keep it under one screen.

Last updated: 2026-11-30 (M1 contracts)

## Status

Current milestone: M1 contracts done on branch `m1-contracts`; M0 merged into `main`.
Local checks pass: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (93 tests), `stellar contract build`, `python3 scripts/check-wasm-sizes.py` (registry 8233 / 9900, wallet 16999 / 20400 bytes).
Deployed to testnet (ids in `deployments/testnet.json` and the README); `scripts/visit-testnet.sh` passed twice against it.

## Done in the last session

- Every function in `SPEC.md` for `registry` and `wallet`, one batch per function or closely related pair, each with a success test, a test per error, an auth test and an event check.
- `test(wallet)`: a full year of care proving the wallet always holds exactly the sum of tracked balances.
- `scripts/deploy-testnet.sh` (test USDC, registry, wallet, `deployments/testnet.json`) and `scripts/visit-testnet.sh` (sponsor funds, clinic claims, patient approves, clinic paid).
- README, CHANGELOG, ARCHITECTURE (data flow), five new decisions.

## In progress

- Nothing.

## Next step

Open and merge the M1 pull request, then build `curafund-clinic-web` M2 against the testnet ids above: a clinic signs in with its wallet, creates a claim for a patient and sees it paid after the patient approves (generate TypeScript bindings with `stellar contract bindings typescript` from the deployed wallet).

## Open questions

- `withdraw` lets a patient take sponsor money back out; the PRD says sponsors want money to go to care. Kept as specified; raise it in M4's threat model.
- Where the patient app keeps patients' keys (needed before patient-app M3).

## Things that will bite you

- On Windows, always set `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-gnu` before `cargo`, `rustup` or `stellar` in this folder; otherwise rustup downloads the MSVC toolchain, which cannot link here.
- `.cargo/config.toml` adds a linker flag for Windows GNU only; setting other `RUSTFLAGS` rebuilds every host crate (over ten minutes, about 2 GB in `target/`). Drive C: is nearly full.
- The visit script mints test USDC with the `curafund-usdc-issuer` identity, so it only works with a deployment made by `deploy-testnet.sh` on this machine's Stellar CLI keys (or one that copies them).
- `cargo audit` ignores two advisories that only reach the test host; re-check both at every soroban-sdk upgrade.

## Do not change without asking

- The repo and organization names.
- Error codes and event fields in `SPEC.md` once a version is tagged.
