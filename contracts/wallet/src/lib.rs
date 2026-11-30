//! Wallet: holds each enrolled patient's plan balance, takes sponsor
//! funding, and pays clinics for visit claims the patient approves.
//!
//! See `SPEC.md`, section "`wallet` contract".
#![no_std]

use curafund_types::{
    RegistryClient, INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD, PERSISTENT_EXTEND_TO,
    PERSISTENT_THRESHOLD,
};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, token,
    Address, Env, Symbol,
};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Asset,
    NextClaimId,
    Account(Address),
}

/// An enrolled patient's plan and balance.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Account {
    pub plan_id: Symbol,
    /// Balance in the plan asset's smallest unit.
    pub balance: i128,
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
