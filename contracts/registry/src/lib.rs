//! Registry: the plan admin registers partner clinics and defines health
//! plans with their price lists.
//!
//! See `SPEC.md`, section "`registry` contract".
#![no_std]

use curafund_types::{INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD};
use soroban_sdk::{contract, contracterror, contractimpl, contracttype, Address, Env};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
}

/// Errors of the registry contract. Codes are fixed: append, never renumber.
#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum RegistryError {
    ClinicExists = 1,
    ClinicNotFound = 2,
    PlanExists = 3,
    InvalidPlan = 4,
    UpgradeNotProposed = 5,
    UpgradeDelayNotElapsed = 6,
}

#[contract]
pub struct Registry;

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

#[contractimpl]
impl Registry {
    /// Creates the registry with `admin` as the plan admin.
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        bump_instance(&env);
    }

    pub fn admin(env: Env) -> Address {
        env.storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("set by the constructor")
    }
}

#[cfg(test)]
mod test;
