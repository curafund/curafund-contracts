# Changelog

All notable changes to this repo are recorded here. The format follows Keep a Changelog.

## [Unreleased]

### Added

- Owner decisions on threats T5, T7, T8 and T11 in `docs/DECISIONS.md`, linked from `THREAT_MODEL.md`, with issues #14 (withdraw cap), clinic-web#12 and patient-app#12, #13.

- M4 Wave-ready:
  - `THREAT_MODEL.md`: clinic fraud, patient coercion, privacy, admin and infrastructure threats, with open items T1 to T15 linked to issues.
  - 10 issues (#3 to #12) written from the threat model, the project plan's starter issues and recorded gaps, each with files, acceptance criteria and a complexity label (25 across the three repos).
  - The issue standard and task form follow Drips' guide for maintainers: Trivial, Medium and High complexity, and what a pull request must include.

- M1 contracts:
  - `registry`: `add_clinic`, `remove_clinic`, `create_plan` with price-list validation, `is_clinic`, `clinic_name_hash`, `get_plan`.
  - `wallet`: `enroll`, `fund`, `request_claim` priced from the plan within yearly limits, `approve_claim` paying the clinic at once, `reject_claim`, `withdraw`, `pause` / `unpause`, and the `account`, `balance`, `claim`, `usage` and `is_paused` views.
  - Both: `transfer_admin` and time-locked `propose_upgrade` / `execute_upgrade` / `cancel_upgrade`.
  - 93 tests, including a full year of care that checks balances are conserved.
  - `scripts/deploy-testnet.sh` and the first testnet deployment in `deployments/testnet.json`.
  - `scripts/visit-testnet.sh`, a scripted visit from sponsor funding to clinic payment, passing on testnet.

### Changed

- Wasm size budgets raised with each function in M1: registry 9900 bytes (8233 measured), wallet 20400 bytes (16999 measured).

- M0 bootstrap: Cargo workspace with `curafund-types`, `registry` and `wallet`; Rust 1.100.0 and soroban-sdk 29.0.1 pinned.
- Full specification of both contracts in `SPEC.md`: storage keys, functions, auth, error codes and events.
- Constructors and admin views for `registry` and `wallet`; shared TTL constants, plan types, `year_of` and `find_service`.
- CI: format, clippy, wasm build, wasm size budgets, tests, coverage, `cargo audit` and a gitleaks secret scan, with every action pinned to a commit SHA.
- Apache-2.0 licence and Contributor Covenant code of conduct.
