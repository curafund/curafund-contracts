# curafund-contracts specification

The public surface of this repo. Change this file first, in its own commit, then the code, then the tests. Never renumber an error code or change an event's fields after a version is tagged.

Seeded from the CuraFund project plan on 2026-11-28. Milestone M0 expands it with the exact types, storage keys and error codes; later milestones keep it in step with the code.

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
