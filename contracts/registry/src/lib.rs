//! Registry: the plan admin registers partner clinics and defines health
//! plans with their price lists.
//!
//! See `SPEC.md`, section "`registry` contract".
#![no_std]

use curafund_types::{
    Plan, Service, INSTANCE_EXTEND_TO, INSTANCE_THRESHOLD, MAX_SERVICES_PER_PLAN,
    PERSISTENT_EXTEND_TO, PERSISTENT_THRESHOLD,
};
use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, panic_with_error, Address,
    BytesN, Env, Symbol, Vec,
};

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Clinic(Address),
    Plan(Symbol),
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
}

#[cfg(test)]
mod test;
