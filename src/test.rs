#![cfg(test)]

use super::*;
use soroban_sdk::{
    testutils::{Address as _, Ledger as _},
    token, Address, BytesN, Env,
};

const NOW: u64 = 1_800_000_000; // fixed ledger time for deterministic tests
const XLM: i128 = 10_000_000; // stroops per XLM

struct Fixture {
    env: Env,
    client: ProofEscrowClient<'static>,
    token_client: token::Client<'static>,
    buyer: Address,
    seller: Address,
    verifier: Address,
}

fn setup() -> Fixture {
    let env = Env::default();
    env.mock_all_auths();
    env.ledger().set_timestamp(NOW);

    let admin = Address::generate(&env);
    let buyer = Address::generate(&env);
    let seller = Address::generate(&env);
    let verifier = Address::generate(&env);

    // A real Stellar Asset Contract stands in for the native XLM SAC.
    let sac = env.register_stellar_asset_contract_v2(admin.clone());
    let token_client = token::Client::new(&env, &sac.address());
    token::StellarAssetClient::new(&env, &sac.address()).mint(&buyer, &(1_000 * XLM));

    let contract_id = env.register(ProofEscrow, (&admin, &sac.address()));
    let client = ProofEscrowClient::new(&env, &contract_id);

    Fixture {
        env,
        client,
        token_client,
        buyer,
        seller,
        verifier,
    }
}

fn hash(env: &Env, byte: u8) -> BytesN<32> {
    BytesN::from_array(env, &[byte; 32])
}

fn create(f: &Fixture, amount: i128) -> u64 {
    f.client.create_escrow(
        &f.buyer,
        &f.seller,
        &f.verifier,
        &amount,
        &hash(&f.env, 0xAA),
        &(NOW + 3_600),
    )
}

#[test]
fn pass_pays_seller() {
    let f = setup();
    let buyer_before = f.token_client.balance(&f.buyer);
    let id = create(&f, 25 * XLM);
    assert_eq!(id, 1);
    assert_eq!(f.token_client.balance(&f.buyer), buyer_before - 25 * XLM);
    assert_eq!(f.token_client.balance(&f.seller), 0);

    let escrow = f.client.get_escrow(&id);
    assert_eq!(escrow.status, Status::Open);
    assert_eq!(escrow.amount, 25 * XLM);

    f.client.attest(&f.verifier, &id, &hash(&f.env, 0xBB), &true);
    assert_eq!(f.token_client.balance(&f.seller), 25 * XLM);
    assert_eq!(f.token_client.balance(&f.buyer), buyer_before - 25 * XLM);
    let escrow = f.client.get_escrow(&id);
    assert_eq!(escrow.status, Status::Paid);
    assert_eq!(escrow.report_hash, hash(&f.env, 0xBB));
}

#[test]
fn fail_refunds_buyer() {
    let f = setup();
    let buyer_before = f.token_client.balance(&f.buyer);
    let id = create(&f, 10 * XLM);
    f.client.attest(&f.verifier, &id, &hash(&f.env, 0xCC), &false);
    assert_eq!(f.token_client.balance(&f.buyer), buyer_before);
    assert_eq!(f.token_client.balance(&f.seller), 0);
    assert_eq!(f.client.get_escrow(&id).status, Status::Refunded);
}

#[test]
fn timeout_refunds_buyer_and_blocks_late_attest() {
    let f = setup();
    let buyer_before = f.token_client.balance(&f.buyer);
    let id = create(&f, 7 * XLM);

    // Too early: timeout must fail.
    assert!(f.client.try_claim_timeout(&id).is_err());

    // Move past the deadline: attest is now too late, timeout settles.
    f.env.ledger().set_timestamp(NOW + 3_601);
    assert!(f
        .client
        .try_attest(&f.verifier, &id, &hash(&f.env, 0xDD), &true)
        .is_err());
    f.client.claim_timeout(&id);
    assert_eq!(f.token_client.balance(&f.buyer), buyer_before);
    assert_eq!(f.token_client.balance(&f.seller), 0);
    assert_eq!(f.client.get_escrow(&id).status, Status::Expired);
}

#[test]
fn double_settle_is_impossible() {
    let f = setup();
    let id = create(&f, 5 * XLM);
    f.client.attest(&f.verifier, &id, &hash(&f.env, 0x01), &true);
    // Second attest, and a later timeout claim, both fail; seller paid once.
    assert!(f
        .client
        .try_attest(&f.verifier, &id, &hash(&f.env, 0x02), &true)
        .is_err());
    f.env.ledger().set_timestamp(NOW + 7_200);
    assert!(f.client.try_claim_timeout(&id).is_err());
    assert_eq!(f.token_client.balance(&f.seller), 5 * XLM);
}

#[test]
fn wrong_verifier_cannot_attest() {
    let f = setup();
    let impostor = Address::generate(&f.env);
    let id = create(&f, 5 * XLM);
    assert!(f
        .client
        .try_attest(&impostor, &id, &hash(&f.env, 0x03), &true)
        .is_err());
    assert_eq!(f.client.get_escrow(&id).status, Status::Open);
    assert_eq!(f.token_client.balance(&f.seller), 0);
}

#[test]
fn create_validation() {
    let f = setup();
    let h = hash(&f.env, 0xAA);
    // Zero / negative amount.
    assert!(f
        .client
        .try_create_escrow(&f.buyer, &f.seller, &f.verifier, &0, &h, &(NOW + 60))
        .is_err());
    assert!(f
        .client
        .try_create_escrow(&f.buyer, &f.seller, &f.verifier, &-1, &h, &(NOW + 60))
        .is_err());
    // Past deadline, and deadline beyond the 90-day cap.
    assert!(f
        .client
        .try_create_escrow(&f.buyer, &f.seller, &f.verifier, &XLM, &h, &NOW)
        .is_err());
    assert!(f
        .client
        .try_create_escrow(
            &f.buyer,
            &f.seller,
            &f.verifier,
            &XLM,
            &h,
            &(NOW + 91 * 24 * 60 * 60)
        )
        .is_err());
    // Parties must be distinct (buyer == seller, seller == verifier).
    assert!(f
        .client
        .try_create_escrow(&f.buyer, &f.buyer, &f.verifier, &XLM, &h, &(NOW + 60))
        .is_err());
    assert!(f
        .client
        .try_create_escrow(&f.buyer, &f.seller, &f.seller, &XLM, &h, &(NOW + 60))
        .is_err());
    // Zero evidence hash.
    assert!(f
        .client
        .try_create_escrow(
            &f.buyer,
            &f.seller,
            &f.verifier,
            &XLM,
            &hash(&f.env, 0),
            &(NOW + 60)
        )
        .is_err());
    // Nothing was locked by any rejected call.
    assert_eq!(f.token_client.balance(&f.buyer), 1_000 * XLM);
    assert_eq!(f.client.next_id(), 1);
}

#[test]
fn unknown_escrow_errors() {
    let f = setup();
    assert!(f.client.try_get_escrow(&999).is_err());
    assert!(f.client.try_claim_timeout(&999).is_err());
    assert!(f
        .client
        .try_attest(&f.verifier, &999, &hash(&f.env, 0x04), &true)
        .is_err());
}

#[test]
fn escrows_are_independent() {
    let f = setup();
    let id1 = create(&f, 3 * XLM);
    let id2 = create(&f, 4 * XLM);
    assert_eq!((id1, id2), (1, 2));
    assert_eq!(f.client.next_id(), 3);

    f.client.attest(&f.verifier, &id1, &hash(&f.env, 0x05), &true);
    f.client.attest(&f.verifier, &id2, &hash(&f.env, 0x06), &false);
    assert_eq!(f.token_client.balance(&f.seller), 3 * XLM);
    assert_eq!(f.token_client.balance(&f.buyer), 1_000 * XLM - 3 * XLM);
}
