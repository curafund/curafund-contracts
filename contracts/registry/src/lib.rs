//! Registry: the plan admin registers partner clinics and defines health
//! plans with their price lists.
//!
//! See `SPEC.md`, section "`registry` contract".
#![no_std]

use curafund_types::{
    PendingUpgrade, Plan, Service, INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD, MAX_SERVICES_PER_PLAN,
    PERSISTENT_EXTEND_TO, PERSISTENT_THRESHOLD, UPGRADE_DELAY_LEDGERS,
};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, Address,
    BytesN, ContractExecutable, Env, Symbol, Vec,
};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Clinic(Address),
    Plan(Symbol),
    PendingUpgrade,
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

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClinicAdded {
    #[topic]
    pub clinic: Address,
    pub name_hash: BytesN<32>,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct ClinicRemoved {
    #[topic]
    pub clinic: Address,
}

#[contractevent]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PlanCreated {
    #[topic]
    pub plan_id: Symbol,
    pub service_count: u32,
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
pub struct Registry;

fn bump_instance(env: &Env) {
    env.storage()
        .instance()
        .extend_ttl(INSTANCE_THRESHOLD, INSTANCE_EXTEND_TO);
}

fn admin(env: &Env) -> Address {
    env.storage()
        .instance()
        .get(&DataKey::Admin)
        .expect("set by the constructor")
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

/// Removes and returns the pending upgrade. A failed call reverts, so the
/// removal only sticks when the caller succeeds.
fn take_pending_upgrade(env: &Env) -> PendingUpgrade {
    let pending: PendingUpgrade = match env.storage().instance().get(&DataKey::PendingUpgrade) {
        Some(pending) => pending,
        None => panic_with_error!(env, RegistryError::UpgradeNotProposed),
    };
    env.storage().instance().remove(&DataKey::PendingUpgrade);
    bump_instance(env);
    pending
}

/// Whether a price list follows the rules in `SPEC.md`: 1 to
/// `MAX_SERVICES_PER_PLAN` services, unique codes, positive prices and
/// yearly limits.
fn is_valid_price_list(services: &Vec<Service>) -> bool {
    let count = services.len();
    if count == 0 || count > MAX_SERVICES_PER_PLAN {
        return false;
    }
    for (index, service) in services.iter().enumerate() {
        if service.price <= 0 || service.max_per_year == 0 {
            return false;
        }
        // At most 30 services, so the quadratic duplicate check stays cheap.
        if services
            .iter()
            .skip(index + 1)
            .any(|other| other.code == service.code)
        {
            return false;
        }
    }
    true
}

#[contractimpl]
impl Registry {
    /// Creates the registry with `admin` as the plan admin.
    pub fn __constructor(env: Env, admin: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        bump_instance(&env);
    }

    pub fn admin(env: Env) -> Address {
        admin(&env)
    }

    /// Registers `clinic` as a partner clinic. Only a hash of its name is
    /// stored; the name stays off chain.
    pub fn add_clinic(env: Env, clinic: Address, name_hash: BytesN<32>) {
        admin(&env).require_auth();
        let key = DataKey::Clinic(clinic.clone());
        if env.storage().persistent().has(&key) {
            panic_with_error!(&env, RegistryError::ClinicExists);
        }
        write_persistent(&env, &key, &name_hash);
        bump_instance(&env);
        ClinicAdded { clinic, name_hash }.publish(&env);
    }

    /// Removes a partner clinic. Its pending claims can no longer be paid.
    pub fn remove_clinic(env: Env, clinic: Address) {
        admin(&env).require_auth();
        let key = DataKey::Clinic(clinic.clone());
        if !env.storage().persistent().has(&key) {
            panic_with_error!(&env, RegistryError::ClinicNotFound);
        }
        env.storage().persistent().remove(&key);
        bump_instance(&env);
        ClinicRemoved { clinic }.publish(&env);
    }

    /// Creates plan `plan_id` with its price list. Plans cannot be changed
    /// afterwards in v1.
    pub fn create_plan(env: Env, plan_id: Symbol, services: Vec<Service>) {
        admin(&env).require_auth();
        let key = DataKey::Plan(plan_id.clone());
        if env.storage().persistent().has(&key) {
            panic_with_error!(&env, RegistryError::PlanExists);
        }
        if !is_valid_price_list(&services) {
            panic_with_error!(&env, RegistryError::InvalidPlan);
        }
        let service_count = services.len();
        let plan = Plan {
            id: plan_id.clone(),
            services,
        };
        write_persistent(&env, &key, &plan);
        bump_instance(&env);
        PlanCreated {
            plan_id,
            service_count,
        }
        .publish(&env);
    }

    pub fn get_plan(env: Env, plan_id: Symbol) -> Option<Plan> {
        read_persistent(&env, &DataKey::Plan(plan_id))
    }

    pub fn is_clinic(env: Env, clinic: Address) -> bool {
        Self::clinic_name_hash(env, clinic).is_some()
    }

    pub fn clinic_name_hash(env: Env, clinic: Address) -> Option<BytesN<32>> {
        read_persistent(&env, &DataKey::Clinic(clinic))
    }

    /// Hands the admin role to `new_admin`; both must sign.
    pub fn transfer_admin(env: Env, new_admin: Address) {
        admin(&env).require_auth();
        new_admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &new_admin);
        bump_instance(&env);
        AdminTransferred { new_admin }.publish(&env);
    }

    /// Proposes installing `wasm_hash` after `UPGRADE_DELAY_LEDGERS`. A new
    /// proposal replaces a pending one and restarts the delay.
    pub fn propose_upgrade(env: Env, wasm_hash: BytesN<32>) {
        admin(&env).require_auth();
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
        admin(&env).require_auth();
        let pending = take_pending_upgrade(&env);
        if env.ledger().sequence() < pending.executable_at_ledger {
            panic_with_error!(&env, RegistryError::UpgradeDelayNotElapsed);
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
        admin(&env).require_auth();
        let pending = take_pending_upgrade(&env);
        UpgradeCancelled {
            wasm_hash: pending.wasm_hash,
        }
        .publish(&env);
    }

    pub fn pending_upgrade(env: Env) -> Option<PendingUpgrade> {
        env.storage().instance().get(&DataKey::PendingUpgrade)
    }
}

#[cfg(test)]
mod test;
