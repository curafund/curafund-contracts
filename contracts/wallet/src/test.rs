extern crate std;

use super::*;
use soroban_sdk::{testutils::Address as _, Env};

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
