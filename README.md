# Stellaroid Earn

> On-chain credential verification and learn-to-earn rewards built on Stellar Soroban — empowering SEA students to prove their skills and get paid instantly.

---

## Problem

A graduating student in the Philippines cannot easily prove their credentials to employers or access financial opportunities, forcing them to rely on manual verification that delays hiring and limits income.

## Solution

Stellaroid Earn builds a transparent on-chain system where each certificate has a unique, traceable identity anchored to its rightful owner. Students unlock XLM-based rewards and direct employer payments upon instant, tamper-proof credential verification — all powered by Soroban smart contracts on Stellar.

---

## Stellar Features Used

| Feature | Purpose |
|---|---|
| **Soroban smart contracts** | Core credential registry, tamper-detection, reward + payment logic |
| **XLM transfers** | Student rewards and employer payouts via `token::Client` |
| **Custom tokens / Stellar Asset Contract** | Optionally school-issued credential assets or USDC employer payments |
| **Trustlines** | Students establish trustlines to receive school-issued credential tokens |
| **On-chain events** | Every registration, verification, and payment emits a discoverable event |

---

## Contract Functions

| Function | Who calls it | What it does |
|---|---|---|
| `initialize` | Deployer / admin | One-time setup: stores admin address and XLM reward amount |
| `register_certificate` | University / bootcamp (admin) | Anchors cert hash + owner wallet on-chain; rejects duplicates |
| `verify_certificate` | Employer / DAO | Returns `bool` and emits on-chain event — tamper detection in one call |
| `reward_student` | Anyone (after registration) | Transfers XLM reward to student; guarded by `rewarded` flag |
| `link_payment` | Employer | Pays verified student directly via `transfer_from`; no manual check needed |
| `get_certificate` | Read-only | Returns full `Certificate` struct for a given hash |
| `get_reward_amount` | Read-only | Returns current reward amount in stroops |

---

## Suggested MVP Timeline (Bootcamp)

| Day | Milestone |
|---|---|
| 1 | Set up Rust + Soroban CLI, scaffold project, write `register_certificate` + `verify_certificate` |
| 2 | Add `reward_student` + `link_payment`, write all 3 tests, confirm `cargo test` passes |
| 3 | Deploy to testnet, build minimal React/Next.js frontend (register + verify flow) |
| 4 | Connect wallet (Freighter), integrate Stellar SDK, wire up contract calls |
| 5 | Polish demo flow, record pitch video, submit |

---

## Prerequisites

- [Rust](https://www.rust-lang.org/tools/install) with the `wasm32-unknown-unknown` target
- [Stellar CLI](https://developers.stellar.org/docs/tools/developer-tools/cli/install-cli) v22+
- [Freighter Wallet](https://www.freighter.app/) (for frontend demo)

```bash
rustup target add wasm32-unknown-unknown
```

---

## Build

```bash
# from the project root
stellar contract build
# or equivalently:
cargo build --target wasm32-unknown-unknown --release
```

Output:
```
target/wasm32-unknown-unknown/release/stellaroid_earn.wasm
```

---

## Test

```bash
cargo test
```

Expected output:
```
running 3 tests
test test::test_register_and_reward_student ... ok
test test::test_duplicate_registration_is_rejected ... ok
test test::test_storage_state_after_registration ... ok

test result: ok. 3 passed; 0 failed; 0 ignored
```

---

## Deploy to Testnet

```bash
# 1. Build first
stellar contract build

# 2. Deploy
stellar contract deploy \
  --wasm target/wasm32-unknown-unknown/release/stellaroid_earn.wasm \
  --source <YOUR_KEYPAIR_ALIAS> \
  --network testnet

# Returns: <CONTRACT_ID>

# 3. Initialize (set admin + reward = 1 XLM = 10_000_000 stroops)
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <YOUR_KEYPAIR_ALIAS> \
  --network testnet \
  -- initialize \
  --admin <ADMIN_ADDRESS> \
  --reward_amount 10000000
```

---

## Sample CLI Invocations

### register_certificate
```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <ADMIN_ALIAS> \
  --network testnet \
  -- register_certificate \
  --issuer_authority <ADMIN_ADDRESS> \
  --owner <STUDENT_WALLET_ADDRESS> \
  --cert_hash "sha256:abc123deadbeef..." \
  --title "BS Computer Science" \
  --issuer "University of the Philippines"
```

### verify_certificate
```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <EMPLOYER_ALIAS> \
  --network testnet \
  -- verify_certificate \
  --cert_hash "sha256:abc123deadbeef..." \
  --claimed_owner <STUDENT_WALLET_ADDRESS>
# Returns: true
```

### reward_student
```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <ANY_ALIAS> \
  --network testnet \
  -- reward_student \
  --cert_hash "sha256:abc123deadbeef..." \
  --xlm_token <NATIVE_XLM_TOKEN_ADDRESS>
```

### link_payment (employer pays student directly)
```bash
stellar contract invoke \
  --id <CONTRACT_ID> \
  --source <EMPLOYER_ALIAS> \
  --network testnet \
  -- link_payment \
  --employer <EMPLOYER_ADDRESS> \
  --cert_hash "sha256:abc123deadbeef..." \
  --payment_token <USDC_TOKEN_ADDRESS> \
  --amount 50000000
# Transfers 5 USDC directly to the verified student wallet
```

---

## Architecture

```
University / Bootcamp
      │
      ▼
register_certificate(hash, student_wallet, title, issuer)
      │  stores: Certificate { owner, hash, title, issuer, issued_at, rewarded: false }
      │  emits:  cert_registered(hash, owner)
      ▼
Student wallet receives XLM reward
      │  reward_student(hash, xlm_token)
      │  contract transfers reward_amount stroops → student
      │  sets:   rewarded = true
      │  emits:  student_rewarded(hash, owner, amount)
      ▼
Employer / DAO verifies credential
      │  verify_certificate(hash, student_address) → bool
      │  emits:  cert_verified(hash, claimed_owner, valid)
      ▼
Employer pays verified student directly
      │  link_payment(employer, hash, payment_token, amount)
      │  employer → student via transfer_from
      │  emits:  payment_linked(hash, employer, student, amount)
```

---

## Vision & Purpose

Stellaroid Earn turns academic credentials into a financial primitive on Stellar. For millions of students in the Philippines, Vietnam, and Indonesia, the gap between earning a certificate and being paid for it is filled with friction: manual verification, paper-based records, and delayed hiring. By anchoring credentials on-chain and coupling them directly to XLM rewards and employer payments, Stellaroid Earn removes that friction entirely — making skill verification instant, portable, and financially meaningful.

---

## Repository Structure

```
stellaroid_earn/
├── Cargo.toml
├── README.md
└── src/
    ├── lib.rs      # Soroban contract
    └── test.rs     # 3 contract tests
```

---
##Deployed Contract Link 
[1] https://stellar.expert/explorer/testnet/tx/2e73a9627769655e5257f9d6d209a0a33ea457c8356922fcd23a2aa059459ff2
[2] https://lab.stellar.org/r/testnet/contract/CDUVVVP7ZNP2SMSRLVBJDAIYF74WT6SVU3ZIQEZQYH62L6FG3FWHA42G

## License

MIT © 2026 Stellaroid Earn Team