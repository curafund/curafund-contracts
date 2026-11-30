extern crate std;

use super::*;
use curafund_types::{Plan, Service, MAX_SERVICES_PER_PLAN};
use soroban_sdk::{
    testutils::{Address as _, Events as _, MockAuth, MockAuthInvoke},
    vec,
    xdr::ScErrorType,
    BytesN, Env, Error, Event as _, IntoVal, Symbol, Vec,
};

fn deploy(env: &Env, admin: &Address) -> RegistryClient<'static> {
    let id = env.register(Registry, (admin.clone(),));
    RegistryClient::new(env, &id)
}

/// A registry with every auth mocked.
fn setup() -> (Env, Address, RegistryClient<'static>) {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);
    let registry = deploy(&env, &admin);
    (env, admin, registry)
}

fn name_hash(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

/// Asserts a call failed on authorization, not on a contract error.
fn assert_auth_failure<T: core::fmt::Debug, C: core::fmt::Debug>(
    result: Result<T, Result<Error, C>>,
) {
    match result {
        Err(Ok(error)) => assert!(
            !error.is_type(ScErrorType::Contract),
            "expected an auth failure, got {error:?}"
        ),
        other => panic!("expected an auth failure, got {other:?}"),
    }
}

#[test]
fn constructor_stores_the_admin() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = deploy(&env, &admin);

    assert_eq!(registry.admin(), admin);
}

#[test]
fn add_clinic_registers_the_clinic_and_its_name_hash() {
    let (env, admin, registry) = setup();
    let clinic = Address::generate(&env);

    registry.add_clinic(&clinic, &name_hash(&env, 1));

    assert_eq!(env.auths()[0].0, admin);
    assert!(registry.is_clinic(&clinic));
    assert_eq!(registry.clinic_name_hash(&clinic), Some(name_hash(&env, 1)));
    assert!(!registry.is_clinic(&Address::generate(&env)));
}

#[test]
fn add_clinic_emits_clinic_added() {
    let (env, _admin, registry) = setup();
    let clinic = Address::generate(&env);
    registry.add_clinic(&clinic, &name_hash(&env, 1));

    assert_eq!(
        env.events().all().filter_by_contract(&registry.address),
        std::vec![ClinicAdded {
            clinic,
            name_hash: name_hash(&env, 1)
        }
        .to_xdr(&env, &registry.address)]
    );
}

#[test]
fn add_clinic_rejects_a_registered_clinic() {
    let (env, _admin, registry) = setup();
    let clinic = Address::generate(&env);
    registry.add_clinic(&clinic, &name_hash(&env, 1));

    assert_eq!(
        registry.try_add_clinic(&clinic, &name_hash(&env, 2)),
        Err(Ok(RegistryError::ClinicExists.into()))
    );
    assert_eq!(registry.clinic_name_hash(&clinic), Some(name_hash(&env, 1)));
}

#[test]
fn add_clinic_requires_the_admin() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = deploy(&env, &admin);
    let clinic = Address::generate(&env);
    let result = registry
        .mock_auths(&[MockAuth {
            address: &clinic,
            invoke: &MockAuthInvoke {
                contract: &registry.address,
                fn_name: "add_clinic",
                args: (clinic.clone(), name_hash(&env, 1)).into_val(&env),
                sub_invokes: &[],
            },
        }])
        .try_add_clinic(&clinic, &name_hash(&env, 1));
    assert_auth_failure(result);
    assert!(!registry.is_clinic(&clinic));
}

#[test]
fn remove_clinic_unregisters_and_emits_clinic_removed() {
    let (env, _admin, registry) = setup();
    let clinic = Address::generate(&env);
    registry.add_clinic(&clinic, &name_hash(&env, 1));

    registry.remove_clinic(&clinic);

    assert_eq!(
        env.events().all().filter_by_contract(&registry.address),
        std::vec![ClinicRemoved {
            clinic: clinic.clone()
        }
        .to_xdr(&env, &registry.address)]
    );
    assert!(!registry.is_clinic(&clinic));
    assert_eq!(registry.clinic_name_hash(&clinic), None);
}

#[test]
fn remove_clinic_rejects_an_unknown_clinic() {
    let (env, _admin, registry) = setup();
    assert_eq!(
        registry.try_remove_clinic(&Address::generate(&env)),
        Err(Ok(RegistryError::ClinicNotFound.into()))
    );
}

#[test]
fn a_removed_clinic_can_be_added_again() {
    let (env, _admin, registry) = setup();
    let clinic = Address::generate(&env);
    registry.add_clinic(&clinic, &name_hash(&env, 1));
    registry.remove_clinic(&clinic);

    registry.add_clinic(&clinic, &name_hash(&env, 2));

    assert_eq!(registry.clinic_name_hash(&clinic), Some(name_hash(&env, 2)));
}

#[test]
fn remove_clinic_requires_the_admin() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = deploy(&env, &admin);
    let clinic = Address::generate(&env);
    registry
        .mock_all_auths()
        .add_clinic(&clinic, &name_hash(&env, 1));
    let stranger = Address::generate(&env);
    let result = registry
        .mock_auths(&[MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &registry.address,
                fn_name: "remove_clinic",
                args: (clinic.clone(),).into_val(&env),
                sub_invokes: &[],
            },
        }])
        .try_remove_clinic(&clinic);
    assert_auth_failure(result);
    assert!(registry.is_clinic(&clinic));
}

fn service(env: &Env, code: &str, price: i128, max_per_year: u32) -> Service {
    Service {
        code: Symbol::new(env, code),
        price,
        max_per_year,
    }
}

fn basic_services(env: &Env) -> Vec<Service> {
    vec![
        env,
        service(env, "consult", 50_000_000, 6),
        service(env, "malaria_test", 20_000_000, 4),
    ]
}

/// A price list of `count` distinct services.
fn services_of(env: &Env, count: u32) -> Vec<Service> {
    let mut services = Vec::new(env);
    for index in 0..count {
        services.push_back(service(env, &std::format!("svc_{index}"), 1, 1));
    }
    services
}

#[test]
fn create_plan_stores_the_price_list() {
    let (env, admin, registry) = setup();
    let id = Symbol::new(&env, "basic");

    registry.create_plan(&id, &basic_services(&env));

    assert_eq!(env.auths()[0].0, admin);
    assert_eq!(
        registry.get_plan(&id),
        Some(Plan {
            id: id.clone(),
            services: basic_services(&env)
        })
    );
    assert_eq!(registry.get_plan(&Symbol::new(&env, "other")), None);
}

#[test]
fn create_plan_emits_plan_created() {
    let (env, _admin, registry) = setup();
    let id = Symbol::new(&env, "basic");
    registry.create_plan(&id, &basic_services(&env));

    assert_eq!(
        env.events().all().filter_by_contract(&registry.address),
        std::vec![PlanCreated {
            plan_id: id,
            service_count: 2
        }
        .to_xdr(&env, &registry.address)]
    );
}

#[test]
fn create_plan_rejects_an_existing_id() {
    let (env, _admin, registry) = setup();
    let id = Symbol::new(&env, "basic");
    registry.create_plan(&id, &basic_services(&env));

    let cheaper = vec![&env, service(&env, "consult", 1, 6)];
    assert_eq!(
        registry.try_create_plan(&id, &cheaper),
        Err(Ok(RegistryError::PlanExists.into()))
    );
    assert_eq!(
        registry.get_plan(&id).unwrap().services,
        basic_services(&env)
    );
}

#[test]
fn create_plan_accepts_the_most_services_allowed() {
    let (env, _admin, registry) = setup();
    let id = Symbol::new(&env, "full");

    registry.create_plan(&id, &services_of(&env, MAX_SERVICES_PER_PLAN));

    assert_eq!(
        registry.get_plan(&id).unwrap().services.len(),
        MAX_SERVICES_PER_PLAN
    );
}

/// Asserts `services` is refused with `InvalidPlan` and no plan is stored.
fn assert_invalid(env: &Env, registry: &RegistryClient, services: Vec<Service>) {
    let id = Symbol::new(env, "bad");
    assert_eq!(
        registry.try_create_plan(&id, &services),
        Err(Ok(RegistryError::InvalidPlan.into()))
    );
    assert_eq!(registry.get_plan(&id), None);
}

#[test]
fn create_plan_rejects_an_empty_price_list() {
    let (env, _admin, registry) = setup();
    assert_invalid(&env, &registry, Vec::new(&env));
}

#[test]
fn create_plan_rejects_too_many_services() {
    let (env, _admin, registry) = setup();
    assert_invalid(
        &env,
        &registry,
        services_of(&env, MAX_SERVICES_PER_PLAN + 1),
    );
}

#[test]
fn create_plan_rejects_a_duplicate_service_code() {
    let (env, _admin, registry) = setup();
    let services = vec![
        &env,
        service(&env, "consult", 50_000_000, 6),
        service(&env, "lab", 20_000_000, 4),
        service(&env, "consult", 10_000_000, 2),
    ];
    assert_invalid(&env, &registry, services);
}

#[test]
fn create_plan_rejects_a_zero_or_negative_price() {
    let (env, _admin, registry) = setup();
    assert_invalid(&env, &registry, vec![&env, service(&env, "consult", 0, 6)]);
    assert_invalid(&env, &registry, vec![&env, service(&env, "consult", -1, 6)]);
}

#[test]
fn create_plan_rejects_a_zero_yearly_limit() {
    let (env, _admin, registry) = setup();
    assert_invalid(
        &env,
        &registry,
        vec![&env, service(&env, "consult", 50_000_000, 0)],
    );
}

#[test]
fn create_plan_requires_the_admin() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = deploy(&env, &admin);
    let stranger = Address::generate(&env);
    let id = Symbol::new(&env, "basic");
    let result = registry
        .mock_auths(&[MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &registry.address,
                fn_name: "create_plan",
                args: (id.clone(), basic_services(&env)).into_val(&env),
                sub_invokes: &[],
            },
        }])
        .try_create_plan(&id, &basic_services(&env));
    assert_auth_failure(result);
    assert_eq!(registry.get_plan(&id), None);
}
