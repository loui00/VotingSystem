#![no_std]

use soroban_sdk::{
    contract, contractimpl, contracttype, token, Address, Env, String, Symbol,
};

// ─── Storage Keys ─────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Certificate(String), // keyed by certificate hash
    Admin,
    RewardAmount,
}

// ─── Certificate record stored on-chain ───────────────────────────────────────

#[contracttype]
#[derive(Clone)]
pub struct Certificate {
    /// The student's Stellar wallet address — rightful owner of this credential
    pub owner: Address,
    /// SHA-256 (or equivalent) hash of the certificate document
    pub cert_hash: String,
    /// Human-readable credential title (e.g. "BS Computer Science")
    pub title: String,
    /// Issuer name (university / bootcamp)
    pub issuer: String,
    /// Unix timestamp when the certificate was registered
    pub issued_at: u64,
    /// Whether the XLM reward has already been paid to avoid double-claiming
    pub rewarded: bool,
}

// ─── Error codes ──────────────────────────────────────────────────────────────

#[contracttype]
#[derive(Clone, PartialEq)]
pub enum Error {
    /// A certificate with this hash already exists on-chain
    DuplicateCertificate = 1,
    /// No certificate found for the given hash
    CertificateNotFound = 2,
    /// Caller is not the registered owner of the certificate
    Unauthorized = 3,
    /// The student has already received the XLM reward for this certificate
    AlreadyRewarded = 4,
    /// The contract has not been initialised yet
    NotInitialized = 5,
}

// ─── Contract ─────────────────────────────────────────────────────────────────

#[contract]
pub struct StellaroidEarn;

#[contractimpl]
impl StellaroidEarn {
    // ── Initialization ────────────────────────────────────────────────────────

    /// One-time setup: store the admin address and the default XLM reward
    /// amount (in stroops) paid to students upon first verified registration.
    pub fn initialize(env: Env, admin: Address, reward_amount: i128) {
        // Prevent re-initialisation
        if env.storage().instance().has(&DataKey::Admin) {
            panic!("already initialized");
        }
        admin.require_auth();
        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage()
            .instance()
            .set(&DataKey::RewardAmount, &reward_amount);
    }

    // ── register_certificate ──────────────────────────────────────────────────

    /// Called by a university / bootcamp admin to anchor a credential on-chain.
    ///
    /// - Verifies that `issuer_authority` has authorised the call.
    /// - Rejects duplicate hashes to prevent re-issuance of the same document.
    /// - Stores the full Certificate record so it can be looked up by hash.
    pub fn register_certificate(
        env: Env,
        issuer_authority: Address, // must be the contract admin
        owner: Address,            // student wallet
        cert_hash: String,         // unique fingerprint of the document
        title: String,
        issuer: String,
    ) {
        // Only the contract admin (university / bootcamp) may register certs
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .unwrap_or_else(|| panic!("not initialized"));
        if issuer_authority != admin {
            panic!("unauthorized");
        }
        issuer_authority.require_auth();

        // Reject duplicates — same hash means same document already on-chain
        if env
            .storage()
            .persistent()
            .has(&DataKey::Certificate(cert_hash.clone()))
        {
            panic!("duplicate certificate");
        }

        let cert = Certificate {
            owner: owner.clone(),
            cert_hash: cert_hash.clone(),
            title,
            issuer,
            issued_at: env.ledger().timestamp(),
            rewarded: false,
        };

        env.storage()
            .persistent()
            .set(&DataKey::Certificate(cert_hash.clone()), &cert);

        // Emit an event so off-chain indexers can track new registrations
        env.events().publish(
            (Symbol::new(&env, "cert_registered"),),
            (cert_hash, owner),
        );
    }

    // ── verify_certificate ────────────────────────────────────────────────────

    /// Returns `true` when the given hash exists on-chain AND belongs to
    /// `claimed_owner`, emitting a verifiable on-chain event either way.
    ///
    /// This is the function employers / DAOs call before releasing a payment.
    pub fn verify_certificate(
        env: Env,
        cert_hash: String,
        claimed_owner: Address,
    ) -> bool {
        let maybe: Option<Certificate> = env
            .storage()
            .persistent()
            .get(&DataKey::Certificate(cert_hash.clone()));

        let valid = match maybe {
            Some(cert) => cert.owner == claimed_owner,
            None => false,
        };

        // Emit event regardless of outcome so auditors can see all verification attempts
        env.events().publish(
            (Symbol::new(&env, "cert_verified"),),
            (cert_hash, claimed_owner, valid),
        );

        valid
    }

    // ── reward_student ────────────────────────────────────────────────────────

    /// Transfers the configured XLM reward to the student after their
    /// certificate has been registered.
    ///
    /// - Can only be called once per certificate (`rewarded` flag guard).
    /// - The contract must hold sufficient XLM native balance before this call.
    /// - `xlm_token` should be the native XLM token address on the network.
    pub fn reward_student(
        env: Env,
        cert_hash: String,
        xlm_token: Address, // native XLM token contract address
    ) {
        let mut cert: Certificate = env
            .storage()
            .persistent()
            .get(&DataKey::Certificate(cert_hash.clone()))
            .unwrap_or_else(|| panic!("certificate not found"));

        // Guard: reward can only be paid once per certificate
        if cert.rewarded {
            panic!("already rewarded");
        }

        let reward: i128 = env
            .storage()
            .instance()
            .get(&DataKey::RewardAmount)
            .unwrap_or_else(|| panic!("not initialized"));

        // Transfer XLM from this contract to the student's wallet
        let token_client = token::Client::new(&env, &xlm_token);
        token_client.transfer(
            &env.current_contract_address(),
            &cert.owner,
            &reward,
        );

        // Mark as rewarded to prevent double-claim
        cert.rewarded = true;
        env.storage()
            .persistent()
            .set(&DataKey::Certificate(cert_hash.clone()), &cert);

        env.events().publish(
            (Symbol::new(&env, "student_rewarded"),),
            (cert_hash, cert.owner, reward),
        );
    }

    // ── link_payment ──────────────────────────────────────────────────────────

    /// Employer-triggered direct payment to a verified student wallet.
    ///
    /// The employer supplies the certificate hash; the contract checks
    /// ownership on-chain before releasing the payment — no manual verification
    /// required.  Payment token can be XLM or any Stellar-issued asset (USDC).
    pub fn link_payment(
        env: Env,
        employer: Address,   // must authorise the call
        cert_hash: String,
        payment_token: Address,
        amount: i128,
    ) {
        employer.require_auth();

        // Verify the certificate exists and retrieve the owner
        let cert: Certificate = env
            .storage()
            .persistent()
            .get(&DataKey::Certificate(cert_hash.clone()))
            .unwrap_or_else(|| panic!("certificate not found"));

        // Transfer from employer directly to the verified student wallet
        let token_client = token::Client::new(&env, &payment_token);
        token_client.transfer_from(
            &env.current_contract_address(),
            &employer,
            &cert.owner,
            &amount,
        );

        env.events().publish(
            (Symbol::new(&env, "payment_linked"),),
            (cert_hash, employer, cert.owner, amount),
        );
    }

    // ── get_certificate ───────────────────────────────────────────────────────

    /// Read-only getter — returns the full Certificate record for a given hash.
    pub fn get_certificate(env: Env, cert_hash: String) -> Option<Certificate> {
        env.storage()
            .persistent()
            .get(&DataKey::Certificate(cert_hash))
    }

    // ── get_reward_amount ─────────────────────────────────────────────────────

    /// Returns the current XLM reward amount configured by the admin.
    pub fn get_reward_amount(env: Env) -> i128 {
        env.storage()
            .instance()
            .get(&DataKey::RewardAmount)
            .unwrap_or(0)
    }
}

// ─── Test module (file split) ─────────────────────────────────────────────────

#[cfg(test)]
mod test;