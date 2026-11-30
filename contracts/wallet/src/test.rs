extern crate std;

use super::*;
use curafund_registry::{Registry, RegistryClient as RegistryAdminClient};
use curafund_types::{PendingUpgrade, Service, UPGRADE_DELAY_LEDGERS};
use soroban_sdk::{
    testutils::{Address as _, Events as _, Ledger as _, MockAuth, MockAuthInvoke},
    token::{StellarAssetClient, TokenClient},
    vec,
    xdr::ScErrorType,
    Bytes, BytesN, Env, Error, Event as _, IntoVal, Symbol,
};

/// 1 USDC in the asset's smallest unit (7 decimals).
const USDC: i128 = 10_000_000;

/// "Now" in every test: 2 March 2026, 09:00 UTC.
const NOW: u64 = 1_772_442_000;
/// 1 January 2027, 00:00 UTC.
const NEW_YEAR_2027: u64 = 1_798_761_600;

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
    registry: RegistryAdminClient<'static>,
    clinic: Address,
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
    let clinic = Address::generate(&env);
    registry.add_clinic(&clinic, &BytesN::from_array(&env, &[1; 32]));
    env.ledger().set_timestamp(NOW);

    let usdc_sac = env.register_stellar_asset_contract_v2(Address::generate(&env));
    let usdc = StellarAssetClient::new(&env, &usdc_sac.address());
    let token = TokenClient::new(&env, &usdc_sac.address());

    let wallet_id = env.register(Wallet, (admin.clone(), registry_id, usdc_sac.address()));
    let wallet = WalletClient::new(&env, &wallet_id);

    Setup {
        env,
        registry,
        clinic,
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

/// What a `try_` call on the wallet client returns.
type TryResult<T> = Result<Result<T, Error>, Result<Error, soroban_sdk::InvokeError>>;

fn consult(env: &Env) -> Symbol {
    Symbol::new(env, "consult")
}

fn receipt(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

impl Setup {
    /// The default clinic requests a consultation for `patient`.
    fn request_consult(&self, patient: &Address) -> u64 {
        self.wallet.request_claim(
            &self.clinic,
            patient,
            &consult(&self.env),
            &receipt(&self.env, 9),
        )
    }

    fn try_request(&self, clinic: &Address, patient: &Address, service: &Symbol) -> TryResult<u64> {
        self.wallet
            .try_request_claim(clinic, patient, service, &receipt(&self.env, 9))
    }
}

#[test]
fn request_claim_records_a_pending_claim_at_the_plan_price() {
    let s = setup();
    let patient = s.patient();

    let id = s.request_consult(&patient);

    assert_eq!(s.env.auths()[0].0, s.clinic);
    assert_eq!(id, 1);
    assert_eq!(
        s.wallet.claim(&id),
        Some(Claim {
            id,
            patient: patient.clone(),
            clinic: s.clinic.clone(),
            plan_id: basic(&s.env),
            service: consult(&s.env),
            amount: 5 * USDC,
            receipt_hash: receipt(&s.env, 9),
            year: 2026,
            requested_at: NOW,
            status: ClaimStatus::Pending,
        })
    );
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 1);
    assert_eq!(s.wallet.claim(&2), None);
}

#[test]
fn request_claim_numbers_claims_from_one() {
    let s = setup();
    let patient = s.patient();
    assert_eq!(s.request_consult(&patient), 1);
    assert_eq!(s.request_consult(&patient), 2);
    assert_eq!(s.request_consult(&s.patient()), 3);
}

#[test]
fn request_claim_needs_no_balance() {
    let s = setup();
    let patient = s.patient();
    s.request_consult(&patient);
    assert_eq!(s.wallet.balance(&patient), 0);
}

#[test]
fn request_claim_emits_claim_requested() {
    let s = setup();
    let patient = s.patient();
    s.request_consult(&patient);

    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![ClaimRequested {
            claim_id: 1,
            patient,
            clinic: s.clinic.clone(),
            service: consult(&s.env),
            amount: 5 * USDC
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
}

#[test]
fn request_claim_rejects_an_unregistered_clinic() {
    let s = setup();
    let patient = s.patient();
    let impostor = Address::generate(&s.env);
    assert_eq!(
        s.try_request(&impostor, &patient, &consult(&s.env)),
        Err(Ok(WalletError::NotClinic.into()))
    );
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 0);
}

#[test]
fn request_claim_rejects_a_removed_clinic() {
    let s = setup();
    let patient = s.patient();
    s.registry.remove_clinic(&s.clinic);
    assert_eq!(
        s.try_request(&s.clinic, &patient, &consult(&s.env)),
        Err(Ok(WalletError::NotClinic.into()))
    );
}

#[test]
fn request_claim_rejects_a_patient_who_is_not_enrolled() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    assert_eq!(
        s.try_request(&s.clinic, &stranger, &consult(&s.env)),
        Err(Ok(WalletError::NotEnrolled.into()))
    );
}

#[test]
fn request_claim_rejects_a_service_outside_the_plan() {
    let s = setup();
    let patient = s.patient();
    assert_eq!(
        s.try_request(&s.clinic, &patient, &Symbol::new(&s.env, "xray")),
        Err(Ok(WalletError::ServiceNotCovered.into()))
    );
}

#[test]
fn request_claim_stops_at_the_yearly_limit() {
    let s = setup();
    let patient = s.patient();
    for _ in 0..6 {
        s.request_consult(&patient);
    }

    assert_eq!(
        s.try_request(&s.clinic, &patient, &consult(&s.env)),
        Err(Ok(WalletError::YearlyLimitReached.into()))
    );
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 6);
    // Other services and other patients have their own limits.
    assert!(s
        .try_request(&s.clinic, &patient, &Symbol::new(&s.env, "malaria_test"))
        .is_ok());
    s.request_consult(&s.patient());
}

#[test]
fn the_yearly_limit_resets_on_new_year_utc() {
    let s = setup();
    let patient = s.patient();
    for _ in 0..6 {
        s.request_consult(&patient);
    }
    s.env.ledger().set_timestamp(NEW_YEAR_2027 - 1);
    assert_eq!(
        s.try_request(&s.clinic, &patient, &consult(&s.env)),
        Err(Ok(WalletError::YearlyLimitReached.into()))
    );

    s.env.ledger().set_timestamp(NEW_YEAR_2027);
    let id = s.request_consult(&patient);

    assert_eq!(s.wallet.claim(&id).unwrap().year, 2027);
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2027), 1);
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 6);
}

#[test]
fn request_claim_requires_the_clinic() {
    let s = setup();
    let patient = s.patient();
    let args = (
        s.clinic.clone(),
        patient.clone(),
        consult(&s.env),
        receipt(&s.env, 9),
    )
        .into_val(&s.env);
    let result = s
        .wallet
        .mock_auths(&[MockAuth {
            address: &patient,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name: "request_claim",
                args,
                sub_invokes: &[],
            },
        }])
        .try_request_claim(&s.clinic, &patient, &consult(&s.env), &receipt(&s.env, 9));
    assert_auth_failure(result);
    assert_eq!(s.wallet.claim(&1), None);
}

impl Setup {
    /// A patient enrolled on `basic` with `amount` already funded.
    fn funded_patient(&self, amount: i128) -> Address {
        let patient = self.patient();
        self.wallet.fund(&self.sponsor(amount), &patient, &amount);
        patient
    }
}

#[test]
fn approve_claim_pays_the_clinic_from_the_patient_balance() {
    let s = setup();
    let patient = s.funded_patient(12 * USDC);
    let id = s.request_consult(&patient);

    s.wallet.approve_claim(&patient, &id);

    assert_eq!(s.env.auths()[0].0, patient);
    assert_eq!(s.wallet.balance(&patient), 7 * USDC);
    assert_eq!(s.token.balance(&s.clinic), 5 * USDC);
    assert_eq!(s.token.balance(&s.wallet.address), 7 * USDC);
    assert_eq!(s.wallet.claim(&id).unwrap().status, ClaimStatus::Paid);
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 1);
}

#[test]
fn approve_claim_can_spend_the_whole_balance() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);

    s.wallet.approve_claim(&patient, &id);

    assert_eq!(s.wallet.balance(&patient), 0);
}

#[test]
fn approve_claim_emits_claim_paid() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);
    s.wallet.approve_claim(&patient, &id);

    let events = s.env.events().all().filter_by_contract(&s.wallet.address);
    assert_eq!(
        events,
        std::vec![ClaimPaid {
            claim_id: id,
            clinic: s.clinic.clone(),
            amount: 5 * USDC
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
}

#[test]
fn approve_claim_rejects_an_unknown_claim() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    assert_eq!(
        s.wallet.try_approve_claim(&patient, &7),
        Err(Ok(WalletError::ClaimNotFound.into()))
    );
}

#[test]
fn approve_claim_rejects_another_patients_claim() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let other = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);

    assert_eq!(
        s.wallet.try_approve_claim(&other, &id),
        Err(Ok(WalletError::NotClaimPatient.into()))
    );
    assert_eq!(s.wallet.balance(&other), 5 * USDC);
    assert_eq!(s.wallet.claim(&id).unwrap().status, ClaimStatus::Pending);
}

#[test]
fn approve_claim_pays_only_once() {
    let s = setup();
    let patient = s.funded_patient(20 * USDC);
    let id = s.request_consult(&patient);
    s.wallet.approve_claim(&patient, &id);

    assert_eq!(
        s.wallet.try_approve_claim(&patient, &id),
        Err(Ok(WalletError::NotPending.into()))
    );
    assert_eq!(s.wallet.balance(&patient), 15 * USDC);
    assert_eq!(s.token.balance(&s.clinic), 5 * USDC);
}

#[test]
fn approve_claim_refuses_to_pay_a_removed_clinic() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);
    s.registry.remove_clinic(&s.clinic);

    assert_eq!(
        s.wallet.try_approve_claim(&patient, &id),
        Err(Ok(WalletError::NotClinic.into()))
    );
    assert_eq!(s.wallet.balance(&patient), 5 * USDC);
}

#[test]
fn approve_claim_rejects_a_short_balance() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC - 1);
    let id = s.request_consult(&patient);

    assert_eq!(
        s.wallet.try_approve_claim(&patient, &id),
        Err(Ok(WalletError::InsufficientBalance.into()))
    );
    assert_eq!(s.wallet.claim(&id).unwrap().status, ClaimStatus::Pending);

    // Topping up lets the same claim be approved.
    s.wallet.fund(&s.sponsor(1), &patient, &1);
    s.wallet.approve_claim(&patient, &id);
    assert_eq!(s.token.balance(&s.clinic), 5 * USDC);
}

#[test]
fn approve_claim_requires_the_patient() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);
    let result = s
        .wallet
        .mock_auths(&[MockAuth {
            address: &s.clinic,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name: "approve_claim",
                args: (patient.clone(), id).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_approve_claim(&patient, &id);
    assert_auth_failure(result);
    assert_eq!(s.wallet.claim(&id).unwrap().status, ClaimStatus::Pending);
}

#[test]
fn reject_claim_pays_nothing_and_frees_the_yearly_slot() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);

    s.wallet.reject_claim(&patient, &id);

    assert_eq!(s.env.auths()[0].0, patient);
    assert_eq!(s.wallet.claim(&id).unwrap().status, ClaimStatus::Rejected);
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 0);
    assert_eq!(s.wallet.balance(&patient), 5 * USDC);
    assert_eq!(s.token.balance(&s.clinic), 0);
}

#[test]
fn reject_claim_emits_claim_rejected() {
    let s = setup();
    let patient = s.patient();
    let id = s.request_consult(&patient);
    s.wallet.reject_claim(&patient, &id);

    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![ClaimRejected { claim_id: id }.to_xdr(&s.env, &s.wallet.address)]
    );
}

#[test]
fn a_rejected_claim_lets_the_clinic_ask_again_at_the_limit() {
    let s = setup();
    let patient = s.patient();
    for _ in 0..6 {
        s.request_consult(&patient);
    }
    s.wallet.reject_claim(&patient, &6);

    assert_eq!(s.request_consult(&patient), 7);
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 6);
}

#[test]
fn reject_claim_frees_the_slot_of_the_year_it_was_requested_in() {
    let s = setup();
    let patient = s.patient();
    let id = s.request_consult(&patient);
    s.env.ledger().set_timestamp(NEW_YEAR_2027);
    s.request_consult(&patient);

    s.wallet.reject_claim(&patient, &id);

    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 0);
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2027), 1);
}

#[test]
fn reject_claim_rejects_an_unknown_claim() {
    let s = setup();
    let patient = s.patient();
    assert_eq!(
        s.wallet.try_reject_claim(&patient, &1),
        Err(Ok(WalletError::ClaimNotFound.into()))
    );
}

#[test]
fn reject_claim_rejects_another_patients_claim() {
    let s = setup();
    let patient = s.patient();
    let id = s.request_consult(&patient);
    assert_eq!(
        s.wallet.try_reject_claim(&s.patient(), &id),
        Err(Ok(WalletError::NotClaimPatient.into()))
    );
}

#[test]
fn reject_claim_rejects_a_decided_claim() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let paid = s.request_consult(&patient);
    s.wallet.approve_claim(&patient, &paid);
    let rejected = s.request_consult(&patient);
    s.wallet.reject_claim(&patient, &rejected);

    for id in [paid, rejected] {
        assert_eq!(
            s.wallet.try_reject_claim(&patient, &id),
            Err(Ok(WalletError::NotPending.into()))
        );
    }
    assert_eq!(
        s.wallet.try_approve_claim(&patient, &rejected),
        Err(Ok(WalletError::NotPending.into()))
    );
    assert_eq!(s.wallet.usage(&patient, &consult(&s.env), &2026), 1);
}

#[test]
fn reject_claim_requires_the_patient() {
    let s = setup();
    let patient = s.patient();
    let id = s.request_consult(&patient);
    let result = s
        .wallet
        .mock_auths(&[MockAuth {
            address: &s.clinic,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name: "reject_claim",
                args: (patient.clone(), id).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_reject_claim(&patient, &id);
    assert_auth_failure(result);
    assert_eq!(s.wallet.claim(&id).unwrap().status, ClaimStatus::Pending);
}

#[test]
fn withdraw_returns_tokens_to_the_patient() {
    let s = setup();
    let patient = s.funded_patient(10 * USDC);

    s.wallet.withdraw(&patient, &(4 * USDC));

    assert_eq!(s.env.auths()[0].0, patient);
    assert_eq!(s.wallet.balance(&patient), 6 * USDC);
    assert_eq!(s.token.balance(&patient), 4 * USDC);
    assert_eq!(s.token.balance(&s.wallet.address), 6 * USDC);
}

#[test]
fn withdraw_can_empty_the_balance() {
    let s = setup();
    let patient = s.funded_patient(10 * USDC);
    s.wallet.withdraw(&patient, &(10 * USDC));
    assert_eq!(s.wallet.balance(&patient), 0);
    assert_eq!(s.token.balance(&patient), 10 * USDC);
}

#[test]
fn withdraw_emits_withdrawn() {
    let s = setup();
    let patient = s.funded_patient(10 * USDC);
    s.wallet.withdraw(&patient, &USDC);

    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![Withdrawn {
            patient,
            amount: USDC
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
}

#[test]
fn withdraw_rejects_a_zero_or_negative_amount() {
    let s = setup();
    let patient = s.funded_patient(USDC);
    for amount in [0, -1] {
        assert_eq!(
            s.wallet.try_withdraw(&patient, &amount),
            Err(Ok(WalletError::InvalidAmount.into()))
        );
    }
}

#[test]
fn withdraw_rejects_a_patient_who_is_not_enrolled() {
    let s = setup();
    assert_eq!(
        s.wallet.try_withdraw(&Address::generate(&s.env), &1),
        Err(Ok(WalletError::NotEnrolled.into()))
    );
}

#[test]
fn withdraw_rejects_more_than_the_balance() {
    let s = setup();
    let patient = s.funded_patient(USDC);
    // Another patient's money in the same wallet is out of reach.
    s.funded_patient(50 * USDC);
    assert_eq!(
        s.wallet.try_withdraw(&patient, &(USDC + 1)),
        Err(Ok(WalletError::InsufficientBalance.into()))
    );
    assert_eq!(s.wallet.balance(&patient), USDC);
}

#[test]
fn withdraw_requires_the_patient() {
    let s = setup();
    let patient = s.funded_patient(USDC);
    let thief = Address::generate(&s.env);
    let result = s
        .wallet
        .mock_auths(&[MockAuth {
            address: &thief,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name: "withdraw",
                args: (patient.clone(), USDC).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_withdraw(&patient, &USDC);
    assert_auth_failure(result);
    assert_eq!(s.wallet.balance(&patient), USDC);
}

#[test]
fn pause_and_unpause_flip_the_flag_and_emit_events() {
    let s = setup();
    let admin = s.wallet.admin();
    assert!(!s.wallet.is_paused());

    s.wallet.pause();
    assert_eq!(s.env.auths()[0].0, admin);
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![Paused {
            admin: admin.clone()
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
    assert!(s.wallet.is_paused());

    s.wallet.unpause();
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![Unpaused { admin }.to_xdr(&s.env, &s.wallet.address)]
    );
    assert!(!s.wallet.is_paused());
}

#[test]
fn a_paused_wallet_refuses_funding_claims_and_approvals() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);
    let sponsor = s.sponsor(USDC);
    s.wallet.pause();

    assert_eq!(
        s.wallet.try_fund(&sponsor, &patient, &USDC),
        Err(Ok(WalletError::Paused.into()))
    );
    assert_eq!(
        s.try_request(&s.clinic, &patient, &consult(&s.env)),
        Err(Ok(WalletError::Paused.into()))
    );
    assert_eq!(
        s.wallet.try_approve_claim(&patient, &id),
        Err(Ok(WalletError::Paused.into()))
    );

    s.wallet.unpause();
    s.wallet.approve_claim(&patient, &id);
    assert_eq!(s.token.balance(&s.clinic), 5 * USDC);
}

#[test]
fn a_paused_wallet_still_lets_patients_reject_and_withdraw() {
    let s = setup();
    let patient = s.funded_patient(5 * USDC);
    let id = s.request_consult(&patient);
    s.wallet.pause();

    s.wallet.reject_claim(&patient, &id);
    s.wallet.withdraw(&patient, &(5 * USDC));

    assert_eq!(s.wallet.claim(&id).unwrap().status, ClaimStatus::Rejected);
    assert_eq!(s.token.balance(&patient), 5 * USDC);
}

#[test]
fn pause_and_unpause_require_the_admin() {
    let s = setup();
    let stranger = Address::generate(&s.env);
    for fn_name in ["pause", "unpause"] {
        let auths = [MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name,
                args: ().into_val(&s.env),
                sub_invokes: &[],
            },
        }];
        let client = s.wallet.mock_auths(&auths);
        if fn_name == "pause" {
            assert_auth_failure(client.try_pause());
        } else {
            assert_auth_failure(client.try_unpause());
        }
    }
    assert!(!s.wallet.is_paused());
}

/// The wallet wasm as built at M0, used as an upgrade target.
const M0_WALLET_WASM: &[u8] = include_bytes!("../../../testdata/m0_wallet.wasm");

#[test]
fn transfer_admin_needs_both_admins_and_moves_the_role() {
    let s = setup();
    let admin = s.wallet.admin();
    let new_admin = Address::generate(&s.env);

    s.wallet.transfer_admin(&new_admin);

    let signers: std::vec::Vec<Address> = s.env.auths().into_iter().map(|auth| auth.0).collect();
    assert!(signers.contains(&admin) && signers.contains(&new_admin));
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![AdminTransferred {
            new_admin: new_admin.clone()
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
    assert_eq!(s.wallet.admin(), new_admin);
}

#[test]
fn transfer_admin_requires_the_current_admin() {
    let s = setup();
    let admin = s.wallet.admin();
    let new_admin = Address::generate(&s.env);
    let result = s
        .wallet
        .mock_auths(&[MockAuth {
            address: &new_admin,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name: "transfer_admin",
                args: (new_admin.clone(),).into_val(&s.env),
                sub_invokes: &[],
            },
        }])
        .try_transfer_admin(&new_admin);
    assert_auth_failure(result);
    assert_eq!(s.wallet.admin(), admin);
}

#[test]
fn an_upgrade_runs_only_after_its_delay_and_keeps_the_state() {
    let s = setup();
    let admin = s.wallet.admin();
    s.env.ledger().set_sequence_number(1_000);
    let hash = s
        .env
        .deployer()
        .upload_contract_wasm(Bytes::from_slice(&s.env, M0_WALLET_WASM));

    s.wallet.propose_upgrade(&hash);
    let executable_at_ledger = 1_000 + UPGRADE_DELAY_LEDGERS;
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![UpgradeProposed {
            wasm_hash: hash.clone(),
            executable_at_ledger
        }
        .to_xdr(&s.env, &s.wallet.address)]
    );
    assert_eq!(
        s.wallet.pending_upgrade(),
        Some(PendingUpgrade {
            wasm_hash: hash.clone(),
            executable_at_ledger
        })
    );

    s.env.ledger().set_sequence_number(executable_at_ledger - 1);
    assert_eq!(
        s.wallet.try_execute_upgrade(),
        Err(Ok(WalletError::UpgradeDelayNotElapsed.into()))
    );

    s.env.ledger().set_sequence_number(executable_at_ledger);
    s.wallet.execute_upgrade();
    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![UpgradeExecuted { wasm_hash: hash }.to_xdr(&s.env, &s.wallet.address)]
    );
    // The upgraded (M0) code still serves the stored configuration.
    assert_eq!(s.wallet.admin(), admin);
    assert_eq!(s.wallet.asset(), s.token.address);
}

#[test]
fn execute_upgrade_without_a_proposal_fails() {
    let s = setup();
    assert_eq!(
        s.wallet.try_execute_upgrade(),
        Err(Ok(WalletError::UpgradeNotProposed.into()))
    );
}

#[test]
fn cancel_upgrade_clears_the_proposal() {
    let s = setup();
    let hash = BytesN::from_array(&s.env, &[7; 32]);
    s.wallet.propose_upgrade(&hash);

    s.wallet.cancel_upgrade();

    assert_eq!(
        s.env.events().all().filter_by_contract(&s.wallet.address),
        std::vec![UpgradeCancelled { wasm_hash: hash }.to_xdr(&s.env, &s.wallet.address)]
    );
    assert_eq!(s.wallet.pending_upgrade(), None);
    assert_eq!(
        s.wallet.try_cancel_upgrade(),
        Err(Ok(WalletError::UpgradeNotProposed.into()))
    );
}

#[test]
fn upgrade_functions_require_the_admin() {
    let s = setup();
    let hash = BytesN::from_array(&s.env, &[7; 32]);
    s.wallet.propose_upgrade(&hash);
    let stranger = Address::generate(&s.env);
    for fn_name in ["propose_upgrade", "execute_upgrade", "cancel_upgrade"] {
        let args = if fn_name == "propose_upgrade" {
            (hash.clone(),).into_val(&s.env)
        } else {
            ().into_val(&s.env)
        };
        let auths = [MockAuth {
            address: &stranger,
            invoke: &MockAuthInvoke {
                contract: &s.wallet.address,
                fn_name,
                args,
                sub_invokes: &[],
            },
        }];
        let client = s.wallet.mock_auths(&auths);
        match fn_name {
            "propose_upgrade" => assert_auth_failure(client.try_propose_upgrade(&hash)),
            "execute_upgrade" => assert_auth_failure(client.try_execute_upgrade()),
            _ => assert_auth_failure(client.try_cancel_upgrade()),
        }
    }
    assert!(s.wallet.pending_upgrade().is_some());
}

impl Setup {
    /// Asserts the wallet holds exactly the sum of the tracked balances of
    /// `patients`, so no money is created, lost or reachable twice.
    fn assert_conserved(&self, patients: &[&Address]) {
        let tracked: i128 = patients.iter().map(|p| self.wallet.balance(p)).sum();
        assert_eq!(self.token.balance(&self.wallet.address), tracked);
    }
}

#[test]
fn balances_are_conserved_across_a_year_of_care() {
    let s = setup();
    let second_clinic = Address::generate(&s.env);
    s.registry
        .add_clinic(&second_clinic, &BytesN::from_array(&s.env, &[2; 32]));
    let ada = s.patient();
    let bayo = s.patient();
    let aunt_abroad = s.sponsor(100 * USDC);
    let employer = s.sponsor(100 * USDC);
    let all_money = 200 * USDC;
    let everyone = [&ada, &bayo];

    s.wallet.fund(&aunt_abroad, &ada, &(30 * USDC));
    s.wallet.fund(&employer, &ada, &(10 * USDC));
    s.wallet.fund(&employer, &bayo, &(8 * USDC));
    s.assert_conserved(&everyone);

    // Ada: two consultations paid, one malaria test paid at the second
    // clinic, one consultation rejected.
    let first = s.request_consult(&ada);
    s.wallet.approve_claim(&ada, &first);
    let second = s.request_consult(&ada);
    s.wallet.approve_claim(&ada, &second);
    let malaria = Symbol::new(&s.env, "malaria_test");
    let test = s
        .wallet
        .request_claim(&second_clinic, &ada, &malaria, &receipt(&s.env, 3));
    s.wallet.approve_claim(&ada, &test);
    let unwanted = s.request_consult(&ada);
    s.wallet.reject_claim(&ada, &unwanted);
    s.assert_conserved(&everyone);

    // Bayo: one claim paid, one too expensive for the balance left, then a
    // withdrawal of the rest.
    let visit = s.request_consult(&bayo);
    s.wallet.approve_claim(&bayo, &visit);
    let short = s.request_consult(&bayo);
    assert_eq!(
        s.wallet.try_approve_claim(&bayo, &short),
        Err(Ok(WalletError::InsufficientBalance.into()))
    );
    s.wallet.withdraw(&bayo, &(3 * USDC));
    s.assert_conserved(&everyone);

    assert_eq!(s.wallet.balance(&ada), 40 * USDC - 12 * USDC);
    assert_eq!(s.wallet.balance(&bayo), 0);
    assert_eq!(s.token.balance(&s.clinic), 15 * USDC);
    assert_eq!(s.token.balance(&second_clinic), 2 * USDC);
    assert_eq!(s.wallet.usage(&ada, &consult(&s.env), &2026), 2);
    assert_eq!(s.wallet.usage(&ada, &malaria, &2026), 1);
    assert_eq!(s.wallet.usage(&bayo, &consult(&s.env), &2026), 2);

    // Every unit of USDC is still somewhere.
    let outside: i128 = [&aunt_abroad, &employer, &s.clinic, &second_clinic, &bayo]
        .iter()
        .map(|holder| s.token.balance(holder))
        .sum();
    assert_eq!(outside + s.token.balance(&s.wallet.address), all_money);
}
