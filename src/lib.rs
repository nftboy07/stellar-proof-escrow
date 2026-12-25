//! ProofEscrow — verification-gated agent payments on Stellar.
//!
//! A buyer (a person, or an autonomous agent acting for one) locks native
//! XLM in this contract to pay for a security check / audit / verification
//! task. The funds are not released on trust: an independent verifier
//! attests on-chain to the hash of the report it produced.
//!
//! * `attest(passed = true)`  -> the seller is paid.
//! * `attest(passed = false)` -> the buyer is refunded.
//! * nobody attests before the deadline -> anyone may call
//!   `claim_timeout`, which refunds the buyer.
//!
//! The escrow is bound to an `evidence_hash` (e.g. the SHA-256 of the
//! target codebase / scope document) chosen by the buyer at creation, and
//! the verifier's attestation is bound to a `report_hash`, so the payment
//! trail proves *what was checked* and *what was concluded* without
//! putting the report itself on-chain.
//!
//! Trust model (v1, stated plainly): the verifier is trusted to attest
//! honestly — this contract enforces the *payment* consequences of the
//! attestation, it cannot judge the report. The admin recorded at
//! construction has **no** fund-moving power in v1; there is no upgrade,
//! pause, or withdrawal path. Testnet deployment only for the hackathon.

#![no_std]

use soroban_sdk::{
    contract, contracterror, contractevent, contractimpl, contracttype, token, Address, BytesN,
    Env,
};

/// Ledgers per day at Stellar's ~5s ledger close time.
const DAY_IN_LEDGERS: u32 = 17_280;
/// Extend instance / escrow entries when fewer than ~7 days of TTL remain,
/// out to ~30 days, so an open escrow cannot be archived mid-flight.
const TTL_THRESHOLD: u32 = 7 * DAY_IN_LEDGERS;
const TTL_EXTEND_TO: u32 = 30 * DAY_IN_LEDGERS;
/// Longest an escrow may stay open (seconds). Bounds archival risk and
/// stops buyers locking funds effectively forever.
const MAX_DURATION_SECS: u64 = 90 * 24 * 60 * 60;

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    InvalidAmount = 1,
    DeadlineInPast = 2,
    DeadlineTooFar = 3,
    PartiesNotDistinct = 4,
    ZeroHash = 5,
    EscrowNotFound = 6,
    EscrowNotOpen = 7,
    WrongVerifier = 8,
    DeadlinePassed = 9,
    DeadlineNotReached = 10,
}

#[contracttype]
#[derive(Copy, Clone, Debug, Eq, PartialEq)]
pub enum Status {
    Open = 0,
    Paid = 1,
    Refunded = 2,
    Expired = 3,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Escrow {
    pub buyer: Address,
    pub seller: Address,
    pub verifier: Address,
    /// Amount locked, in stroops (1 XLM = 10_000_000 stroops).
    pub amount: i128,
    /// Hash of the evidence/scope the buyer wants checked.
    pub evidence_hash: BytesN<32>,
    /// Hash of the verifier's report; zero until attested.
    pub report_hash: BytesN<32>,
    /// Unix timestamp after which the buyer may reclaim via timeout.
    pub deadline: u64,
    pub status: Status,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Token,
    NextId,
    Escrow(u64),
}

#[contractevent]
pub struct EscrowCreated {
    #[topic]
    pub id: u64,
    pub buyer: Address,
    pub seller: Address,
    pub verifier: Address,
    pub amount: i128,
    pub evidence_hash: BytesN<32>,
    pub deadline: u64,
}

#[contractevent]
pub struct EscrowAttested {
    #[topic]
    pub id: u64,
    pub verifier: Address,
    pub report_hash: BytesN<32>,
    pub passed: bool,
    pub amount: i128,
}

#[contractevent]
pub struct EscrowTimedOut {
    #[topic]
    pub id: u64,
    pub buyer: Address,
    pub amount: i128,
}

#[contract]
pub struct ProofEscrow;

#[contractimpl]
impl ProofEscrow {
    /// `admin` is recorded for provenance only and has no fund-moving
    /// power in v1. `token` is the Stellar Asset Contract to escrow
    /// (the native XLM SAC on testnet/mainnet).
    pub fn __constructor(env: Env, admin: Address, token: Address) {
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(&DataKey::Token, &token);
        env.storage().instance().set(&DataKey::NextId, &1u64);
        Self::extend_instance_ttl(&env);
    }

    /// Lock `amount` stroops from `buyer` for a check of the evidence
    /// identified by `evidence_hash`, to be attested by `verifier`
    /// before `deadline` (unix seconds). Returns the new escrow id.
    /// The buyer must authorize; funds move buyer -> contract atomically.
    pub fn create_escrow(
        env: Env,
        buyer: Address,
        seller: Address,
        verifier: Address,
        amount: i128,
        evidence_hash: BytesN<32>,
        deadline: u64,
    ) -> Result<u64, Error> {
        buyer.require_auth();

        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let now = env.ledger().timestamp();
        if deadline <= now {
            return Err(Error::DeadlineInPast);
        }
        if deadline > now + MAX_DURATION_SECS {
            return Err(Error::DeadlineTooFar);
        }
        let contract = env.current_contract_address();
        if buyer == seller
            || buyer == verifier
            || seller == verifier
            || buyer == contract
            || seller == contract
            || verifier == contract
        {
            return Err(Error::PartiesNotDistinct);
        }
        if evidence_hash == BytesN::from_array(&env, &[0u8; 32]) {
            return Err(Error::ZeroHash);
        }

        let id: u64 = env
            .storage()
            .instance()
            .get(&DataKey::NextId)
            .unwrap_or(1);
        let escrow = Escrow {
            buyer: buyer.clone(),
            seller: seller.clone(),
            verifier: verifier.clone(),
            amount,
            evidence_hash: evidence_hash.clone(),
            report_hash: BytesN::from_array(&env, &[0u8; 32]),
            deadline,
            status: Status::Open,
        };

        // Effects before the token transfer; if the transfer fails the
        // whole invocation rolls back, so no unfunded escrow can exist.
        env.storage()
            .persistent()
            .set(&DataKey::Escrow(id), &escrow);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Escrow(id), TTL_THRESHOLD, TTL_EXTEND_TO);
        env.storage()
            .instance()
            .set(&DataKey::NextId, &(id + 1));
        Self::extend_instance_ttl(&env);

        Self::token_client(&env).transfer(&buyer, &contract, &amount);

        EscrowCreated {
            id,
            buyer,
            seller,
            verifier,
            amount,
            evidence_hash,
            deadline,
        }
        .publish(&env);
        Ok(id)
    }

    /// The named verifier attests to `report_hash`. Pass pays the seller,
    /// fail refunds the buyer. Callable once, only while open and only
    /// up to the deadline — after that the timeout path owns settlement.
    pub fn attest(
        env: Env,
        verifier: Address,
        id: u64,
        report_hash: BytesN<32>,
        passed: bool,
    ) -> Result<(), Error> {
        verifier.require_auth();

        let mut escrow = Self::load(&env, id)?;
        if escrow.verifier != verifier {
            return Err(Error::WrongVerifier);
        }
        if escrow.status != Status::Open {
            return Err(Error::EscrowNotOpen);
        }
        if env.ledger().timestamp() > escrow.deadline {
            return Err(Error::DeadlinePassed);
        }
        if report_hash == BytesN::from_array(&env, &[0u8; 32]) {
            return Err(Error::ZeroHash);
        }

        // Settle state first: a second attest / timeout can never pay twice.
        escrow.status = if passed {
            Status::Paid
        } else {
            Status::Refunded
        };
        escrow.report_hash = report_hash.clone();
        Self::save(&env, id, &escrow);

        let recipient = if passed {
            escrow.seller.clone()
        } else {
            escrow.buyer.clone()
        };
        Self::token_client(&env).transfer(
            &env.current_contract_address(),
            &recipient,
            &escrow.amount,
        );

        EscrowAttested {
            id,
            verifier,
            report_hash,
            passed,
            amount: escrow.amount,
        }
        .publish(&env);
        Ok(())
    }

    /// Permissionless timeout refund: after the deadline, anyone may
    /// trigger settlement, but funds can only ever go back to the buyer.
    pub fn claim_timeout(env: Env, id: u64) -> Result<(), Error> {
        let mut escrow = Self::load(&env, id)?;
        if escrow.status != Status::Open {
            return Err(Error::EscrowNotOpen);
        }
        if env.ledger().timestamp() <= escrow.deadline {
            return Err(Error::DeadlineNotReached);
        }

        escrow.status = Status::Expired;
        Self::save(&env, id, &escrow);

        Self::token_client(&env).transfer(
            &env.current_contract_address(),
            &escrow.buyer,
            &escrow.amount,
        );

        EscrowTimedOut {
            id,
            buyer: escrow.buyer.clone(),
            amount: escrow.amount,
        }
        .publish(&env);
        Ok(())
    }

    pub fn get_escrow(env: Env, id: u64) -> Result<Escrow, Error> {
        Self::load(&env, id)
    }

    pub fn admin(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Admin).unwrap()
    }

    pub fn token(env: Env) -> Address {
        env.storage().instance().get(&DataKey::Token).unwrap()
    }

    /// Id the next escrow will receive (ids start at 1).
    pub fn next_id(env: Env) -> u64 {
        env.storage()
            .instance()
            .get(&DataKey::NextId)
            .unwrap_or(1)
    }

    fn load(env: &Env, id: u64) -> Result<Escrow, Error> {
        env.storage()
            .persistent()
            .get(&DataKey::Escrow(id))
            .ok_or(Error::EscrowNotFound)
    }

    fn save(env: &Env, id: u64, escrow: &Escrow) {
        env.storage()
            .persistent()
            .set(&DataKey::Escrow(id), escrow);
        env.storage()
            .persistent()
            .extend_ttl(&DataKey::Escrow(id), TTL_THRESHOLD, TTL_EXTEND_TO);
        Self::extend_instance_ttl(env);
    }

    fn token_client(env: &Env) -> token::Client<'_> {
        let token: Address = env.storage().instance().get(&DataKey::Token).unwrap();
        token::Client::new(env, &token)
    }

    fn extend_instance_ttl(env: &Env) {
        env.storage()
            .instance()
            .extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
    }
}

#[cfg(test)]
mod test;
