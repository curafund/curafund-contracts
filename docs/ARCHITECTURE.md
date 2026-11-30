# Architecture: curafund-contracts

How this repo fits into CuraFund and how it is built inside. Update it in the same pull request as any change that adds a component, a dependency between repos, or a trust boundary.

## The project as a whole

_No project diagram yet: add one at M0 showing every repo below and how they talk to each other and to Stellar._

| Repo | What it is |
| --- | --- |
| [`curafund-contracts`](https://github.com/curafund/curafund-contracts) | Soroban smart contracts (Rust) |
| [`curafund-clinic-web`](https://github.com/curafund/curafund-clinic-web) | Web front end (Next.js, TypeScript) |
| [`curafund-patient-app`](https://github.com/curafund/curafund-patient-app) | Mobile app (React Native, Expo) |

This repo: **curafund-contracts** (Soroban smart contracts (Rust)).

## Inside this repo

Filled in at M0 from `SPEC.md`: one row per module or contract, with its path and responsibility.

| Component | Path | Responsibility |
| --- | --- | --- |

## Data flow

Filled in at M1: step by step for the main flow, naming which component does each step.

## Trust boundaries

| Boundary | What crosses it | How it is checked |
| --- | --- | --- |
| User wallet to contract | signed invocation | `require_auth` on the acting address |

## State

| Where | What is stored | Who can change it |
| --- | --- | --- |

## External dependencies

| Dependency | Used for | What happens if it is down |
| --- | --- | --- |
| Stellar RPC (testnet) | reads, simulation, submission | to be filled in at M1 |

## Deployment

Testnet only until the mainnet milestone. Contract ids are recorded in `deployments/testnet.json` in the contracts repo.
