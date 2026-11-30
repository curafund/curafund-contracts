# CuraFund: product requirements

Copied from the CuraFund project plan on 2026-11-28. When this file and the code disagree about what the product should do, this file wins and the code is the bug; when this file is wrong, change it in its own pull request first.

## Summary

Patients (or relatives abroad) prepay a health plan in USDC that covers a set number of visits and services at partner clinics. At the clinic, the patient approves a visit and the clinic is paid from the plan straight away, without the patient carrying cash and without the clinic waiting weeks for reimbursement.

## Users and the problem

- **Patient:** pays cash at each visit or skips care; relatives abroad cannot pay the clinic directly.
- **Sponsor:** a relative or employer who wants money to go to care, not elsewhere.
- **Clinic:** waits a long time for insurers and handles cash.
- **Plan admin:** registers clinics and defines plans.

## Scope

In v1: plans with a price list of covered services and per-service limits; sponsors fund a patient's plan; patient-approved visit claims paid instantly to the clinic; monthly spending report.

Not in v1: medical records of any kind, pooled risk insurance (that needs licensing), pharmacy integration.

## Privacy rule

No medical information on chain. A visit claim carries only: plan id, clinic address, service code from the plan's price list, amount, and a hash of the clinic's off-chain receipt.

## Milestones

| | Deliverable | Acceptance criteria |
| --- | --- | --- |
| M0 | Bootstrap | Three repos; CI green; SPEC.md complete. |
| M1 | Contracts | Full tests: claim paid at plan price, yearly limit, rejection, non-clinic rejected, sponsor funding, conservation of balances; testnet deploy and scripted visit flow. |
| M2 | Clinic web | Clinic creates a claim for a patient and sees it paid after patient approval (against testnet). |
| M3 | Patient app | QR, approval, balance and sponsor link on a phone. |
| M4 | Wave-ready | 20+ issues; THREAT_MODEL.md (clinic fraud, patient coercion, privacy). |

## Risks and open questions

- Health-related products face regulation; a prepaid plan that pays fixed prices is simpler than insurance, but the owner still needs local legal advice.
- Patients may be pressured into approving claims for services not received. Monthly usage reports and sponsor visibility reduce this.

## Repos

| Repo | What it is |
| --- | --- |
| [`curafund-contracts`](https://github.com/curafund/curafund-contracts) | Soroban smart contracts (Rust) |
| [`curafund-clinic-web`](https://github.com/curafund/curafund-clinic-web) | Web front end (Next.js, TypeScript) |
| [`curafund-patient-app`](https://github.com/curafund/curafund-patient-app) | Mobile app (React Native, Expo) |
