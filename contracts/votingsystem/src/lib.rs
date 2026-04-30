#![no_std]
use soroban_sdk::{
    contract, contractimpl, contracttype, symbol_short,
    Address, Env, Map, String, Symbol, Vec,
};

// ---------------------------------------------------------------------------
// Storage Key Enum
// Each variant maps to a top-level storage slot in the contract ledger.
// ---------------------------------------------------------------------------
#[contracttype]
#[derive(Clone)]
pub enum DataKey {
    Admin,                   // Address of the contract deployer / election admin
    Election,                // Metadata for the active election
    Candidate(u32),          // Per-candidate record keyed by candidate ID
    Vote(Address),           // Voter address → candidate ID they voted for
    CandidateCount,          // Total number of registered candidates
    ElectionOpen,            // bool — whether voting is currently active
}

// ---------------------------------------------------------------------------
// Structs stored on-chain
// ---------------------------------------------------------------------------

/// Metadata for the election itself.
#[contracttype]
#[derive(Clone)]
pub struct Election {
    pub title: String,       // e.g. "Student Council Elections 2026"
    pub school: String,      // e.g. "University of the Philippines Diliman"
    pub start_time: u64,     // Unix timestamp
    pub end_time: u64,       // Unix timestamp
}

/// A single candidate record.
#[contracttype]
#[derive(Clone)]
pub struct Candidate {
    pub id: u32,
    pub name: String,        // Full name of the candidate
    pub position: String,    // Position they're running for
    pub vote_count: u64,     // Running tally — only admin can tally after election
}

// ---------------------------------------------------------------------------
// Error codes returned by contract functions
// ---------------------------------------------------------------------------
#[contracttype]
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u32)]
pub enum VoteError {
    NotAdmin           = 1,
    ElectionNotOpen    = 2,
    AlreadyVoted       = 3,
    InvalidCandidate   = 4,
    ElectionClosed     = 5,
    ElectionAlreadySet = 6,
}

// ---------------------------------------------------------------------------
// Contract
// ---------------------------------------------------------------------------
#[contract]
pub struct VoteContract;

#[contractimpl]
impl VoteContract {

    // -----------------------------------------------------------------------
    // init_election
    // Called once by the deployer to set up the election. Stores the admin
    // address and election metadata, then marks the election as open.
    // -----------------------------------------------------------------------
    pub fn init_election(
        env: Env,
        admin: Address,
        title: String,
        school: String,
        start_time: u64,
        end_time: u64,
    ) {
        // Require the caller to authorise themselves as admin.
        admin.require_auth();

        // Prevent re-initialisation.
        if env.storage().instance().has(&DataKey::Admin) {
            panic!("Election already initialised");
        }

        env.storage().instance().set(&DataKey::Admin, &admin);
        env.storage().instance().set(
            &DataKey::Election,
            &Election { title, school, start_time, end_time },
        );
        env.storage().instance().set(&DataKey::CandidateCount, &0u32);
        env.storage().instance().set(&DataKey::ElectionOpen, &true);

        // Emit event so off-chain listeners know the election started.
        env.events().publish(
            (symbol_short!("election"), symbol_short!("init")),
            admin,
        );
    }

    // -----------------------------------------------------------------------
    // add_candidate
    // Admin registers a candidate before or during the election.
    // Returns the new candidate's ID.
    // -----------------------------------------------------------------------
    pub fn add_candidate(
        env: Env,
        admin: Address,
        name: String,
        position: String,
    ) -> u32 {
        admin.require_auth();
        Self::assert_admin(&env, &admin);

        let count: u32 = env
            .storage()
            .instance()
            .get(&DataKey::CandidateCount)
            .unwrap_or(0);

        let new_id = count + 1;
        let candidate = Candidate {
            id: new_id,
            name: name.clone(),
            position,
            vote_count: 0,
        };

        env.storage()
            .instance()
            .set(&DataKey::Candidate(new_id), &candidate);
        env.storage()
            .instance()
            .set(&DataKey::CandidateCount, &new_id);

        // Emit event so the frontend can refresh the candidate list.
        env.events().publish(
            (symbol_short!("candidate"), symbol_short!("added")),
            (new_id, name),
        );

        new_id
    }

    // -----------------------------------------------------------------------
    // cast_vote
    // A verified student wallet casts a single vote for a candidate.
    // Prevents double-voting by recording voter address → candidate ID.
    // -----------------------------------------------------------------------
    pub fn cast_vote(env: Env, voter: Address, candidate_id: u32) {
        // The voter must sign the transaction — prevents proxy voting.
        voter.require_auth();

        // Election must be open.
        let open: bool = env
            .storage()
            .instance()
            .get(&DataKey::ElectionOpen)
            .unwrap_or(false);
        if !open {
            panic!("Election is not open");
        }

        // One-wallet, one-vote enforcement.
        if env.storage().persistent().has(&DataKey::Vote(voter.clone())) {
            panic!("Wallet has already voted");
        }

        // Validate candidate exists.
        let mut candidate: Candidate = env
            .storage()
            .instance()
            .get(&DataKey::Candidate(candidate_id))
            .expect("Candidate not found");

        // Increment tally and persist.
        candidate.vote_count += 1;
        env.storage()
            .instance()
            .set(&DataKey::Candidate(candidate_id), &candidate);

        // Record that this voter has voted (persistent so it survives ledger TTL).
        env.storage()
            .persistent()
            .set(&DataKey::Vote(voter.clone()), &candidate_id);

        // Emit vote event (no personal data — only that a vote was cast).
        env.events().publish(
            (symbol_short!("vote"), symbol_short!("cast")),
            candidate_id,
        );
    }

    // -----------------------------------------------------------------------
    // close_election
    // Admin closes voting. After this point no new votes are accepted.
    // -----------------------------------------------------------------------
    pub fn close_election(env: Env, admin: Address) {
        admin.require_auth();
        Self::assert_admin(&env, &admin);

        env.storage()
            .instance()
            .set(&DataKey::ElectionOpen, &false);

        env.events().publish(
            (symbol_short!("election"), symbol_short!("closed")),
            admin,
        );
    }

    // -----------------------------------------------------------------------
    // get_candidate
    // Read-only view of a single candidate's record, including vote count.
    // -----------------------------------------------------------------------
    pub fn get_candidate(env: Env, candidate_id: u32) -> Candidate {
        env.storage()
            .instance()
            .get(&DataKey::Candidate(candidate_id))
            .expect("Candidate not found")
    }

    // -----------------------------------------------------------------------
    // has_voted
    // Returns true if the given wallet has already cast a vote.
    // Used by the frontend to disable the vote button.
    // -----------------------------------------------------------------------
    pub fn has_voted(env: Env, voter: Address) -> bool {
        env.storage()
            .persistent()
            .has(&DataKey::Vote(voter))
    }

    // -----------------------------------------------------------------------
    // get_candidate_count
    // Returns the total number of registered candidates.
    // -----------------------------------------------------------------------
    pub fn get_candidate_count(env: Env) -> u32 {
        env.storage()
            .instance()
            .get(&DataKey::CandidateCount)
            .unwrap_or(0)
    }

    // -----------------------------------------------------------------------
    // get_election
    // Returns election metadata.
    // -----------------------------------------------------------------------
    pub fn get_election(env: Env) -> Election {
        env.storage()
            .instance()
            .get(&DataKey::Election)
            .expect("No election initialised")
    }

    // -----------------------------------------------------------------------
    // is_open
    // Quick boolean check — used by frontend to gate the vote UI.
    // -----------------------------------------------------------------------
    pub fn is_open(env: Env) -> bool {
        env.storage()
            .instance()
            .get(&DataKey::ElectionOpen)
            .unwrap_or(false)
    }

    // -----------------------------------------------------------------------
    // Private helper: assert caller is the stored admin.
    // -----------------------------------------------------------------------
    fn assert_admin(env: &Env, caller: &Address) {
        let admin: Address = env
            .storage()
            .instance()
            .get(&DataKey::Admin)
            .expect("Contract not initialised");
        if *caller != admin {
            panic!("Caller is not admin");
        }
    }
}

#[cfg(test)]
mod test;