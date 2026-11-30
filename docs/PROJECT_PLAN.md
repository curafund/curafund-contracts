# 04. Clinic payments and health plans

Working name: **CuraFund**. Repos: `curafund-contracts`, `curafund-clinic-web`, `curafund-patient-app`.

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

## Contracts (`curafund-contracts`)

### `registry`

| Function | Auth | Errors | Event |
| --- | --- | --- | --- |
| `add_clinic(clinic, name_hash: BytesN<32>)` / `remove_clinic(clinic)` | admin | `ClinicExists`, `ClinicNotFound` | `clinic_added {clinic}` / `clinic_removed {clinic}` |
| `create_plan(plan_id: Symbol, services: Vec<Service>)` | admin | `PlanExists`, `InvalidPlan` | `plan_created {plan_id}` |
| `is_clinic(clinic) -> bool`, `get_plan(plan_id)` | view | | |

`Service { code: Symbol, price: i128, max_per_year: u32 }`, at most 30 services per plan.

### `wallet` (one record per patient)

| Function | Auth | Errors | Event |
| --- | --- | --- | --- |
| `enroll(patient, plan_id)` | patient | `PlanNotFound`, `AlreadyEnrolled` | `enrolled {patient} plan_id` |
| `fund(sponsor, patient, amount)` | sponsor | `NotEnrolled`, `InvalidAmount` | `funded {patient, sponsor} amount` |
| `request_claim(clinic, patient, service: Symbol, receipt_hash) -> claim_id` | clinic | `NotClinic`, `ServiceNotCovered`, `YearlyLimitReached` | `claim_requested {claim_id, patient, clinic} service, amount` |
| `approve_claim(patient, claim_id)` | patient | `ClaimNotFound`, `NotPending`, `InsufficientBalance` | `claim_paid {claim_id, clinic} amount` |
| `reject_claim(patient, claim_id)` | patient | `ClaimNotFound`, `NotPending` | `claim_rejected {claim_id}` |
| `withdraw(patient, amount)` | patient | `InsufficientBalance` | `withdrawn {patient} amount` |
| `balance(patient)`, `usage(patient, service, year)` | view | | |

The amount of a claim is the plan's price for that service, never a clinic-chosen number.

## Front ends

- **`curafund-clinic-web`** (Next.js): clinic sign-in with its wallet; new visit (scan the patient's QR code, choose services); claims list with status; daily settlement report.
- **`curafund-patient-app`** (Expo): show my QR code; approve or reject a pending claim with a clear summary; balance and usage per service; share a funding link with sponsors (SEP-7).

## Milestones

| | Deliverable | Acceptance criteria |
| --- | --- | --- |
| M0 | Bootstrap | Three repos; CI green; SPEC.md complete. |
| M1 | Contracts | Full tests: claim paid at plan price, yearly limit, rejection, non-clinic rejected, sponsor funding, conservation of balances; testnet deploy and scripted visit flow. |
| M2 | Clinic web | Clinic creates a claim for a patient and sees it paid after patient approval (against testnet). |
| M3 | Patient app | QR, approval, balance and sponsor link on a phone. |
| M4 | Wave-ready | 20+ issues; THREAT_MODEL.md (clinic fraud, patient coercion, privacy). |

## Starter issues (after M1)

1. `wallet`: claims expire if not approved within 72 hours (150).
2. `registry`: update a plan's prices only for future claims (200).
3. `wallet`: `pending_claims(patient)` bounded view (100).
4. Clinic web: CSV export of the daily settlement (100).
5. Patient app: biometric confirmation before approving a claim (150).
6. Patient app: Hausa and Amharic translations (150).
7. Docs: plain-language page for clinics on how settlement works (100).

## Risks and open questions

- Health-related products face regulation; a prepaid plan that pays fixed prices is simpler than insurance, but the owner still needs local legal advice.
- Patients may be pressured into approving claims for services not received. Monthly usage reports and sponsor visibility reduce this.
