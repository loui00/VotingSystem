#[cfg(test)]
mod tests {
    use soroban_sdk::{testutils::Address as _, Address, Env, String};

    use crate::{VoteContract, VoteContractClient};

    // -----------------------------------------------------------------------
    // Helpers
    // -----------------------------------------------------------------------

    /// Deploy the contract and initialise a fresh election.
    fn setup_election(env: &Env) -> (VoteContractClient, Address) {
        let contract_id = env.register(VoteContract, ());
        let client = VoteContractClient::new(env, &contract_id);

        let admin = Address::generate(env);
        env.mock_all_auths();

        client.init_election(
            &admin,
            &String::from_str(env, "Student Council Elections 2026"),
            &String::from_str(env, "UP Diliman"),
            &1_000_000u64,
            &2_000_000u64,
        );

        (client, admin)
    }

    // -----------------------------------------------------------------------
    // Test 1 — Happy path
    // A student registers, casts a vote, and the vote is recorded on-chain.
    // -----------------------------------------------------------------------
    #[test]
    fn test_happy_path_vote_cast() {
        let env = Env::default();
        let (client, admin) = setup_election(&env);

        env.mock_all_auths();

        // Admin adds a candidate.
        let candidate_id = client.add_candidate(
            &admin,
            &String::from_str(&env, "Maria Santos"),
            &String::from_str(&env, "President"),
        );

        // A student wallet casts their vote.
        let voter = Address::generate(&env);
        client.cast_vote(&voter, &candidate_id);

        // The candidate's vote count must now be 1.
        let candidate = client.get_candidate(&candidate_id);
        assert_eq!(candidate.vote_count, 1, "Vote count should be 1 after one vote");

        // has_voted should return true for this voter.
        assert!(
            client.has_voted(&voter),
            "has_voted should be true after casting a vote"
        );
    }

    // -----------------------------------------------------------------------
    // Test 2 — Edge case: double voting is rejected
    // The same wallet cannot vote twice. The second call must panic.
    // -----------------------------------------------------------------------
    #[test]
    #[should_panic(expected = "Wallet has already voted")]
    fn test_double_vote_rejected() {
        let env = Env::default();
        let (client, admin) = setup_election(&env);

        env.mock_all_auths();

        let candidate_id = client.add_candidate(
            &admin,
            &String::from_str(&env, "Juan dela Cruz"),
            &String::from_str(&env, "Vice President"),
        );

        let voter = Address::generate(&env);

        // First vote — should succeed.
        client.cast_vote(&voter, &candidate_id);

        // Second vote from the same wallet — must panic.
        client.cast_vote(&voter, &candidate_id);
    }

    // -----------------------------------------------------------------------
    // Test 3 — State verification
    // After a successful vote, on-chain storage reflects the correct owner
    // (voter → candidate mapping) and the candidate struct is updated.
    // -----------------------------------------------------------------------
    #[test]
    fn test_state_reflects_correct_candidate_after_vote() {
        let env = Env::default();
        let (client, admin) = setup_election(&env);

        env.mock_all_auths();

        // Register two candidates.
        let id_a = client.add_candidate(
            &admin,
            &String::from_str(&env, "Ana Reyes"),
            &String::from_str(&env, "Treasurer"),
        );
        let id_b = client.add_candidate(
            &admin,
            &String::from_str(&env, "Carlo Bautista"),
            &String::from_str(&env, "Treasurer"),
        );

        // Two different students vote for different candidates.
        let voter1 = Address::generate(&env);
        let voter2 = Address::generate(&env);

        client.cast_vote(&voter1, &id_a);
        client.cast_vote(&voter2, &id_b);

        // Candidate A should have 1 vote, Candidate B should have 1 vote.
        assert_eq!(client.get_candidate(&id_a).vote_count, 1);
        assert_eq!(client.get_candidate(&id_b).vote_count, 1);

        // Total candidate count should be 2.
        assert_eq!(client.get_candidate_count(), 2);

        // Both voters should be marked as having voted.
        assert!(client.has_voted(&voter1));
        assert!(client.has_voted(&voter2));

        // Election should still be open (no one closed it).
        assert!(client.is_open());
    }
}