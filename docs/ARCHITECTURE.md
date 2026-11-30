# Architecture: curafund-contracts

How this repo fits into CuraFund and how it is built inside. Update it in the same pull request as any change that adds a component, a dependency between repos, or a trust boundary.

## The project as a whole

```mermaid
flowchart LR
  subgraph phones[Patients and sponsors]
    app[curafund-patient-app<br/>Expo]
  end
  subgraph clinics[Partner clinics]
    web[curafund-clinic-web<br/>Next.js]
  end
  subgraph stellar[Stellar testnet]
    registry[registry contract]
    wallet[wallet contract]
    usdc[(USDC Stellar Asset Contract)]
  end
  contracts:::this
  contracts[curafund-contracts<br/>this repo] -. builds and deploys .-> registry & wallet
  app -- enroll, approve or reject, withdraw, SEP-7 funding link --> wallet
  web -- request_claim, read claims and events --> wallet
  wallet -- is_clinic, get_plan --> registry
  wallet -- transfer --> usdc
  classDef this stroke-width:3px
```

Both front ends talk to Stellar RPC directly through their own `lib/stellar.ts` with bindings generated from the deployed contracts; there is no CuraFund backend in v1. Wallet keys stay in the user's wallet (Freighter and others through Stellar Wallets Kit on the web).

| Repo | What it is |
| --- | --- |
| [`curafund-contracts`](https://github.com/curafund/curafund-contracts) | Soroban smart contracts (Rust) |
| [`curafund-clinic-web`](https://github.com/curafund/curafund-clinic-web) | Web front end (Next.js, TypeScript) |
| [`curafund-patient-app`](https://github.com/curafund/curafund-patient-app) | Mobile app (React Native, Expo) |

This repo: **curafund-contracts** (Soroban smart contracts (Rust)).

## Inside this repo

| Component | Path | Responsibility |
| --- | --- | --- |
| `curafund-types` | `crates/types` | TTL and upgrade constants, `Service` / `Plan` / `PendingUpgrade` types, `year_of`, `find_service`, and the `RegistryClient` trait the wallet calls |
| `registry` | `contracts/registry` | partner clinics (address and name hash) and immutable plans with their price lists |
| `wallet` | `contracts/wallet` | patient accounts and balances, sponsor funding, visit claims priced from the plan, yearly usage counters, payment to clinics |
| Size budgets | `size-budgets.json`, `scripts/check-wasm-sizes.py` | fail CI when a contract's wasm grows past its ceiling |

## Data flow

The main flow, a paid visit, as `scripts/visit-testnet.sh` runs it on testnet:

1. **Plan admin → registry:** `add_clinic(clinic, name_hash)` and `create_plan("basic", services)`, once.
2. **Patient → wallet:** `enroll(patient, "basic")`; the wallet asks the registry with `get_plan` that the plan exists and stores `Account { plan_id, balance: 0 }`.
3. **Sponsor → wallet:** `fund(sponsor, patient, amount)`; the wallet pulls `amount` of USDC from the sponsor with the asset contract's `transfer` and adds it to the patient's tracked balance.
4. **Clinic → wallet:** `request_claim(clinic, patient, "consult", receipt_hash)`; the wallet asks the registry `is_clinic(clinic)`, reads the price from the patient's plan, counts the claim toward `Usage(patient, "consult", year)` and stores it as `Pending`.
5. **Patient → wallet:** `approve_claim(patient, claim_id)`; the wallet checks the clinic is still registered and the balance covers the price, marks the claim `Paid`, subtracts the price and transfers it to the clinic, all in one transaction.

`reject_claim` replaces step 5 when the patient did not get the service: nothing is paid and the usage count drops by one. `withdraw` returns tracked balance to the patient at any time, even while paused.

## Trust boundaries

| Boundary | What crosses it | How it is checked |
| --- | --- | --- |
| User wallet to contract | signed invocation | `require_auth` on the acting address |
| Clinic to wallet | a claim for a patient | the clinic signs; the wallet asks the registry that the clinic is registered and takes the price from the patient's plan, never from the clinic |
| Wallet to registry | clinic status and plans | the wallet calls only the registry id fixed in its constructor |
| Wallet to USDC | token transfers | only the asset contract id fixed in its constructor; patient balances are tracked in storage, not read from the token balance |
| Plan admin to registry | clinics and plans | `require_auth` on the stored admin; admin changes need both old and new admin |

## State

| Where | What is stored | Who can change it |
| --- | --- | --- |
| registry instance | admin, pending upgrade | admin |
| registry persistent | `Clinic(address)` name hash, `Plan(id)` | admin (plans cannot change once created) |
| wallet instance | admin, registry id, asset id, pause flag, next claim id, pending upgrade | admin (registry and asset are fixed at construction) |
| wallet persistent | `Account(patient)`, `Claim(id)`, `Usage(patient, service, year)` | the patient, sponsors (funding) and clinics (requesting claims), through the rules in `SPEC.md` |

## External dependencies

| Dependency | Used for | What happens if it is down |
| --- | --- | --- |
| Stellar RPC (testnet) | reads, simulation, submission for the scripts and both front ends | nothing can be read or submitted; contract state is unaffected and every call can be retried once RPC is back |
| Friendbot (testnet) | funding new accounts in the deploy and visit scripts | the scripts stop at the first new account; existing identities keep working |

## Deployment

Testnet only until the mainnet milestone. `scripts/deploy-testnet.sh` deploys the test USDC asset contract, the registry and the wallet, in that order, and records every id in `deployments/testnet.json`; the front ends take their contract ids from it through their `.env` settings.
