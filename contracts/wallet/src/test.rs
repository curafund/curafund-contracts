extern crate std;

use super::*;
use curafund_registry::{Registry, RegistryClient as RegistryAdminClient};
use curafund_types::Service;
use soroban_sdk::{
    testutils::{Address as _, Events as _, MockAuth, MockAuthInvoke},
    token::{StellarAssetClient, TokenClient},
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
    usdc: StellarAssetClient<'static>,
    token: TokenClient<'static>,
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
    let usdc = StellarAssetClient::new(&env, &usdc_sac.address());
    let token = TokenClient::new(&env, &usdc_sac.address());

    let wallet_id = env.register(Wallet, (admin.clone(), registry_id, usdc_sac.address()));
    let wallet = WalletClient::new(&env, &wallet_id);

    Setup {
        env,
        usdc,
        token,
        wallet,
    }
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

impl Setup {
    /// A new patient enrolled on the `basic` plan.
    fn patient(&self) -> Address {
        let patient = Address::generate(&self.env);
        self.wallet.enroll(&patient, &basic(&self.env));
        patient
    }

    /// A new sponsor holding `amount` of USDC.
    fn sponsor(&self, amount: i128) -> Address {
        let sponsor = Address::generate(&self.env);
        self.usdc.mint(&sponsor, &amount);
        sponsor
    }
}

#[test]
fn fund_moves_tokens_into_the_wallet_and_credits_the_patient() {
    let s = setup();
    let patient = s.patient();
    let sponsor = s.sponsor(100 * USDC);

    s.wallet.fund(&sponsor, &patient, &30);

    assert_eq!(s.env.auths()[0].0, sponsor);
    assert_eq!(s.wallet.balance(&patient), 30);
    assert_eq!(s.token.balance(&sponsor), 100 * USDC - 30);
    assert_eq!(s.token.balance(&s.wallet.address), 30);
}

#[test]
fn fund_adds_to_the_balance_from_any_number_of_sponsors() {
    let s = setup();
    let patient = s.patient();
    s.wallet.fund(&s.sponsor(USDC), &patient, &USDC);
    s.wallet.fund(&s.sponsor(2 * USDC), &patient, &(2 * USDC));

    assert_eq!(s.wallet.balance(&patient), 3 * USDC);
}

#[test]
fn fund_emits_funded() {
    let s = setup();
    let patient = s.patient();
    let sponsor = s.sponsor(USDC);
    s.wallet.fund(&sponsor, &patient, &USDC);

    let events = s.env.events().all().filter_by_contract(&s.wallet.address);
    assert_eq!(
        events,
        std::vec![Funded {
            patient,
            sponsor,
            amount: USDC
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
}

#[test]
fn fund_rejects_a_zero_or_negative_amount() {
    let s = setup();
    let patient = s.patient();
    let sponsor = s.sponsor(USDC);
    for amount in [0, -1] {
        assert_eq!(
            s.wallet.try_fund(&sponsor, &patient, &amount),
            Err(Ok(WalletError::InvalidAmount.into()))
        );
    }
}

#[test]
fn fund_rejects_a_patient_who_is_not_enrolled() {
    let s = setup();
    let sponsor = s.sponsor(USDC);
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.wallet.try_fund(&sponsor, &stranger, &USDC),
        Err(Ok(WalletError::NotEnrolled.into()))
    );
    assert_eq!(s.token.balance(&sponsor), USDC);
}

#[test]
fn fund_rejects_a_balance_that_would_overflow() {
    let s = setup();
    let patient = s.patient();
    let sponsor = s.sponsor(i128::MAX);
    s.wallet.fund(&sponsor, &patient, &i128::MAX);

    assert_eq!(
        s.wallet.try_fund(&sponsor, &patient, &1),
        Err(Ok(WalletError::Overflow.into()))
    );
}

#[test]
fn fund_fails_when_the_sponsor_lacks_the_tokens() {
    let s = setup();
    let patient = s.patient();
    let sponsor = s.sponsor(USDC);
    assert!(s.wallet.try_fund(&sponsor, &patient, &(2 * USDC)).is_err());
    assert_eq!(s.wallet.balance(&patient), 0);
}

#[test]
fn fund_requires_the_sponsor() {
    let s = setup();
    let patient = s.patient();
    let sponsor = s.sponsor(USDC);
    let result = s
        .wallet
        .mock_auths(&[MockAuth {
            address: &patient,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name: "fund",
                args: (sponsor.clone(), patient.clone(), USDC).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_fund(&sponsor, &patient, &USDC);
    assert_auth_failure(result);
    assert_eq!(s.token.balance(&sponsor), USDC);
}

#[test]
fn tokens_sent_straight_to_the_wallet_credit_no_patient() {
    let s = setup();
    let patient = s.patient();
    s.usdc.mint(&s.wallet.address, &(5 * USDC));
    assert_eq!(s.wallet.balance(&patient), 0);
}
