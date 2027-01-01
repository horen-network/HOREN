# HOREN eight-workstream implementation readiness

**Status:** engineering baseline, not a launch-readiness declaration  
**Baseline:** main at `dbd815f466d83772cacc1bf5d5432d16660566e0d35feb86b0c3d317159f1b43`  
**Purpose:** harden the existing Rust implementation boundary so the eight planned subsystems can be integrated without accidental consensus, privacy, or operational shortcuts.

## 1. Normative implementation boundary

The independent HOREN implementation lives in the Rust workspace under `rust/`. The legacy C++ tree is an imported upstream codebase and is not the HOREN node, wallet, miner, or consensus specification. It must not be used as a source of implicit HOREN defaults.

The intended dependency direction is:

```text
horen-primitives
  ├── horen-protocol
  ├── horen-consensus
  ├── horen-policy
  └── horen-shielded
          │
horen-protocol + horen-consensus + horen-shielded
          │
    horen-validation
          │
     horen-storage
          │
  future horen-node runtime
      ├── horen-network
      ├── horen-pow
      ├── wallet service
      ├── miner service
      └── RPC / operator API
```

The runtime is an orchestration layer. It must not own consensus rules or duplicate validation logic. P2P, RPC, mining, wallet, and PRP inputs are untrusted until they pass the same deterministic validation path.

## 2. Eight workstreams and their integration contracts

| Workstream | Existing foundation | Required integration contract | Hard acceptance gate |
|---|---|---|---|
| Issuance | Integer monetary arithmetic, branch-local `total_issued`, coinbase envelope and monetary validation | Canonical Ironwood V3 bundle bytes must be decoded once, bound to HOREN context, proof-verified, and used to derive output commitments and value balance. No permissive verifier can be wired into a node binary. | Supply invariants, exact subsidy-plus-fee vectors, reorg tests, invalid-bundle corpus, independent proof review |
| Genesis | Canonical `GenesisDescriptor`, descriptor commitment and initial state builder | A deterministic builder must produce the complete genesis header/body/state and a network manifest. The resulting genesis block ID must be independently reproducible. | Frozen parameters, byte-for-byte vectors, independent rebuild, wrong-network rejection |
| Privacy | Orchard 0.17.0 Ironwood V3 adapter and HOREN-context sighash primitive | Transaction wire codec, bundle parser, action/nullifier extraction, proof verifier, wallet construction and scanning must share one canonical effects encoding and one sighash definition. | Cross-implementation vectors, malformed bundle fuzzing, key lifecycle review, privacy and metadata audit |
| Full node | Bounded P2P frame codecs, handshake, libp2p behaviour, persistent chain store and validation APIs | A single async runtime must own peer lifecycle, bounded request scheduling, headers-first sync, block validation, mempool admission, reorg notifications and graceful shutdown. | Two-node and multi-node isolated-network tests, eclipse/DoS tests, restart/reorg/sync recovery |
| Mining | RandomX verifier, delayed candidate-branch key schedule, difficulty and chain-work primitives | Block templates must be built from the selected parent state; nonce workers must hash the exact canonical header and submit through the same validator as peer blocks. | Known-answer vectors, deterministic template tests, stale-template handling, multi-worker correctness and resource limits |
| Wallet | Primitive value types and shielded verification adapter | Wallet keys, diversified addresses, note scanning, witness tracking, proof creation, transaction signing and fee selection must be separate from node consensus state. | Recovery tests, address/key vectors, spend/receive interoperability, secure storage review, no plaintext secret logging |
| PRP | Written safety requirements only | Eligibility credentials, one-round nullifiers, fixed snapshots, verifiable unbiased randomness, private payout construction and bounded accounting must be optional and isolated from base consensus. | Sybil/collusion analysis, replay/reorg tests, opt-in/exit tests, independent economic/privacy review; disabled by default |
| Self-Defending Money | Deterministic policy evaluator and authorization trait | Policy commitments, limit accounting, step-up proofs and recovery transitions must be bound to the same spend effects and authenticated state as the Ironwood transaction. | No bypass path, stolen-key/recovery abuse tests, reorg tests, guardian collusion/unavailability analysis, independent circuit review |

## 3. Consensus and state invariants

1. **Branch locality:** issuance, nullifiers, note commitments, policy state, PRP nullifiers and vesting state are evaluated against the candidate parent branch, never a process-global or active-tip cache.
2. **Atomicity:** validation computes a candidate transition without mutating the parent. Storage commits block record, undo, state delta, canonical index and tip metadata atomically.
3. **One validator:** locally mined blocks, relayed blocks, synced blocks and RPC-submitted blocks use the same consensus validation functions.
4. **No silent privacy downgrade:** unsupported or invalid shielded bundles fail closed. A transparent fallback is not permitted.
5. **No implicit protocol parameters:** genesis, supply, ticker, decimals, fees, block interval, founder allocation, vesting, activation heights and PRP parameters remain unset until explicitly frozen in a versioned profile.
6. **Deterministic consensus:** wall-clock, peer ordering, local database iteration order, RPC state and external APIs cannot influence state-transition results.
7. **Bounded untrusted input:** every network and disk decoder must bound allocation before allocation, reject overflow, reject trailing bytes and expose structured errors.
8. **No test verifier in production:** permissive test doubles must be confined to test-only modules or features that cannot be enabled in release node builds.

## 4. Corrections in this hardening update

### 4.1 Fees are block-local, not lifetime consensus state

The previous prototype stored a lifetime cumulative fee total in `ChainState` and included it in the state commitment. This was an unnecessary consensus-state counter: fees are transferred value, not new issuance, and can be paid repeatedly. A sufficiently long-running chain could therefore overflow this lifetime accumulator even when supply remains bounded.

The state model now excludes lifetime fees. Validation sums fees for the candidate block with checked arithmetic, and the monetary coinbase claim remains exactly `subsidy + fees_in_this_block`. The prototype state commitment domain advances to V3. The old 0x03 fee metadata key is no longer emitted or accepted; this is safe before any public network or persistent production database exists, but it must be treated as a deliberate schema break in future migrations.

### 4.2 Configuration identity and PoW diagnostics

Network configuration now rejects an all-zero network ID, matching the genesis descriptor's identity invariant. Header validation preserves the distinction between a RandomX engine failure and a malformed digest length so operators and tests do not collapse different failure classes into one generic error.

## 5. Required executable test layers

- **Unit:** integer boundaries, codecs, state transitions, error classification, key derivation, fee/supply arithmetic.
- **Property:** encode/decode round trips, canonical ordering, no-overflow invariants, state delta inverse, fork-choice monotonicity.
- **Fuzz:** every byte decoder, especially block bodies, transaction envelopes, Ironwood bundle parsing, P2P frames and stored database records.
- **Differential:** frozen consensus vectors consumed by at least two independently written implementations.
- **Integration:** two nodes with distinct data directories, block propagation, headers-first sync, invalid-block rejection, reorg, restart and resync.
- **Adversarial:** malformed peers, slow peers, oversized messages, duplicate inventory, request floods, eclipse attempts, proof failures, reorg storms and disk corruption.
- **Wallet:** create, backup, restore, scan, receive, spend, expiry, reorg and rescan against a locally controlled test network.
- **Reproducibility:** clean offline/locked dependency build, deterministic genesis generation, signed release artifacts and recorded toolchain.

A passing unit suite is not an audit. A successful compile is not a security review. A connected pair of nodes is not a decentralized network.

## 6. Implementation sequence

1. Complete the compiler-backed baseline and resolve all warnings/errors before changing consensus semantics further.
2. Freeze the Ironwood V3 canonical bundle wire representation and transaction-effects/sighash specification.
3. Replace prototype transaction and coinbase proof interfaces with a concrete, audited verifier path.
4. Build the complete deterministic genesis object and network manifest from explicitly approved parameters.
5. Add a node runtime and sync state machine around the existing network, validation and storage components.
6. Add block-template generation and a worker-based RandomX miner using the exact same header codec and validator.
7. Build wallet key management, scanning and transaction construction against the frozen bundle format.
8. Implement Self-Defending Money circuits and authenticated state transitions.
9. Implement PRP as an opt-in, separately gated subsystem after the base chain and privacy wallet are independently testable.

Do not parallelize implementation across an unstable wire format or state commitment. Do not start a public testnet as a substitute for completing these gates.

## 7. Build and review environment

The Rust workspace declares Rust 1.90 and edition 2024. A supported development environment must provide the pinned Rust toolchain, Cargo dependency access/cache, libclang/C++ build dependencies required by transitive crates, and enough memory for the selected proof and RandomX tests.

For every direct-to-main update:
- inspect the current main SHA before creating the commit;
- inspect every changed file and the complete diff;
- run formatting, workspace tests, clippy with warnings denied, relevant fuzz/property tests and integration tests when the toolchain is available;
- record exact commands and results;
- never claim an unavailable check passed;
- update this document only when the evidence or implementation state actually changes.

## 8. Current readiness statement

The workspace is a useful experimental foundation. It is not a production consensus implementation, complete Ironwood transaction system, full node, miner, wallet, PRP implementation, or audited Self-Defending Money system. Those remain separate implementation and verification milestones.
