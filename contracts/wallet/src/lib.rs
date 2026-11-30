//! Wallet: holds each enrolled patient's plan balance, takes sponsor
//! funding, and pays clinics for visit claims the patient approves.
//!
//! See `SPEC.md`, section "`wallet` contract".
#![no_std]

use curafund_types::{
    find_service, year_of, PendingUpgrade, RegistryClient, INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD,
    PERSISTENT_EXTEND_TO, PERSISTENT_THRESHOLD, UPGRADE_DELAY_LEDGERS,
};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token,
    Address, BytesN, ContractExecutable, Env, Symbol,
};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Asset,
    NextClaimId,
    Paused,
    PendingUpgrade,
    Account(Address),
    Claim(u64),
    Usage(Address, Symbol, u32),
}

/// An enrolled patient's plan and balance.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    pub plan_id: Symbol,
    /// Balance in the plan asset's smallest unit.
    pub balance: i128,
}

/// Where a visit claim stands.
#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ClaimStatus {
    /// Waiting for the patient to approve or reject it.
    Pending,
    /// Approved by the patient; the clinic was paid.
    Paid,
    /// Rejected by the patient; nothing was paid.
    Rejected,
}

/// A clinic's request to be paid for one service on a patient's plan.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Claim {
    pub id: u64,
    pub patient: Address,
    pub clinic: Address,
    pub plan_id: Symbol,
    pub service: Symbol,
    /// The plan's price for `service`, never a number the clinic chose.
    pub amount: i128,
    /// Hash of the clinic's off-chain receipt.
    pub receipt_hash: BytesN<32>,
    /// UTC calendar year the claim counts against.
    pub year: u32,
    pub requested_at: u64,
    pub status: ClaimStatus,
}

/// Errors of the wallet contract. Codes are fixed: append, never renumber.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum WalletError {
    PlanNotFound = 1,
    AlreadyEnrolled = 2,
    NotEnrolled = 3,
    InvalidAmount = 4,
    NotClinic = 5,
    ServiceNotCovered = 6,
    YearlyLimitReached = 7,
    ClaimNotFound = 8,
    NotPending = 9,
    InsufficientBalance = 10,
    NotClaimPatient = 11,
    Paused = 12,
    Overflow = 13,
    UpgradeNotProposed = 14,
    UpgradeDelayNotElapsed = 15,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Enrolled {
    #[topic]
    pub patient: Address,
    pub plan_id: Symbol,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Funded {
    #[topic]
    pub patient: Address,
    #[topic]
    pub sponsor: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimRequested {
    #[topic]
    pub claim_id: u64,
    #[topic]
    pub patient: Address,
    #[topic]
    pub clinic: Address,
    pub service: Symbol,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimPaid {
    #[topic]
    pub claim_id: u64,
    #[topic]
    pub clinic: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClaimRejected {
    #[topic]
    pub claim_id: u64,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Withdrawn {
    #[topic]
    pub patient: Address,
    pub amount: i128,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Paused {
    #[topic]
    pub admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Unpaused {
    #[topic]
    pub admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AdminTransferred {
    #[topic]
    pub new_admin: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeProposed {
    #[topic]
    pub wasm_hash: BytesN<32>,
    pub executable_at_ledger: u32,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeExecuted {
    #[topic]
    pub wasm_hash: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct UpgradeCancelled {
    #[topic]
    pub wasm_hash: BytesN<32>,
}

#[contract]
pub struct Wallet;

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

fn read_address(env: &Env, key: &DataKey) -> Address {
    env.storage()
        .instance()
        .get(key)
        .expect("set by the constructor")
}

fn require_admin(env: &Env) {
    read_address(env, &DataKey::Admin).require_auth();
}

/// Removes and returns the pending upgrade. A failed call reverts, so the
/// removal only sticks when the caller succeeds.
fn take_pending_upgrade(env: &Env) -> PendingUpgrade {
    let pending: PendingUpgrade = match env.storage().instance().get(&DataKey::PendingUpgrade) {
        Some(pending) => pending,
        None => panic_with_error!(env, WalletError::UpgradeNotProposed),
    };
    env.storage().instance().remove(&DataKey::PendingUpgrade);
    bump_instance(env);
    pending
}

fn is_paused(env: &Env) -> bool {
    env.storage()
        .instance()
        .get(&DataKey::Paused)
        .unwrap_or(false)
}

fn require_not_paused(env: &Env) {
    if is_paused(env) {
        panic_with_error!(env, WalletError::Paused);
    }
}

fn set_paused(env: &Env, paused: bool) -> Address {
    let admin = read_address(env, &DataKey::Admin);
    admin.require_auth();
    env.storage().instance().set(&DataKey::Paused, &paused);
    bump_instance(env);
    admin
}

fn registry(env: &Env) -> RegistryClient<'_> {
    RegistryClient::new(env, &read_address(env, &DataKey::Registry))
}

/// Reads a persistent entry and extends its TTL when it exists.
fn read_persistent<V: soroban_sdk::TryFromVal<Env, soroban_sdk::Val>>(
    env: &Env,
    key: &DataKey,
) -> Option<V> {
    let value = env.storage().persistent().get(key);
    if value.is_some() {
        env.storage()
            .persistent()
            .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
    }
    value
}

fn write_persistent<V: soroban_sdk::IntoVal<Env, soroban_sdk::Val>>(
    env: &Env,
    key: &DataKey,
    value: &V,
) {
    env.storage().persistent().set(key, value);
    env.storage()
        .persistent()
        .extend_ttl(key, PERSISTENT_THRESHOLD, PERSISTENT_EXTEND_TO);
}

fn asset(env: &Env) -> token::TokenClient<'_> {
    token::TokenClient::new(env, &read_address(env, &DataKey::Asset))
}

fn require_positive(env: &Env, amount: i128) {
    if amount <= 0 {
        panic_with_error!(env, WalletError::InvalidAmount);
    }
}

fn load_account(env: &Env, patient: &Address) -> Account {
    match read_persistent(env, &DataKey::Account(patient.clone())) {
        Some(account) => account,
        None => panic_with_error!(env, WalletError::NotEnrolled),
    }
}

fn save_account(env: &Env, patient: &Address, account: &Account) {
    write_persistent(env, &DataKey::Account(patient.clone()), account);
}

/// Loads `claim_id` for a decision by `patient`: it must exist, belong to
/// `patient` and still be pending.
fn pending_claim_of(env: &Env, patient: &Address, claim_id: u64) -> Claim {
    let claim: Claim = match read_persistent(env, &DataKey::Claim(claim_id)) {
        Some(claim) => claim,
        None => panic_with_error!(env, WalletError::ClaimNotFound),
    };
    if claim.patient != *patient {
        panic_with_error!(env, WalletError::NotClaimPatient);
    }
    if claim.status != ClaimStatus::Pending {
        panic_with_error!(env, WalletError::NotPending);
    }
    claim
}

fn usage_of(env: &Env, key: &DataKey) -> u32 {
    read_persistent(env, key).unwrap_or(0)
}

#[contractimpl]
impl Wallet {
    /// Creates the wallet for plans priced in `asset` (the Stellar Asset
    /// Contract of USDC), reading clinics and plans from `registry`.
    pub fn __constructor(env: Env, admin: Address, registry: Address, asset: Address) {
        let storage = env.storage().instance();
        storage.set(&DataKey::Admin, &admin);
        storage.set(&DataKey::Registry, &registry);
        storage.set(&DataKey::Asset, &asset);
        storage.set(&DataKey::NextClaimId, &1u64);
        bump_instance(&env);
    }

    pub fn admin(env: Env) -> Address {
        read_address(&env, &DataKey::Admin)
    }

    pub fn registry(env: Env) -> Address {
        read_address(&env, &DataKey::Registry)
    }

    pub fn asset(env: Env) -> Address {
        read_address(&env, &DataKey::Asset)
    }

    /// Opens an account for `patient` on registry plan `plan_id`, with a
    /// balance of zero.
    pub fn enroll(env: Env, patient: Address, plan_id: Symbol) {
        patient.require_auth();
        let key = DataKey::Account(patient.clone());
        if env.storage().persistent().has(&key) {
            panic_with_error!(&env, WalletError::AlreadyEnrolled);
        }
        if registry(&env).get_plan(&plan_id).is_none() {
            panic_with_error!(&env, WalletError::PlanNotFound);
        }
        let account = Account {
            plan_id: plan_id.clone(),
            balance: 0,
        };
        write_persistent(&env, &key, &account);
        bump_instance(&env);
        Enrolled { patient, plan_id }.publish(&env);
    }

    /// Moves `amount` of the plan asset from `sponsor` into the wallet and
    /// adds it to `patient`'s balance.
    pub fn fund(env: Env, sponsor: Address, patient: Address, amount: i128) {
        sponsor.require_auth();
        require_not_paused(&env);
        require_positive(&env, amount);
        let mut account = load_account(&env, &patient);
        account.balance = match account.balance.checked_add(amount) {
            Some(balance) => balance,
            None => panic_with_error!(&env, WalletError::Overflow),
        };
        save_account(&env, &patient, &account);
        asset(&env).transfer(&sponsor, env.current_contract_address(), &amount);
        bump_instance(&env);
        Funded {
            patient,
            sponsor,
            amount,
        }
        .publish(&env);
    }

    /// A registered clinic asks to be paid for `service` on `patient`'s
    /// plan, at the plan's price. The claim waits for the patient and
    /// counts toward the service's yearly limit while it does.
    pub fn request_claim(
        env: Env,
        clinic: Address,
        patient: Address,
        service: Symbol,
        receipt_hash: BytesN<32>,
    ) -> u64 {
        clinic.require_auth();
        require_not_paused(&env);
        let registry = registry(&env);
        if !registry.is_clinic(&clinic) {
            panic_with_error!(&env, WalletError::NotClinic);
        }
        let account = load_account(&env, &patient);
        let line = registry
            .get_plan(&account.plan_id)
            .and_then(|plan| find_service(&plan, &service));
        let line = match line {
            Some(line) => line,
            None => panic_with_error!(&env, WalletError::ServiceNotCovered),
        };

        let now = env.ledger().timestamp();
        let year = year_of(now);
        let usage_key = DataKey::Usage(patient.clone(), service.clone(), year);
        let used = usage_of(&env, &usage_key);
        if used >= line.max_per_year {
            panic_with_error!(&env, WalletError::YearlyLimitReached);
        }
        write_persistent(&env, &usage_key, &(used + 1));

        let claim_id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextClaimId)
            .expect("set by the constructor");
        let next_id = match claim_id.checked_add(1) {
            Some(next_id) => next_id,
            None => panic_with_error!(&env, WalletError::Overflow),
        };
        env.storage()
            .instance()
            .set(&DataKey::NextClaimId, &next_id);

        let claim = Claim {
            id: claim_id,
            patient: patient.clone(),
            clinic: clinic.clone(),
            plan_id: account.plan_id,
            service: service.clone(),
            amount: line.price,
            receipt_hash,
            year,
            requested_at: now,
            status: ClaimStatus::Pending,
        };
        write_persistent(&env, &DataKey::Claim(claim_id), &claim);
        bump_instance(&env);
        ClaimRequested {
            claim_id,
            patient,
            clinic,
            service,
            amount: line.price,
        }
        .publish(&env);
        claim_id
    }

    /// The patient approves a pending claim: the amount leaves their
    /// balance and goes to the clinic in the same transaction.
    pub fn approve_claim(env: Env, patient: Address, claim_id: u64) {
        patient.require_auth();
        require_not_paused(&env);
        let mut claim = pending_claim_of(&env, &patient, claim_id);
        if !registry(&env).is_clinic(&claim.clinic) {
            panic_with_error!(&env, WalletError::NotClinic);
        }
        let mut account = load_account(&env, &patient);
        if account.balance < claim.amount {
            panic_with_error!(&env, WalletError::InsufficientBalance);
        }
        account.balance -= claim.amount;
        save_account(&env, &patient, &account);
        claim.status = ClaimStatus::Paid;
        write_persistent(&env, &DataKey::Claim(claim_id), &claim);
        asset(&env).transfer(
            &env.current_contract_address(),
            &claim.clinic,
            &claim.amount,
        );
        bump_instance(&env);
        ClaimPaid {
            claim_id,
            clinic: claim.clinic,
            amount: claim.amount,
        }
        .publish(&env);
    }

    /// The patient rejects a pending claim. Nothing is paid and the claim
    /// no longer counts toward the yearly limit. Works while paused.
    pub fn reject_claim(env: Env, patient: Address, claim_id: u64) {
        patient.require_auth();
        let mut claim = pending_claim_of(&env, &patient, claim_id);
        let usage_key = DataKey::Usage(patient, claim.service.clone(), claim.year);
        // A pending claim was counted when requested, so usage is at least 1.
        let used = usage_of(&env, &usage_key);
        write_persistent(&env, &usage_key, &used.saturating_sub(1));
        claim.status = ClaimStatus::Rejected;
        write_persistent(&env, &DataKey::Claim(claim_id), &claim);
        bump_instance(&env);
        ClaimRejected { claim_id }.publish(&env);
    }

    /// The patient takes `amount` of their balance out of the wallet.
    /// Works while paused, so a patient can always reach their money.
    pub fn withdraw(env: Env, patient: Address, amount: i128) {
        patient.require_auth();
        require_positive(&env, amount);
        let mut account = load_account(&env, &patient);
        if account.balance < amount {
            panic_with_error!(&env, WalletError::InsufficientBalance);
        }
        account.balance -= amount;
        save_account(&env, &patient, &account);
        asset(&env).transfer(&env.current_contract_address(), &patient, &amount);
        bump_instance(&env);
        Withdrawn { patient, amount }.publish(&env);
    }

    /// Stops funding, new claims and approvals. Rejecting claims and
    /// withdrawing keep working.
    pub fn pause(env: Env) {
        let admin = set_paused(&env, true);
        Paused { admin }.publish(&env);
    }

    pub fn unpause(env: Env) {
        let admin = set_paused(&env, false);
        Unpaused { admin }.publish(&env);
    }

    pub fn is_paused(env: Env) -> bool {
        is_paused(&env)
    }

    /// Hands the admin role to `new_admin`; both must sign.
    pub fn transfer_admin(env: Env, new_admin: Address) {
        require_admin(&env);
        new_admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &new_admin);
        bump_instance(&env);
        AdminTransferred { new_admin }.publish(&env);
    }

    /// Proposes installing `wasm_hash` after `UPGRADE_DELAY_LEDGERS`. A new
    /// proposal replaces a pending one and restarts the delay.
    pub fn propose_upgrade(env: Env, wasm_hash: BytesN<32>) {
        require_admin(&env);
        let executable_at_ledger = env
            .ledger()
            .sequence()
            .saturating_add(UPGRADE_DELAY_LEDGERS);
        env.storage().instance().set(
            &DataKey::PendingUpgrade,
            &PendingUpgrade {
                wasm_hash: wasm_hash.clone(),
                executable_at_ledger,
            },
        );
        bump_instance(&env);
        UpgradeProposed {
            wasm_hash,
            executable_at_ledger,
        }
        .publish(&env);
    }

    /// Installs the pending upgrade once its delay has passed.
    pub fn execute_upgrade(env: Env) {
        require_admin(&env);
        let pending = take_pending_upgrade(&env);
        if env.ledger().sequence() < pending.executable_at_ledger {
            panic_with_error!(&env, WalletError::UpgradeDelayNotElapsed);
        }
        UpgradeExecuted {
            wasm_hash: pending.wasm_hash.clone(),
        }
        .publish(&env);
        env.deployer()
            .update_current_contract(ContractExecutable::Wasm(pending.wasm_hash));
    }

    /// Withdraws the pending upgrade.
    pub fn cancel_upgrade(env: Env) {
        require_admin(&env);
        let pending = take_pending_upgrade(&env);
        UpgradeCancelled {
            wasm_hash: pending.wasm_hash,
        }
        .publish(&env);
    }

    pub fn pending_upgrade(env: Env) -> Option<PendingUpgrade> {
        env.storage().instance().get(&DataKey::PendingUpgrade)
    }

    pub fn claim(env: Env, claim_id: u64) -> Option<Claim> {
        read_persistent(&env, &DataKey::Claim(claim_id))
    }

    /// Claims for (`patient`, `service`) in `year` that are pending or paid.
    pub fn usage(env: Env, patient: Address, service: Symbol, year: u32) -> u32 {
        usage_of(&env, &DataKey::Usage(patient, service, year))
    }

    pub fn account(env: Env, patient: Address) -> Option<Account> {
        read_persistent(&env, &DataKey::Account(patient))
    }

    /// The patient's balance; 0 when not enrolled.
    pub fn balance(env: Env, patient: Address) -> i128 {
        Self::account(env, patient).map_or(0, |account| account.balance)
    }
}

#[cfg(test)]
mod test;
