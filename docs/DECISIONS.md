# Decisions

Architecture and product decisions for this repo, newest first. Add an entry whenever a choice is made that the PRD, SPEC or standards do not already settle. Never edit an old entry; if a decision changes, add a new entry that supersedes it.

## 2026-11-30: Ignore RUSTSEC-2026-0620 (curve25519-dalek 4) until soroban-sdk moves past it

- Status: accepted; remove when soroban-sdk no longer depends on curve25519-dalek 4
- Context: the first CI run's `cargo audit` failed on RUSTSEC-2026-0620, an arithmetic bug in curve25519-dalek 4.1.3's AVX-512 backend, reached through soroban-sdk -> soroban-env-host -> ed25519-dalek 2.2.
- Options: upgrade to soroban-sdk 30.0.0 (does not help: soroban-env-host 30.0.0 still requires ed25519-dalek ^2, which pins curve25519-dalek ^4); drop the audit (weakens CI); ignore this one advisory with the reason recorded.
- Decision: ignore exactly this advisory ID in `.cargo/audit.toml`.
- Reason: the deployed contracts do not contain the crate; on 2026-11-30 `cargo tree --target wasm32v1-none -e normal -i curve25519-dalek@4.1.3` printed nothing. It runs only in the test host and tooling.
- Consequences: every other advisory still fails CI. Re-check at every soroban-sdk upgrade.

## 2026-11-30: Ignore RUSTSEC-2026-0387 (crypto-bigint 0.5) until soroban-sdk moves past it

- Status: accepted; remove when soroban-sdk no longer depends on crypto-bigint 0.5
- Context: `cargo audit` reports RUSTSEC-2026-0387, a timing variability issue in crypto-bigint 0.5.5, reached through soroban-sdk -> soroban-env-host -> elliptic-curve 0.13. The sibling cropvane-contracts hit it on its first CI run.
- Options: patch or downgrade the SDK (not possible: elliptic-curve 0.13 pins crypto-bigint ^0.5); drop the audit (weakens CI); ignore this one advisory with the reason recorded.
- Decision: ignore exactly this advisory ID in `.cargo/audit.toml`.
- Reason: the deployed contracts link soroban-env-guest, not the host; on 2026-11-30 `cargo tree --target wasm32v1-none -e normal -i crypto-bigint@0.5.5` printed nothing. The crate runs only in tests and tooling.
- Consequences: every other advisory still fails CI. Re-check at every soroban-sdk upgrade.

## 2026-11-30: Local Windows builds use the GNU toolchain

- Status: accepted
- Context: The maintainer's Windows machine has no Visual Studio C++ build tools, so the default MSVC toolchain cannot link build scripts.
- Decision: build and test locally with `1.100.0-x86_64-pc-windows-gnu` by setting `RUSTUP_TOOLCHAIN`; CI uses Linux and the pinned `1.100.0`.
- Reason: same compiler version, no extra install of several gigabytes.
- Consequences: documented in the README quick start. Running `rustup` or `cargo` in this folder without `RUSTUP_TOOLCHAIN` set makes rustup download the MSVC toolchain.

## 2026-11-30: soroban-sdk 29.0.1 with Rust 1.100.0 and Stellar CLI 28.1.0

- Status: accepted
- Context: The standards cite plimsoll-contracts' pins (soroban-sdk 28) as a reference; that repo and the sibling cropvane-contracts have moved to 29.0.1.
- Options: soroban-sdk 28.0.0; soroban-sdk 29.0.1.
- Decision: soroban-sdk 29.0.1, Rust 1.100.0, Stellar CLI 28.1.0 (checksum-verified in CI).
- Reason: the newest combination already proven together in active Stellar Wave repos' CI.
- Consequences: a future SDK bump changes `SPEC.md`'s versions table, the workspace dependency and possibly the size budgets in one pull request.

## 2026-11-30: Plans are immutable in v1

- Status: accepted
- Context: The seed spec has `create_plan` but no way to change a plan; a later starter issue adds price changes for future claims only.
- Decision: no update or delete for plans in v1.
- Reason: a claim's price is then always the price the patient enrolled under, with no extra state to track.
- Consequences: the starter issue "update a plan's prices only for future claims" must add versioning, not edit `Plan(Symbol)` in place.

## 2026-11-30: Pending claims count toward the yearly limit

- Status: accepted
- Context: The seed spec checks `YearlyLimitReached` in `request_claim` but does not say whether pending claims count.
- Options: count only paid claims (a clinic could queue more pending claims than the plan allows); count pending and paid claims and release on rejection.
- Decision: `Usage` counts pending and paid claims; `reject_claim` subtracts 1 from the claim's own year.
- Reason: the limit holds no matter how many claims are queued, and the check happens once, at request time.
- Consequences: the claim stores its `year` so rejection decrements the right counter even across a year boundary.

## 2026-11-30: Extra checks on claims beyond the seed spec

- Status: accepted
- Context: The seed spec's error lists left out cases that would let money move wrongly.
- Decision: appended errors `NotClaimPatient` (only the claim's own patient may approve or reject), `NotEnrolled` on `request_claim` and `withdraw`, `NotClinic` on `approve_claim` (a clinic removed after requesting is not paid), `Paused`, and `Overflow` for checked arithmetic.
- Reason: without them any patient could approve another's claim, and a clinic removed for fraud could still be paid.
- Consequences: listed in `SPEC.md`; each gets a test in M1.

## 2026-11-30: What the wallet's pause blocks

- Status: accepted
- Context: The standards require a pause that blocks new deposits but always lets users withdraw.
- Decision: pause blocks `fund`, `request_claim` and `approve_claim`; `reject_claim` and `withdraw` always work.
- Reason: during an incident (for example a compromised clinic key) no money should leave for clinics, but patients keep control of their own funds.
- Consequences: the clinic web and patient app show a paused state.

## 2026-11-30: Licence and security contact

- Status: accepted
- Context: The handoff left both to the organization owner.
- Decision: Apache-2.0; vulnerability reports through GitHub private vulnerability reporting.
- Reason: the standards' default, and no personal email is published.
- Consequences: private vulnerability reporting must be switched on in the repository's settings once it is on GitHub.

## 2026-11-28: Project and repo names

- Status: accepted
- Context: The first names proposed were already used on GitHub.
- Options: keep the original names; choose new names that are free.
- Decision: `curafund` for the organization and `curafund-contracts` for this repo.
- Reason: on 2026-11-28 no GitHub account, organization or repo used the name, and no Stellar Wave repo did.
- Consequences: re-check right before creating the organization; names can be taken at any time.
