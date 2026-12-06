# curafund-contracts

Part of **CuraFund**. Soroban smart contracts (Rust).

Patients (or relatives abroad) prepay a health plan in USDC that covers a set number of visits and services at partner clinics. At the clinic, the patient approves a visit and the clinic is paid from the plan straight away, without the patient carrying cash and without the clinic waiting weeks for reimbursement.

| Contract | Path | What it does |
| --- | --- | --- |
| `registry` | [`contracts/registry`](contracts/registry) | The plan admin registers partner clinics and defines plans with a price list and yearly limits per service. |
| `wallet` | [`contracts/wallet`](contracts/wallet) | Holds each patient's plan balance, takes sponsor funding, and pays a clinic at the plan's price when the patient approves its claim. |
| `curafund-types` | [`crates/types`](crates/types) | Shared constants, plan types, the UTC year helper and the registry client used by the wallet. |

```mermaid
flowchart LR
  sponsor([Sponsor]) -- fund --> wallet
  clinic([Clinic]) -- request_claim --> wallet
  patient([Patient]) -- enroll / approve / reject / withdraw --> wallet
  admin([Plan admin]) -- add_clinic / create_plan --> registry
  wallet -- is_clinic / get_plan --> registry
  wallet -- transfer --> usdc[(USDC asset contract)]
```

No medical information goes on chain: a claim holds only the plan id, clinic address, service code, amount and a hash of the clinic's off-chain receipt.

## Status

Milestone **M1 (contracts) done**: every function in [`SPEC.md`](SPEC.md) is built and tested, and both contracts run on testnet.

- `registry`: partner clinics, plans with validated price lists, admin transfer and time-locked upgrades.
- `wallet`: enrollment, sponsor funding, claims priced from the plan with yearly limits, patient approval that pays the clinic at once, rejection, withdrawal, pause, admin transfer and upgrades.
- 93 tests: a success test and a test per error for every function, auth tests, an event check for every event, and a full year of care that proves balances are conserved.
- A scripted visit on testnet, from sponsor funding to clinic payment ([`scripts/visit-testnet.sh`](scripts/visit-testnet.sh)).

See [`HANDOFF.md`](HANDOFF.md) for the next step.

Unaudited, testnet only. Do not use with real funds.

## Quick start

You need [Rust](https://rustup.rs) (rustup installs the pinned 1.100.0 toolchain from `rust-toolchain.toml`), the [Stellar CLI](https://developers.stellar.org/docs/tools/cli) 28.1.0, and Python 3 for the size check.

```bash
git clone https://github.com/curafund/curafund-contracts.git
cd curafund-contracts
cargo fmt --all --check
cargo clippy --all-targets -- -D warnings
cargo test
stellar contract build
python3 scripts/check-wasm-sizes.py
```

The wasm files land in `target/wasm32v1-none/release/`.

## Testnet

The current deployment is recorded in [`deployments/testnet.json`](deployments/testnet.json):

| Contract | Id |
| --- | --- |
| `registry` | `CDU72STMK5OHMBL7F6QWZDSF2SAGBLYPKUOWKVPZIGPIKF5JBDZRV4J2` |
| `wallet` | `CB24MO77HLJ7CSOJ22BCDFU2HTKCEEUO7JPEIP6TZGEEIYIZGXC74IZ6` |
| test USDC asset contract | `CCTAPOYOADE43K7GLTMJK27AOCMU5PUK6VWAISI5MGH26ZWNICLJKA3R` |

The plan asset on testnet is a test "USDC" issued by the deploy script's own issuer account, not Circle's testnet USDC; it has no value.

To deploy your own copy and run a visit against it (both scripts need the Stellar CLI, Python 3 and internet access; keys are created in the Stellar CLI's config directory and never in this repo):

```bash
scripts/deploy-testnet.sh   # creates and funds the admin, deploys, writes deployments/testnet.json
scripts/visit-testnet.sh    # sponsor funds a new patient, clinic claims, patient approves, clinic is paid
```

**Windows without Visual Studio build tools:** use the GNU toolchain of the same version before running the commands above:

```bash
rustup toolchain install 1.100.0-x86_64-pc-windows-gnu --target wasm32v1-none --component rustfmt clippy
export RUSTUP_TOOLCHAIN=1.100.0-x86_64-pc-windows-gnu   # PowerShell: $env:RUSTUP_TOOLCHAIN = "..."
```

## Documents

| Document | What it holds |
| --- | --- |
| [`SPEC.md`](SPEC.md) | Every type, function, auth rule, error and event |
| [`docs/THREAT_MODEL.md`](docs/THREAT_MODEL.md) | Threats to funds, patients and privacy, what stops each one, and what is still open |
| [`docs/PRD.md`](docs/PRD.md) | What the product must do and for whom |
| [`docs/PROJECT_PLAN.md`](docs/PROJECT_PLAN.md) | The full project plan: every repo, milestones, starter issues |
| [`docs/ARCHITECTURE.md`](docs/ARCHITECTURE.md) | How this repo fits into CuraFund |
| [`docs/DECISIONS.md`](docs/DECISIONS.md) | Dated decisions |
| [`docs/standards/`](docs/standards/) | Engineering standards shared by every CuraFund repo |
| [`CONTRIBUTING.md`](CONTRIBUTING.md) | How to pick an issue and open a pull request |
| [`AGENTS.md`](AGENTS.md) | Rules for anyone, human or agent, changing this repo |

## Other CuraFund repos

- [`curafund-clinic-web`](https://github.com/curafund/curafund-clinic-web) (web front end for clinics, Next.js)
- [`curafund-patient-app`](https://github.com/curafund/curafund-patient-app) (mobile app for patients, Expo)

## Licence

[Apache-2.0](LICENSE).
