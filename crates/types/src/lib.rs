//! Constants, types and helpers shared by the CuraFund contracts.
//!
//! Every item here is part of the specification in `SPEC.md` ("Shared crate
//! `curafund-types`"); change the specification first.
#![no_std]

use soroban_sdk::{contractclient, contracttype, Address, BytesN, Env, Symbol, Vec};

/// About one day of ledgers at Stellar's usual 5-second close time.
pub const DAY_IN_LEDGERS: u32 = 17_280;

/// Extend instance storage when fewer than this many ledgers of TTL remain.
pub const INSTANCE_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
/// Extend instance storage up to this many ledgers of TTL.
pub const INSTANCE_EXTEND_TO: u32 = 90 * DAY_IN_LEDGERS;

/// Extend a persistent entry when fewer than this many ledgers of TTL remain.
pub const PERSISTENT_THRESHOLD: u32 = 30 * DAY_IN_LEDGERS;
/// Extend a persistent entry up to this many ledgers of TTL.
pub const PERSISTENT_EXTEND_TO: u32 = 90 * DAY_IN_LEDGERS;

/// Ledgers that must pass between proposing and executing an upgrade.
pub const UPGRADE_DELAY_LEDGERS: u32 = 2 * DAY_IN_LEDGERS;

// Each TTL window must extend past its own threshold, or every write would
// trigger another extension. Checked at compile time.
const _: () = assert!(INSTANCE_THRESHOLD < INSTANCE_EXTEND_TO);
const _: () = assert!(PERSISTENT_THRESHOLD < PERSISTENT_EXTEND_TO);

/// Most services one plan may list.
pub const MAX_SERVICES_PER_PLAN: u32 = 30;

/// One line of a plan's price list.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Service {
    /// Service code, for example `consult` or `malaria_test`.
    pub code: Symbol,
    /// Price in the plan asset's smallest unit.
    pub price: i128,
    /// How many times a patient may use the service per calendar year.
    pub max_per_year: u32,
}

/// A health plan as stored by the registry.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Plan {
    pub id: Symbol,
    pub services: Vec<Service>,
}

/// An upgrade waiting for its time lock to pass.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct PendingUpgrade {
    pub wasm_hash: BytesN<32>,
    pub executable_at_ledger: u32,
}

/// The line of `plan`'s price list for `code`, if the plan covers it.
pub fn find_service(plan: &Plan, code: &Symbol) -> Option<Service> {
    plan.services.iter().find(|service| service.code == *code)
}

/// The calendar year in UTC of a Unix `timestamp` in seconds.
///
/// Uses the days-to-civil-date algorithm by Howard Hinnant (public domain),
/// in unsigned integers only. Saturates at `u32::MAX` for timestamps too far
/// in the future to name a `u32` year.
pub fn year_of(timestamp: u64) -> u32 {
    // Days since 0000-03-01, so leap days fall at the end of each year.
    let z = timestamp / 86_400 + 719_468;
    let era = z / 146_097;
    let day_of_era = z - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153; // 0 is March, 11 is February
    let year = year_of_era + era * 400 + u64::from(month_index >= 10);
    u32::try_from(year).unwrap_or(u32::MAX)
}

/// The calls the wallet makes on the registry.
#[contractclient(name = "RegistryClient")]
pub trait RegistryInterface {
    /// Whether `clinic` is a registered partner clinic.
    fn is_clinic(env: Env, clinic: Address) -> bool;
    /// The plan with id `plan_id`, if it exists.
    fn get_plan(env: Env, plan_id: Symbol) -> Option<Plan>;
}

#[cfg(test)]
mod test {
    use super::*;
    use soroban_sdk::{symbol_short, vec};

    #[test]
    fn year_of_the_epoch_is_1970() {
        assert_eq!(year_of(0), 1970);
    }

    #[test]
    fn year_of_changes_exactly_at_midnight_utc_on_new_year() {
        // 2025-12-31T23:59:59Z and 2026-01-01T00:00:00Z.
        assert_eq!(year_of(1_767_225_599), 2025);
        assert_eq!(year_of(1_767_225_600), 2026);
    }

    #[test]
    fn year_of_handles_leap_days_and_century_rules() {
        // 2024-02-29T12:00:00Z, 2024-12-31T23:59:59Z, 2000-02-29T00:00:00Z,
        // 2100-03-01T00:00:00Z (2100 is not a leap year).
        assert_eq!(year_of(1_709_208_000), 2024);
        assert_eq!(year_of(1_735_689_599), 2024);
        assert_eq!(year_of(951_782_400), 2000);
        assert_eq!(year_of(4_107_542_400), 2100);
    }

    #[test]
    fn year_of_saturates_far_in_the_future() {
        assert_eq!(year_of(u64::MAX), u32::MAX);
    }

    #[test]
    fn find_service_returns_the_matching_line() {
        let env = Env::default();
        let consult = Service {
            code: symbol_short!("consult"),
            price: 50_000_000,
            max_per_year: 6,
        };
        let lab = Service {
            code: symbol_short!("lab"),
            price: 20_000_000,
            max_per_year: 4,
        };
        let plan = Plan {
            id: symbol_short!("basic"),
            services: vec![&env, consult.clone(), lab.clone()],
        };

        assert_eq!(find_service(&plan, &symbol_short!("lab")), Some(lab));
        assert_eq!(
            find_service(&plan, &symbol_short!("consult")),
            Some(consult)
        );
        assert_eq!(find_service(&plan, &symbol_short!("xray")), None);
    }
}
