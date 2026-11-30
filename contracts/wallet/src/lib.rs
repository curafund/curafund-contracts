//! Wallet: holds each enrolled patient's plan balance, takes sponsor
//! funding, and pays clinics for visit claims the patient approves.
//!
//! See `SPEC.md`, section "`wallet` contract".
#![no_std]

use curafund_types::{INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD};
use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Registry,
    Asset,
    NextClaimId,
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
}

#[cfg(test)]
mod test;
