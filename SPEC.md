# curafund-contracts specification

The public surface of this repo. Change this file first, in its own commit, then the code, then the tests. Never renumber an error code or change an event's fields after a version is tagged; append instead.

The **M** column says which milestone implements each function. Everything in this file is the agreed design; anything not yet implemented is marked with its milestone.

## Privacy rule

No medical information on chain. A visit claim carries only: plan id, clinic address, service code from the plan's price list, amount, and a hash of the clinic's off-chain receipt. Clinics are registered by address and a hash of their name; the name itself stays off chain. Patients are identified only by their Stellar address.

## Build and versions

| Item | Version |
| --- | --- |
| Rust | 1.100.0, pinned in `rust-toolchain.toml` |
| soroban-sdk | 29.0.1 (workspace dependency) |
| Target | `wasm32v1-none` |
| Stellar CLI | 28.1.0 (`stellar contract build`) |

## Units

| Quantity | Type | Unit |
| --- | --- | --- |
| Token amounts and prices | `i128` | the asset's smallest unit (7 decimals for Stellar assets: 1 USDC = 10,000,000) |
| Time | `u64` | seconds since the Unix epoch, from `env.ledger().timestamp()` |
| Year | `u32` | calendar year in UTC of a ledger timestamp, for example 2026 |
| Claim id | `u64` | sequential, starting at 1 |
| Upgrade delay | `u32` | ledgers, from `env.ledger().sequence()` |

## Shared crate `curafund-types`

| Item | Value or shape | Purpose |
| --- | --- | --- |
| `DAY_IN_LEDGERS` | 17,280 | about one day at 5-second ledgers |
| `INSTANCE_THRESHOLD` / `INSTANCE_EXTEND_TO` | 30 / 90 days in ledgers | instance storage TTL |
| `PERSISTENT_THRESHOLD` / `PERSISTENT_EXTEND_TO` | 30 / 90 days in ledgers | persistent storage TTL |
| `UPGRADE_DELAY_LEDGERS` | 34,560 (about 2 days) | time lock between proposing and executing an upgrade |
| `MAX_SERVICES_PER_PLAN` | 30 | most services one plan may list |
| `Service { code: Symbol, price: i128, max_per_year: u32 }` | contract type | one line of a plan's price list |
| `Plan { id: Symbol, services: Vec<Service> }` | contract type | a plan as stored by the registry |
| `PendingUpgrade { wasm_hash: BytesN<32>, executable_at_ledger: u32 }` | contract type | stored by every contract's upgrade flow |
| `year_of(timestamp: u64) -> u32` | UTC calendar year of a Unix timestamp | yearly service limits |
| `find_service(plan: &Plan, code: &Symbol) -> Option<Service>` | the plan's line for `code` | claim pricing |
| `RegistryInterface` / `RegistryClient` | `is_clinic(clinic) -> bool`, `get_plan(plan_id) -> Option<Plan>` | the calls the wallet makes on the registry |

## Functions every contract has

| Function | Auth | Errors | Event | M |
| --- | --- | --- | --- | --- |
| `admin() -> Address` | view | | | M0 |
| `transfer_admin(new_admin)` | current admin and `new_admin` | | `admin_transferred {new_admin}` | M1 |
| `propose_upgrade(wasm_hash: BytesN<32>)` | admin | | `upgrade_proposed {wasm_hash} executable_at_ledger` | M1 |
| `execute_upgrade()` | admin | `UpgradeNotProposed`, `UpgradeDelayNotElapsed` | `upgrade_executed {wasm_hash}` | M1 |
| `cancel_upgrade()` | admin | `UpgradeNotProposed` | `upgrade_cancelled {wasm_hash}` | M1 |
| `pending_upgrade() -> Option<PendingUpgrade>` | view | | | M1 |

`execute_upgrade` installs the wasm with `env.deployer().update_current_contract(ContractExecutable::Wasm(hash))` once `env.ledger().sequence() >= executable_at_ledger`. A new proposal replaces a pending one and restarts the delay.

## `registry` contract: clinics and plans

The plan admin registers partner clinics and defines plans. Plans cannot be changed after creation in v1, so a claim's price is always the price the patient enrolled under.

### Storage

| Key | Storage | Value |
| --- | --- | --- |
| `Admin` | instance | `Address` |
| `PendingUpgrade` | instance | `PendingUpgrade` |
| `Clinic(Address)` | persistent | `BytesN<32>`, hash of the clinic's name (present means registered) |
| `Plan(Symbol)` | persistent | `Plan` |

### Functions

| Function | Auth | Errors | Event | M |
| --- | --- | --- | --- | --- |
| `__constructor(admin)` | none | | | M0 |
| `add_clinic(clinic, name_hash: BytesN<32>)` | admin | `ClinicExists` | `clinic_added {clinic} name_hash` | M1 |
| `remove_clinic(clinic)` | admin | `ClinicNotFound` | `clinic_removed {clinic}` | M1 |
| `create_plan(plan_id: Symbol, services: Vec<Service>)` | admin | `PlanExists`, `InvalidPlan` | `plan_created {plan_id} service_count` | M1 |
| `is_clinic(clinic) -> bool` | view | | | M1 |
| `clinic_name_hash(clinic) -> Option<BytesN<32>>` | view | | | M1 |
| `get_plan(plan_id) -> Option<Plan>` | view | | | M1 |

`InvalidPlan` covers: no services, more than `MAX_SERVICES_PER_PLAN` services, two services with the same code, a price of 0 or less, or a `max_per_year` of 0.

### Errors (`RegistryError`)

| Code | Name | Cause | Remedy |
| --- | --- | --- | --- |
| 1 | `ClinicExists` | the clinic is already registered | nothing to do, or remove it first |
| 2 | `ClinicNotFound` | the clinic is not registered | check the address |
| 3 | `PlanExists` | a plan with this id exists | choose another id |
| 4 | `InvalidPlan` | the price list breaks a rule above | fix the price list |
| 5 | `UpgradeNotProposed` | no upgrade is pending | propose one first |
| 6 | `UpgradeDelayNotElapsed` | the time lock has not passed | wait until `executable_at_ledger` |

### Events

| Event | Topics | Data |
| --- | --- | --- |
| `clinic_added` | `clinic: Address` | `name_hash: BytesN<32>` |
| `clinic_removed` | `clinic: Address` | |
| `plan_created` | `plan_id: Symbol` | `service_count: u32` |
| `admin_transferred` | `new_admin: Address` | |
| `upgrade_proposed` | `wasm_hash: BytesN<32>` | `executable_at_ledger: u32` |
| `upgrade_executed` | `wasm_hash: BytesN<32>` | |
| `upgrade_cancelled` | `wasm_hash: BytesN<32>` | |

## `wallet` contract: patient balances and visit claims

Holds every enrolled patient's plan balance in the plan asset (USDC). Sponsors fund a patient; a registered clinic requests a claim for a service on the patient's plan; the patient approves it and the clinic is paid from the balance at once, or rejects it.

### Storage

| Key | Storage | Value |
| --- | --- | --- |
| `Admin` | instance | `Address` |
| `Registry` | instance | `Address`, the registry contract |
| `Asset` | instance | `Address`, the Stellar Asset Contract of the plan asset (USDC) |
| `Paused` | instance | `bool` |
| `NextClaimId` | instance | `u64`, the id the next claim gets (starts at 1) |
| `PendingUpgrade` | instance | `PendingUpgrade` |
| `Account(Address)` | persistent | `Account` for an enrolled patient |
| `Claim(u64)` | persistent | `Claim` |
| `Usage(Address, Symbol, u32)` | persistent | `u32`, claims for (patient, service, year) that are pending or paid |

```
Account { plan_id: Symbol, balance: i128 }
Claim {
  id: u64, patient: Address, clinic: Address, plan_id: Symbol,
  service: Symbol, amount: i128, receipt_hash: BytesN<32>,
  year: u32, requested_at: u64, status: ClaimStatus,
}
ClaimStatus = Pending | Paid | Rejected
```

### Functions

| Function | Auth | Errors | Event | M |
| --- | --- | --- | --- | --- |
| `__constructor(admin, registry: Address, asset: Address)` | none | | | M0 |
| `registry() -> Address`, `asset() -> Address` | view | | | M0 |
| `enroll(patient, plan_id)` | patient | `PlanNotFound`, `AlreadyEnrolled` | `enrolled {patient} plan_id` | M1 |
| `fund(sponsor, patient, amount)` | sponsor | `Paused`, `InvalidAmount`, `NotEnrolled`, `Overflow` | `funded {patient, sponsor} amount` | M1 |
| `request_claim(clinic, patient, service: Symbol, receipt_hash: BytesN<32>) -> u64` | clinic | `Paused`, `NotClinic`, `NotEnrolled`, `ServiceNotCovered`, `YearlyLimitReached`, `Overflow` | `claim_requested {claim_id, patient, clinic} service, amount` | M1 |
| `approve_claim(patient, claim_id)` | patient | `Paused`, `ClaimNotFound`, `NotClaimPatient`, `NotPending`, `NotClinic`, `InsufficientBalance` | `claim_paid {claim_id, clinic} amount` | M1 |
| `reject_claim(patient, claim_id)` | patient | `ClaimNotFound`, `NotClaimPatient`, `NotPending` | `claim_rejected {claim_id}` | M1 |
| `withdraw(patient, amount)` | patient | `InvalidAmount`, `NotEnrolled`, `InsufficientBalance` | `withdrawn {patient} amount` | M1 |
| `pause()` / `unpause()` | admin | | `paused` / `unpaused` | M1 |
| `balance(patient) -> i128` | view (0 when not enrolled) | | | M1 |
| `usage(patient, service, year) -> u32` | view | | | M1 |
| `account(patient) -> Option<Account>` | view | | | M1 |
| `claim(claim_id) -> Option<Claim>` | view | | | M1 |
| `is_paused() -> bool` | view | | | M1 |

Rules:

- **The price comes from the plan.** A claim's `amount` is the price of `service` in the patient's plan, read from the registry when the claim is requested. A clinic never chooses an amount.
- **Yearly limits.** `year` is `year_of(env.ledger().timestamp())` when the claim is requested. `request_claim` fails with `YearlyLimitReached` when `Usage(patient, service, year)` already equals the service's `max_per_year`; otherwise it adds 1. Pending claims count, so a clinic cannot queue more claims than the plan allows. `reject_claim` subtracts 1 from the claim's own year.
- **Approval pays at once.** `approve_claim` checks the claim's clinic is still registered (`NotClinic` otherwise), subtracts `amount` from the patient's balance (`InsufficientBalance` if it is short), marks the claim `Paid` and transfers `amount` of the asset from the wallet to the clinic in the same transaction.
- **Funds are tracked per patient.** `fund` transfers `amount` from the sponsor to the wallet contract and adds it to the patient's balance; `withdraw` subtracts from the balance and transfers to the patient. The token balance the contract holds is never read for accounting, so tokens sent directly to it change no patient's balance.
- **Pause.** A paused wallet refuses `fund`, `request_claim` and `approve_claim`. `reject_claim` and `withdraw` always work, so a patient can always decline a claim and take their money back.
- `InvalidAmount` means an amount of 0 or less. `Overflow` is raised by any checked arithmetic that would overflow.

### Errors (`WalletError`)

| Code | Name | Cause | Remedy |
| --- | --- | --- | --- |
| 1 | `PlanNotFound` | the registry has no plan with this id | check the plan id |
| 2 | `AlreadyEnrolled` | the patient already has an account | nothing to do |
| 3 | `NotEnrolled` | the patient has no account | enroll first |
| 4 | `InvalidAmount` | the amount is 0 or less | send a positive amount |
| 5 | `NotClinic` | the address is not a registered clinic | the admin registers the clinic |
| 6 | `ServiceNotCovered` | the patient's plan does not list the service | use a service code from the plan |
| 7 | `YearlyLimitReached` | the patient used the service `max_per_year` times this year | wait for next year or reject a pending claim |
| 8 | `ClaimNotFound` | no claim has this id | check the id |
| 9 | `NotPending` | the claim was already paid or rejected | nothing to do |
| 10 | `InsufficientBalance` | the balance is below the amount | fund the plan |
| 11 | `NotClaimPatient` | the caller is not the claim's patient | only the patient decides on their claim |
| 12 | `Paused` | the admin paused the wallet | wait until it is unpaused |
| 13 | `Overflow` | arithmetic would overflow | use a smaller amount |
| 14 | `UpgradeNotProposed` | no upgrade is pending | propose one first |
| 15 | `UpgradeDelayNotElapsed` | the time lock has not passed | wait until `executable_at_ledger` |

### Events

| Event | Topics | Data |
| --- | --- | --- |
| `enrolled` | `patient: Address` | `plan_id: Symbol` |
| `funded` | `patient: Address`, `sponsor: Address` | `amount: i128` |
| `claim_requested` | `claim_id: u64`, `patient: Address`, `clinic: Address` | `service: Symbol`, `amount: i128` |
| `claim_paid` | `claim_id: u64`, `clinic: Address` | `amount: i128` |
| `claim_rejected` | `claim_id: u64` | |
| `withdrawn` | `patient: Address` | `amount: i128` |
| `paused` | `admin: Address` | |
| `unpaused` | `admin: Address` | |
| `admin_transferred` | `new_admin: Address` | |
| `upgrade_proposed` | `wasm_hash: BytesN<32>` | `executable_at_ledger: u32` |
| `upgrade_executed` | `wasm_hash: BytesN<32>` | |
| `upgrade_cancelled` | `wasm_hash: BytesN<32>` | |

The monthly spending report is built off chain from `funded`, `claim_paid` and `withdrawn` events; it needs no contract function.

## Deployment order

1. `registry` with the admin.
2. `wallet` with the admin, the registry id and the USDC Stellar Asset Contract id.

`scripts/deploy-testnet.sh` (M1) does both and writes the ids to `deployments/testnet.json`.
