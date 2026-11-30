extern crate std;

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Events as _, MockAuth, MockAuthInvoke},
    xdr::ScErrorType,
    BytesN, Env, Error, Event as _, IntoVal,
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
