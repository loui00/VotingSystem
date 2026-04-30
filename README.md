# Stellaroid Vote
> Tamper-proof, on-chain college elections powered by Stellar Soroban.

---

## Problem
Student council elections in Philippine universities are still run on paper ballots or closed Google Forms — both prone to manipulation, ballot-stuffing, and zero auditability. A student in UP Diliman has no way to independently verify that their vote was counted correctly or that the tally wasn't altered after the fact.

## Solution
Stellaroid Vote puts the entire election lifecycle on Stellar. An admin deploys the contract, registers candidates, and opens voting. Each student wallet signs exactly one vote transaction. Votes are recorded immutably on-chain. Anyone can query results in real time — no central authority can alter the tally.

---

## Stellar Features Used
| Feature | Purpose |
|---|---|
| **Soroban smart contracts** | Election logic, vote recording, duplicate prevention |
| **Wallet-signed transactions** | Cryptographic proof that the voter authorised the vote |
| **On-chain events** | Real-time result streaming to the frontend |
| **Persistent storage** | Voter-address → candidate mapping survives ledger TTL |

---

## Suggested MVP Timeline
| Day | Milestone |
|---|---|
| 1 | Contract written & unit tests passing |
| 2 | Deploy to Stellar Testnet, verify CLI calls |
| 3 | React frontend — admin panel + voting UI |
| 4 | Connect Freighter wallet, live demo on testnet |

---

## Prerequisites
```
rustup target add wasm32-unknown-unknown
cargo install --locked soroban-cli@22.0.0
```
Rust edition 2021 or later required.

---

## Build
```bash
soroban contract build
# Output: target/wasm32-unknown-unknown/release/stellaroid_vote.wasm
```

## Test
```bash
cargo test
```
Expected output: 3 tests pass (happy path, double-vote rejection, state verification).

---

## Deploy to Testnet
```bash
# 1. Fund a testnet account
soroban keys generate --global admin --network testnet
soroban keys fund admin --network testnet

# 2. Deploy the contract
soroban contract deploy \
  --wasm target/wasm32-unknown-unknown/release/stellaroid_vote.wasm \
  --source admin \
  --network testnet
# → Returns CONTRACT_ID

# 3. Initialise the election
soroban contract invoke \
  --id $CONTRACT_ID \
  --source admin \
  --network testnet \
  -- init_election \
  --admin $(soroban keys address admin) \
  --title "Student Council Elections 2026" \
  --school "UP Diliman" \
  --start_time 1750000000 \
  --end_time 1760000000

# 4. Add a candidate
soroban contract invoke \
  --id $CONTRACT_ID \
  --source admin \
  --network testnet \
  -- add_candidate \
  --admin $(soroban keys address admin) \
  --name "Maria Santos" \
  --position "President"

# 5. Cast a vote (as a student wallet)
soroban contract invoke \
  --id $CONTRACT_ID \
  --source student1 \
  --network testnet \
  -- cast_vote \
  --voter $(soroban keys address student1) \
  --candidate_id 1

# 6. Verify a vote was recorded
soroban contract invoke \
  --id $CONTRACT_ID \
  --source admin \
  --network testnet \
  -- has_voted \
  --voter $(soroban keys address student1)
# → true

# 7. Read current results
soroban contract invoke \
  --id $CONTRACT_ID \
  --source admin \
  --network testnet \
  -- get_candidate \
  --candidate_id 1
# → { id: 1, name: "Maria Santos", position: "President", vote_count: 1 }

# 8. Close the election
soroban contract invoke \
  --id $CONTRACT_ID \
  --source admin \
  --network testnet \
  -- close_election \
  --admin $(soroban keys address admin)
```

---
##Deployed Contract Link 

[1] https://stellar.expert/explorer/testnet/tx/2e73a9627769655e5257f9d6d209a0a33ea457c8356922fcd23a2aa059459ff2
[2] https://lab.stellar.org/r/testnet/contract/CDUVVVP7ZNP2SMSRLVBJDAIYF74WT6SVU3ZIQEZQYH62L6FG3FWHA42G

## License
MIT © 2026 Stellaroid Vote