extern crate std;

use super::*;
use soroban_sdk::{testutils::Address as _, Env};

#[test]
fn constructor_stores_the_admin() {
    let env = Env::default();
    let admin = Address::generate(&env);

    let id = env.register(Registry, (admin.clone(),));
    let registry = RegistryClient::new(&env, &id);

    assert_eq!(registry.admin(), admin);
}
