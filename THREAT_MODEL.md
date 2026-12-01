# Threat model

What can go wrong in CuraFund, who would do it, what stops it today, and what is still open. It covers the `registry` and `wallet` contracts in this repo, the clinic web app (`curafund-clinic-web`) and the patient app (`curafund-patient-app`), as built at M3 on testnet.

Last reviewed: 2026-12-01. Status: unaudited, testnet only. Review this file at every milestone and before any external audit; the mainnet milestone needs an external review.

Each open item ends with an id (T1, T2…) that the GitHub issue fixing it refers to. Decisions on the items that needed the owner are in `docs/DECISIONS.md`.

## What we protect

| Asset | Why it matters |
| --- | --- |
| Plan balances in the wallet contract | sponsors' money, meant for the patient's care |
| The patient's key | approves payments and withdrawals from the plan |
| The clinic's key | requests claims and receives payments |
| The admin key | registers clinics, creates plans, pauses, upgrades both contracts |
| Patients' privacy | who visits which clinic for what is health information |
| Yearly service limits | the plan's promise of a number of uses per year |

## Who might attack

- **A dishonest clinic**, or one person at a clinic's front desk.
- **Someone close to the patient**: a relative, employer or clinic worker who pressures them.
- **An outsider** watching the public ledger, phishing, or holding a stolen phone.
- **A compromised admin key** or a malicious upgrade.
- **The infrastructure**: a lying or failing RPC node, a compromised npm or crates dependency.

## Trust assumptions

- The Stellar network and Soroban host enforce signatures (`require_auth`) and run contracts as written.
- The registry admin vets clinics before `add_clinic`; the contracts cannot know whether a clinic is real.
- Prices are set by the admin in `create_plan` and cannot be changed by clinics or patients.
- The patient reads the review screen before approving.

## Clinic fraud

| Threat | What stops it today | Open |
| --- | --- | --- |
| Charging more than the plan price | `request_claim` takes the amount from the plan (`find_service`); there is no amount field anywhere | |
| Claiming for a service not on the plan | `ServiceNotCovered` | |
| Claiming for a visit that did not happen | the patient must approve each claim with their own key | relies on the patient refusing; see coercion below |
| Flooding a patient with pending claims so other clinics hit the yearly limit | pending claims count toward `usage`, so a clinic can fill a service's limit until the patient declines; declining always works, even when paused | claims never expire, and the patient app shows them one by one (T1) |
| Reusing the same receipt for several claims | nothing: `receipt_hash` is stored but not checked for reuse | a receipt hash used by a pending or paid claim should be refused (T2) |
| A clinic removed from the registry keeps asking | `request_claim` and `approve_claim` check `is_clinic`, so its pending claims can no longer be paid | the patient app does not say a waiting claim's clinic was removed (T3) |
| A stolen clinic key | claims still need the patient's approval; payments go to the clinic's own address | no way for a clinic to rotate its key without the admin removing and re-adding it (T4) |
| A clinic and a patient colluding to turn sponsor money into cash | both must sign, and the claim is at the plan price for a listed service | the same pair can do it up to the yearly limits; sponsors see it only by reading events (T5) |

## Patient coercion

| Threat | What stops it today | Open |
| --- | --- | --- |
| Pressure at the desk to approve a claim | "Approve and pay" names the amount, "Decline" is the same size, nothing approves from a notification, the review shows the balance after | no cooling-off period or second confirmation for large amounts (T6) |
| Someone taking the phone and approving | reading the key needs the phone's fingerprint, face or PIN on every signature | the web preview keeps the key in browser storage; it must never be offered to patients (T7) |
| A relative forcing a withdrawal of sponsor money | the withdrawal needs the patient's key | any balance can be withdrawn at once; a monthly cap is decided but not built (T8) |
| A sponsor link sent by someone pretending to be the patient | the sponsor's wallet shows the contract call before signing | the link does not show which patient it funds in human terms, and sponsors cannot check the wallet contract id easily (T9) |

## Privacy

| Threat | What stops it today | Open |
| --- | --- | --- |
| Names, phone numbers or diagnoses on chain | none are stored: patients and clinics are addresses, receipts are hashes, clinic names are hashes | |
| Learning what care a patient receives | nothing: the service code (for example `antenatal` or `malaria_test`) is public in `claim_requested` events and `Claim` storage, so anyone who links an address to a person sees their services | opaque service codes in plans, with names kept off chain (T10) |
| Linking a patient's address to a person | addresses are random and carry no name | the address is shown in a QR code at the front desk and stays the same forever (T11) |
| Guessing a clinic's name from its name hash | the hash is SHA-256 of the name | short, well-known clinic names can be found by hashing a list of names; a salt is needed (T12) |
| Reading a receipt from its hash | SHA-256 of the whole receipt file | small text receipts could be brute-forced if their format is known; clinics should hash files that include a random reference |

## Admin and upgrades

| Threat | What stops it today | Open |
| --- | --- | --- |
| A stolen admin key registers a fake clinic | the fake clinic still needs patients to approve its claims | one key controls everything; no multisig (T13) |
| A malicious upgrade drains the wallet | upgrades wait `UPGRADE_DELAY_LEDGERS` (about 2 days) after `propose_upgrade`, and `withdraw` works while paused | nobody is told about a pending upgrade; the apps do not show it (T14) |
| Pausing to hold funds hostage | `reject_claim` and `withdraw` keep working while paused | |
| Changing prices after patients joined | plans cannot be changed in v1 | a price update must only apply to future claims (planned contracts issue) |

## Infrastructure and apps

| Threat | What stops it today | Open |
| --- | --- | --- |
| An RPC node lying about balances or claims | transactions are simulated and then checked by the network; a lie cannot move money | the apps trust read results for display |
| An RPC node not answering | every event-scan and patient-app request gives up after 30 seconds | contract reads through the generated clients have no limit yet (T15) |
| Script injection in the clinic web app | a nonce-based Content-Security-Policy, no inline scripts, connections only to the app and the RPC | |
| A compromised dependency | exact versions, `npm audit` and `cargo audit` in CI, gitleaks, actions pinned to commit SHAs | no automated dependency update review |
| Old event history disappearing | the apps say they show the last 7 days | an indexer for history older than the RPC keeps |

## Where each open item is tracked

| Id | Threat | Tracked in |
| --- | --- | --- |
| T1 | Pending claims never expire | [contracts#4](https://github.com/curafund/curafund-contracts/issues/4), and [contracts#5](https://github.com/curafund/curafund-contracts/issues/5) for listing them |
| T2 | Receipt reuse | [contracts#3](https://github.com/curafund/curafund-contracts/issues/3) |
| T3 | Removed clinic's waiting claims | [patient-app#3](https://github.com/curafund/curafund-patient-app/issues/3) |
| T4 | Clinic key rotation | [contracts#7](https://github.com/curafund/curafund-contracts/issues/7) |
| T5 | Clinic and patient colluding | decided 2026-12-01: a spending report for sponsors, no new limits; [clinic-web#12](https://github.com/curafund/curafund-clinic-web/issues/12) |
| T6 | Pressure at the desk | [patient-app#10](https://github.com/curafund/curafund-patient-app/issues/10) |
| T7 | Web preview holds the key in browser storage | decided 2026-12-01: kept as a developer preview with a warning on every screen; [patient-app#13](https://github.com/curafund/curafund-patient-app/issues/13) |
| T8 | Withdrawing sponsor money | decided 2026-12-01: an admin-set monthly cap; [contracts#14](https://github.com/curafund/curafund-contracts/issues/14), [patient-app#12](https://github.com/curafund/curafund-patient-app/issues/12) |
| T9 | Forged sponsor links | [patient-app#8](https://github.com/curafund/curafund-patient-app/issues/8) |
| T10 | Service codes reveal care | [contracts#11](https://github.com/curafund/curafund-contracts/issues/11) |
| T11 | One permanent address per patient | deferred 2026-12-01 to the mainnet milestone, with key recovery; no issue yet |
| T12 | Guessable clinic name hashes | [contracts#12](https://github.com/curafund/curafund-contracts/issues/12) |
| T13 | Single admin key | [contracts#10](https://github.com/curafund/curafund-contracts/issues/10) |
| T14 | Nobody told about a pending upgrade | [patient-app#9](https://github.com/curafund/curafund-patient-app/issues/9) |
| T15 | Contract reads without an RPC time limit | [clinic-web#6](https://github.com/curafund/curafund-clinic-web/issues/6), [patient-app#4](https://github.com/curafund/curafund-patient-app/issues/4) |

## Not in scope yet

- Mainnet: real USDC, Circle's issuer, sponsored account reserves and key recovery each need their own review before the mainnet milestone.
- Legal and medical regulation of prepaid health plans.
