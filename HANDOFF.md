# Handoff

The state of this repo for whoever works on it next, human or agent. Rewrite this file at the end of every working session; do not append a diary. Keep it under one screen.

Last updated: 2026-11-30 (M0 bootstrap)

## Status

Current milestone: M0 bootstrap done on branch `m0-bootstrap`; M1 not started.
Local checks pass: `cargo fmt --all --check`, `cargo clippy --all-targets -- -D warnings`, `cargo test` (7 tests), `stellar contract build`, `python3 scripts/check-wasm-sizes.py`.
CI has not run yet: the repo is not on GitHub (no `curafund` organization yet).

## Done in the last session

- `SPEC.md` complete for `registry` and `wallet`: storage keys, functions with the milestone that builds each, auth, error codes with cause and remedy, events.
- Workspace with `curafund-types` (TTL constants, `Service`, `Plan`, `year_of`, `find_service`, `RegistryClient`), constructors and admin views of both contracts.
- Size budgets, CI (pinned SHAs), licence, code of conduct, README quick start, architecture.
- Decisions recorded: SDK pins, immutable plans, pending claims count toward yearly limits, extra claim checks, pause scope, audit ignore, licence.

## In progress

- Nothing.

## Next step

Build M1 starting with the `registry` functions (`add_clinic`, `remove_clinic`, `create_plan` and views) with one success test and one test per error, then the wallet in the order of `SPEC.md`, then the shared admin and upgrade functions, event snapshots, `scripts/deploy-testnet.sh` and a scripted visit flow.

## Open questions

- Owner to create the `curafund` GitHub organization, then this repo is pushed and CI's first run is checked.
- Turn on private vulnerability reporting in the repo settings once it exists (SECURITY.md relies on it).
- `withdraw` lets a patient take sponsor money back out; the PRD says sponsors want money to go to care. Kept as specified; raise it in M4's threat model.

## Things that will bite you

- On Windows, always set `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-gnu` before `cargo`, `rustup` or `stellar` in this folder; otherwise rustup downloads the MSVC toolchain, which cannot link here.
- The first build compiles the Soroban host and takes over ten minutes; `target/` grows past 1 GB.

## Do not change without asking

- The repo and organization names (checked as free on 2026-11-28).
- Error codes and event fields in `SPEC.md` once a version is tagged.
