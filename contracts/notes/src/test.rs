#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger},
    token::{Client as TokenClient, StellarAssetClient},
    Address, Env, String,
};

// ─── Helper: deploy a mock native-XLM token and return both clients ───────────
fn create_token<'a>(
    env: &Env,
    admin: &Address,
) -> (Address, TokenClient<'a>, StellarAssetClient<'a>) {
    let contract_address = env.register_stellar_asset_contract_v2(admin.clone());
    let token = TokenClient::new(env, &contract_address.address());
    let sac = StellarAssetClient::new(env, &contract_address.address());
    (contract_address.address(), token, sac)
}

// ─── Helper: deploy and initialize the Stellaroid Earn contract ───────────────
fn setup(env: &Env) -> (Address, Address, Address, Address) {
    let contract_id = env.register(StellaroidEarn, ());
    let admin = Address::generate(env);
    let student = Address::generate(env);
    let reward_amount: i128 = 1_000_000; // 0.1 XLM in stroops

    let client = StellaroidEarnClient::new(env, &contract_id);

    env.mock_all_auths();
    client.initialize(&admin, &reward_amount);

    (contract_id, admin, student, Address::generate(env)) // last addr = employer
}

// ─────────────────────────────────────────────────────────────────────────────
// TEST 1 — Happy path
// A certificate is successfully registered AND the student receives an XLM reward
// ─────────────────────────────────────────────────────────────────────────────
#[test]
fn test_register_and_reward_student() {
    let env = Env::default();
    env.mock_all_auths();

    let (contract_id, admin, student, _employer) = setup(&env);
    let client = StellaroidEarnClient::new(&env, &contract_id);

    // Create a mock XLM token and fund the contract so it can pay rewards
    let (xlm_addr, _xlm_client, xlm_sac) = create_token(&env, &admin);
    xlm_sac.mint(&contract_id, &10_000_000); // give contract 1 XLM

    let cert_hash = String::from_str(&env, "abc123deadbeef");
    let title = String::from_str(&env, "BS Computer Science");
    let issuer = String::from_str(&env, "University of the Philippines");

    // Register the certificate on-chain
    client.register_certificate(
        &admin,
        &student,
        &cert_hash,
        &title,
        &issuer,
    );

    // Verify it exists and is owned by the correct student
    let cert = client.get_certificate(&cert_hash).expect("cert should exist");
    assert_eq!(cert.owner, student);
    assert!(!cert.rewarded, "should not be rewarded yet");

    // Record student balance before reward
    let token_client = TokenClient::new(&env, &xlm_addr);
    let balance_before = token_client.balance(&student);

    // Trigger reward — contract sends XLM to student
    client.reward_student(&cert_hash, &xlm_addr);

    let balance_after = token_client.balance(&student);
    assert_eq!(
        balance_after - balance_before,
        1_000_000,
        "student should receive exactly reward_amount stroops"
    );

    // Confirm the rewarded flag is now set
    let cert_updated = client
        .get_certificate(&cert_hash)
        .expect("cert should still exist");
    assert!(cert_updated.rewarded, "rewarded flag must be true after reward");
}

// ─────────────────────────────────────────────────────────────────────────────
// TEST 2 — Edge case
// A duplicate certificate registration is rejected with a panic
// ─────────────────────────────────────────────────────────────────────────────
#[test]
#[should_panic(expected = "duplicate certificate")]
fn test_duplicate_registration_is_rejected() {
    let env = Env::default();
    env.mock_all_auths();

    let (contract_id, admin, student, _) = setup(&env);
    let client = StellaroidEarnClient::new(&env, &contract_id);

    let cert_hash = String::from_str(&env, "unique_hash_001");
    let title = String::from_str(&env, "Full-Stack Bootcamp Certificate");
    let issuer = String::from_str(&env, "Zuitt Bootcamp");

    // First registration — must succeed
    client.register_certificate(&admin, &student, &cert_hash, &title, &issuer);

    // Second registration with the SAME hash — must panic
    client.register_certificate(&admin, &student, &cert_hash, &title, &issuer);
}

// ─────────────────────────────────────────────────────────────────────────────
// TEST 3 — State verification
// Contract storage correctly reflects the certificate owner and hash
// after a successful registration
// ─────────────────────────────────────────────────────────────────────────────
#[test]
fn test_storage_state_after_registration() {
    let env = Env::default();
    env.mock_all_auths();

    // Advance ledger timestamp so issued_at is non-zero and realistic
    env.ledger().with_mut(|l| {
        l.timestamp = 1_700_000_000;
    });

    let (contract_id, admin, student, _) = setup(&env);
    let client = StellaroidEarnClient::new(&env, &contract_id);

    let cert_hash = String::from_str(&env, "sha256_deadbeef_cafebabe");
    let title = String::from_str(&env, "Soroban Developer Certificate");
    let issuer = String::from_str(&env, "Stellar Bootcamp 2026");

    client.register_certificate(&admin, &student, &cert_hash, &title, &issuer);

    // Retrieve the stored record and assert every field matches what was submitted
    let cert = client
        .get_certificate(&cert_hash)
        .expect("certificate must be in storage");

    assert_eq!(cert.owner, student, "owner must match the student address");
    assert_eq!(cert.cert_hash, cert_hash, "stored hash must match input hash");
    assert_eq!(cert.title, title, "title must be stored as-is");
    assert_eq!(cert.issuer, issuer, "issuer must be stored as-is");
    assert_eq!(
        cert.issued_at, 1_700_000_000,
        "issued_at must reflect ledger timestamp at registration"
    );
    assert!(
        !cert.rewarded,
        "rewarded must be false immediately after registration"
    );

    // Also confirm verify_certificate returns true for the correct owner
    let is_valid = client.verify_certificate(&cert_hash, &student);
    assert!(is_valid, "verify_certificate must return true for the owner");

    // And false for an unrelated address
    let random = Address::generate(&env);
    let is_invalid = client.verify_certificate(&cert_hash, &random);
    assert!(
        !is_invalid,
        "verify_certificate must return false for a non-owner"
    );
}