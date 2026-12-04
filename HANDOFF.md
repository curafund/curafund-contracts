# Handoff

The state of this repo for whoever works on it next, human or agent. Rewrite this file at the end of every working session; do not append a diary. Keep it under one screen.

Last updated: 2026-12-04 (patient app verified on a real phone)

## Status

Current milestone: M4 Wave-ready done on branch `m4-wave-ready`; M0 and M1 merged into `main`, both apps' M2 and M3 merged in their repos.
Open issues: 10 here (#3 to #12), 25 across CuraFund, every one with editable files, testable acceptance criteria and a `complexity:` label. `THREAT_MODEL.md` links its open items to them.
On 2026-12-04 a real Android phone enrolled, was funded, approved claim 15 and withdrew on these testnet contracts.
Contracts unchanged since M1: 93 tests, testnet ids in `deployments/testnet.json`.

## Done in the last session

- Issue standard and task form updated from Drips' "Creating Meaningful Issues" guide (Trivial, Medium and High complexity; what a pull request must include).
- `THREAT_MODEL.md` (T1 to T15) and links to it from `SECURITY.md` and the README.
- The issues above, created on GitHub with `complexity: trivial | medium | high` labels.

## In progress

- Nothing.

## Next step

Apply to Stellar Wave with the organization: one maintainer reachable during the wave week, issues reviewed within 24 hours, merged only with green CI and every acceptance criterion met (`docs/standards/05-waves-and-issues.md`).

## Open questions

- None blocking. The four threats that needed the owner (T5, T7, T8, T11) were decided on 2026-12-01, and patient keys stay on the phone (patient-app decision, M3); see `docs/DECISIONS.md`.

## Things that will bite you

- On Windows, always set `RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-gnu` before `cargo`, `rustup` or `stellar` in this folder; otherwise rustup downloads the MSVC toolchain, which cannot link here.
- `.cargo/config.toml` adds a linker flag for Windows GNU only; setting other `RUSTFLAGS` rebuilds every host crate (over ten minutes, about 2 GB in `target/`). Drive C: is nearly full.
- The visit script mints test USDC with the `curafund-usdc-issuer` identity, so it only works with a deployment made by `deploy-testnet.sh` on this machine's Stellar CLI keys (or one that copies them).
- `cargo audit` ignores two advisories that only reach the test host; re-check both at every soroban-sdk upgrade.

## Do not change without asking

- The repo and organization names.
- Error codes and event fields in `SPEC.md` once a version is tagged.
