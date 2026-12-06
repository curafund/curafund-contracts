# Decisions

Architecture and product decisions for this repo, newest first. Add an entry whenever a choice is made that the PRD, SPEC or standards do not already settle. Never edit an old entry; if a decision changes, add a new entry that supersedes it.

## 2026-12-01: Rotating patient addresses waits until after mainnet (T11)

- Status: accepted (deferred)
- Context: A patient's address is shown in a QR code at the front desk and never changes, so anyone who links it to a person can follow their claims (`docs/THREAT_MODEL.md`, T11).
- Options: rotate addresses now, moving the plan account and its usage counters to a new address; defer until the mainnet design is known.
- Decision: defer. No issue is opened now; revisit at the mainnet milestone together with key recovery and opaque service codes (T10).
- Reason: rotation touches the wallet's account storage, yearly usage and every pending claim, and its design depends on how key recovery works on mainnet. Opaque service codes (contracts#11) already remove the most sensitive part of what an address reveals.
- Consequences: T11 stays open in the threat model as deferred, not forgotten.

## 2026-12-01: An admin-set monthly cap on `withdraw` (T8)

- Status: accepted, supersedes the open question on `withdraw` kept since M1
- Context: `withdraw` lets a patient take the whole balance out at once, so a relative can force the sponsor's money out of the plan (`docs/THREAT_MODEL.md`, T8). The PRD says sponsors want their money to go to care; the standards say users must always be able to reach their money.
- Options: keep `withdraw` unlimited; remove it; let each sponsor decide per deposit; an admin-set cap per patient per month.
- Decision: the admin sets one cap, `set_withdraw_limit(amount)`, the most a patient can withdraw in a 30-day period. Without a cap set, `withdraw` is unlimited as today. The cap applies while paused too, so withdrawing up to the cap always works.
- Reason: patients keep access to their money for emergencies, and a forced withdrawal can take only one month's cap. Per-sponsor rules need deposits to be tracked by sponsor, which the wallet does not do.
- Consequences: [contracts#14](https://github.com/curafund/curafund-contracts/issues/14) adds the cap and a view of what is left; [patient-app#12](https://github.com/curafund/curafund-patient-app/issues/12) shows it on the withdraw screen. The testnet deploy script sets a cap once both are merged.

## 2026-12-01: The patient app's web build stays a developer preview (T7)

- Status: accepted
- Context: The web build keeps the patient's secret key in the browser's `localStorage`, with no fingerprint or PIN (`docs/THREAT_MODEL.md`, T7).
- Options: remove the web build; keep it for developers with a visible warning.
- Decision: keep it as a testnet developer preview. Every screen shows a warning that it is not for patients, and it is never linked from anything a patient sees.
- Reason: contributors test screens in a browser without a phone, which is how M3 was verified; patients only ever get the phone app.
- Consequences: [patient-app#13](https://github.com/curafund/curafund-patient-app/issues/13) adds the warning. A mainnet build must not include the web target.

## 2026-12-01: Sponsors get spending reports, not hard limits, against collusion (T5)

- Status: accepted
- Context: A clinic and a patient who work together can turn sponsor money into cash, up to the plan's yearly limits (`docs/THREAT_MODEL.md`, T5).
- Options: on-chain limits per clinic and patient pair; a spending report sponsors can read; nothing.
- Decision: a read-only spending report per patient, built from the wallet's public events, showing each claim's clinic, service, amount and status. No new on-chain limits for now.
- Reason: the yearly limits already cap what a pair can take, and extra limits would also block honest repeat visits to the patient's own clinic. A report lets sponsors notice unusual patterns and stop funding.
- Consequences: [clinic-web#12](https://github.com/curafund/curafund-clinic-web/issues/12) adds the report page. Revisit on-chain limits if testnet or pilot data shows abuse.

## 2026-12-01: The first Wave backlog comes from the threat model

- Status: accepted
- Context: M4 asks for 20 or more issues; Drips' guide for maintainers warns against filler issues created "just to have issues".
- Decision: 25 issues across the three repos, each fixing an open item of `docs/THREAT_MODEL.md`, a starter issue from `docs/PROJECT_PLAN.md`, or a limit recorded in a decision. 10 Trivial, 11 Medium, 4 High. Four threats have no issue because they need the owner's decision first: limits on clinic and patient collusion (T5), the web preview's key storage (T7), the `withdraw` policy (T8) and rotating patient addresses (T11).
- Consequences: those four stay in `HANDOFF.md`'s open questions until decided; each decision can then become an issue.

## 2026-11-30: Testnet uses a test USDC issued by the deploy script

- Status: accepted for testnet; mainnet uses Circle's USDC
- Context: the wallet needs a Stellar asset to hold. Circle's testnet USDC comes from a web faucet that a script cannot call, so a scripted deployment and visit could not fund a sponsor.
- Options: Circle's testnet USDC with manual faucet steps; a test asset named USDC issued by a script-created account.
- Decision: `scripts/deploy-testnet.sh` creates the identity `curafund-usdc-issuer`, issues `USDC` from it and deploys its Stellar Asset Contract; `USDC_ASSET=CODE:ISSUER` switches to any other asset.
- Reason: the whole visit flow, including minting the sponsor's money, runs unattended.
- Consequences: testnet "USDC" has no value and is not Circle's; the README says so. The visit script mints with the issuer identity, so it only works with the default asset.

## 2026-11-30: The scripted visit uses a new patient on every run

- Status: accepted
- Context: a patient may use a consultation only 6 times a year, so a fixed patient would make the visit script fail from its seventh run.
- Decision: each run of `scripts/visit-testnet.sh` creates and funds a new patient identity; the clinic, sponsor and plan are created once and reused.
- Reason: the script stays repeatable without weakening the limit or adding a test-only reset.
- Consequences: one funded testnet identity per run accumulates in the Stellar CLI config; `stellar keys rm` removes old ones.

## 2026-11-30: Events are checked inside each function's tests, without snapshot files

- Status: accepted
- Context: the commit standard lists event snapshots as a batch; soroban-sdk writes `test_snapshots/` JSON files, which this repo ignores in git.
- Decision: every event is asserted field by field with `to_xdr` in the test of the function that emits it.
- Reason: the assertion names the exact event struct, so a changed field fails a test with a readable message, and no generated files need reviewing.
- Consequences: a new event needs its own assertion in the emitting function's test.

## 2026-11-30: Wallet tests run against the real registry; Windows links them without exporting every symbol

- Status: accepted
- Context: wallet tests need clinics and plans. A mock registry could drift from the real one. Adding `curafund-registry` as a dev-dependency makes the host build link the registry's cdylib with the Soroban test utilities, and on Windows GNU that DLL passes the 65,535-export limit (`export ordinal too large`).
- Options: a mock registry in the wallet tests; import the built registry wasm (clippy runs before the wasm build in CI); the real crate plus a linker flag on Windows.
- Decision: the real registry crate as a dev-dependency, and `.cargo/config.toml` passes `-Wl,--exclude-all-symbols` for the `x86_64-pc-windows-gnu` target only.
- Reason: tests exercise the actual cross-contract calls; nothing loads that DLL, so not exporting its symbols changes nothing; Linux CI never reads the section.
- Consequences: switching the RUSTFLAGS on an existing `target/` rebuilds every host crate once.

## 2026-11-30: Size budgets grow with each function, measured plus about 20%

- Status: accepted
- Context: the M0 budgets fitted the empty skeletons, and M1 adds every function; the wallet grew from 1414 to 16999 bytes, much of it decoding plans received from the registry.
- Decision: the commit that adds a function raises the budget to its measured size plus about 20% when it no longer fits, and says so in the commit message.
- Reason: every commit passes the size check, and the history shows which function cost how much.
- Consequences: M1 ends at registry 9900 (8233 measured) and wallet 20400 (16999 measured). A future change that needs more room raises the budget in its own pull request with the reason.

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
