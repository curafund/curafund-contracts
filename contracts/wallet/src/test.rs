extern crate std;

use super::*;
use curafund_registry::{Registry, RegistryClient as RegistryAdminClient};
use curafund_types::Service;
use soroban_sdk::{
    testutils::{Address as _, Events as _, MockAuth, MockAuthInvoke},
    vec,
    xdr::ScErrorType,
    Env, Error, Event as _, IntoVal, Symbol,
};

/// 1 USDC in the asset's smallest unit (7 decimals).
const USDC: i128 = 10_000_000;

#[test]
fn constructor_stores_admin_registry_and_asset() {
    let env = Env::default();
    let admin = Address::generate(&env);
    let registry = Address::generate(&env);
    let issuer = Address::generate(&env);
    let usdc = env.register_stellar_asset_contract_v2(issuer);

    let id = env.register(Wallet, (admin.clone(), registry.clone(), usdc.address()));
    let wallet = WalletClient::new(&env, &id);

    assert_eq!(wallet.admin(), admin);
    assert_eq!(wallet.registry(), registry);
    assert_eq!(wallet.asset(), usdc.address());
}

/// Everything a wallet test needs: a registry with the `basic` plan, a USDC
/// asset, and the wallet itself. Every auth is mocked.
struct Setup {
    env: Env,
    wallet: WalletClient<'static>,
}

/// The `basic` plan: 6 consultations at 5 USDC and 4 malaria tests at 2 USDC
/// a year.
fn basic_plan(env: &Env) -> soroban_sdk::Vec<Service> {
    vec![
        env,
        Service {
            code: Symbol::new(env, "consult"),
            price: 5 * USDC,
            max_per_year: 6,
        },
        Service {
            code: Symbol::new(env, "malaria_test"),
            price: 2 * USDC,
            max_per_year: 4,
        },
    ]
}

fn basic(env: &Env) -> Symbol {
    Symbol::new(env, "basic")
}

fn setup() -> Setup {
    let env = Env::default();
    env.mock_all_auths();
    let admin = Address::generate(&env);

    let registry_id = env.register(Registry, (admin.clone(),));
    let registry = RegistryAdminClient::new(&env, &registry_id);
    registry.create_plan(&basic(&env), &basic_plan(&env));

    let usdc_sac = env.register_stellar_asset_contract_v2(Address::generate(&env));

    let wallet_id = env.register(Wallet, (admin.clone(), registry_id, usdc_sac.address()));
    let wallet = WalletClient::new(&env, &wallet_id);

    Setup { env, wallet }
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
fn enroll_opens_an_empty_account_on_the_plan() {
    let s = setup();
    let patient = Address::generate(&s.env);

    s.wallet.enroll(&patient, &basic(&s.env));

    assert_eq!(s.env.auths()[0].0, patient);
    assert_eq!(
        s.wallet.account(&patient),
        Some(Account {
            plan_id: basic(&s.env),
            balance: 0
        })
    );
    assert_eq!(s.wallet.balance(&patient), 0);
}

#[test]
fn enroll_emits_enrolled() {
    let s = setup();
    let patient = Address::generate(&s.env);
    s.wallet.enroll(&patient, &basic(&s.env));

    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![Enrolled {
            patient,
            plan_id: basic(&s.env)
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
}

#[test]
fn enroll_rejects_an_unknown_plan() {
    let s = setup();
    let patient = Address::generate(&s.env);
    assert_eq!(
        s.wallet
            .try_enroll(&patient, &Symbol::new(&s.env, "premium")),
        Err(Ok(WalletError::PlanNotFound.into()))
    );
    assert_eq!(s.wallet.account(&patient), None);
}

#[test]
fn enroll_rejects_a_second_enrollment() {
    let s = setup();
    let patient = Address::generate(&s.env);
    s.wallet.enroll(&patient, &basic(&s.env));
    assert_eq!(
        s.wallet.try_enroll(&patient, &basic(&s.env)),
        Err(Ok(WalletError::AlreadyEnrolled.into()))
    );
}

#[test]
fn enroll_requires_the_patient() {
    let s = setup();
    let patient = Address::generate(&s.env);
    let stranger = Address::generate(&s.env);
    let result = s
        .wallet
        .mock_auths(&[MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name: "enroll",
                args: (patient.clone(), basic(&s.env)).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_enroll(&patient, &basic(&s.env));
    assert_auth_failure(result);
    assert_eq!(s.wallet.account(&patient), None);
}

#[test]
fn balance_of_an_unknown_patient_is_zero() {
    let s = setup();
    assert_eq!(s.wallet.balance(&Address::generate(&s.env)), 0);
    assert_eq!(s.wallet.account(&Address::generate(&s.env)), None);
}
