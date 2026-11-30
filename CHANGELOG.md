# Changelog

All notable changes to this repo are recorded here. The format follows Keep a Changelog.

## [Unreleased]

### Added

- M0 bootstrap: Cargo workspace with `curafund-types`, `registry` and `wallet`; Rust 1.100.0 and soroban-sdk 29.0.1 pinned.
- Full specification of both contracts in `SPEC.md`: storage keys, functions, auth, error codes and events.
- Constructors and admin views for `registry` and `wallet`; shared TTL constants, plan types, `year_of` and `find_service`.
- CI: format, clippy, wasm build, wasm size budgets, tests, coverage, `cargo audit` and a gitleaks secret scan, with every action pinned to a commit SHA.
- Apache-2.0 licence and Contributor Covenant code of conduct.
