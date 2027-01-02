# HOREN consensus profile v0.1 — engineering proposal

**Status: V0.1 ENGINEERING PROFILE FROZEN IN CODE — NOT YET PUBLIC-NETWORK ACTIVATED**

This document records an engineering proposal and the implementation boundary found during the 2027-01-02 review. It does not silently activate network constants. A profile becomes normative only after ratification and deterministic vectors are reproduced independently.

## 1. Decisions already approved

- HOREN is an independent Layer-1 network.
- Privacy is the default transaction mode.
- Post-genesis issuance is restricted to valid RandomX proof-of-work rewards.
- The founder receives exactly 10% of the hard maximum supply in the reproducible genesis transition.
- The founder allocation is fully spendable from genesis: no vesting, cliff, timelock, or gradual unlock.
- The allocation is public protocol economics, included in the hard cap.
- Founder key material is generated and retained by the wallet owner. No hosted service, developer, validator, guardian, or administrator may recover, freeze, seize, or authorize the allocation.

## 2. Frozen monetary profile v0.1

The following values have now been selected and frozen as the HOREN v0.1 code profile in `horen-consensus::profile`. They are protocol constants, not operator configuration.

| Parameter | Candidate | Rationale |
|---|---:|---|
| Maximum supply | 21,000,000 HOREN | Simple, auditable hard cap |
| Atomic precision | 100,000,000 units/HOREN | Familiar precision; integer-only consensus arithmetic |
| Founder allocation | 2,100,000 HOREN | Exactly 10% of cap; issued once at genesis, immediately spendable |
| Mining budget | 18,900,000 HOREN | Remaining 90% |
| Initial block subsidy | 9 HOREN | Geometric schedule sized against mining budget |
| Halving interval | 1,051,200 blocks | Approximately four years at 120 seconds |
| Reward schedule | floor(initial subsidy / 2^epoch) in atomic units | Deterministic integer arithmetic |
| Fees | Paid from existing transaction value to miner | Fees are not new issuance |

Every block clamps scheduled subsidy to the branch-local remaining mining budget. The final subsidy is clamped to the remaining budget, after which subsidy is zero. This prevents rounding or a partial final epoch from exceeding 21,000,000 HOREN.

The founder amount is derived as maximum_supply × 10 / 100 in atomic units. The candidate cap is divisible by ten, so no fractional atomic-unit rounding is needed. The genesis builder must reject any supplied founder amount that is not exactly this derived amount.

The constants are implemented in code and covered by authored integer-arithmetic tests. The Rust tests have not been executed in this environment because the Rust toolchain is unavailable; therefore the profile is frozen as an engineering decision but not yet independently verified or activated on a public network.

## 3. Header and genesis serialization findings

The existing Rust prototype has a fixed 170-byte block header:

1. version: 2 bytes, little-endian
2. network ID: 16 bytes
3. height: 8 bytes, little-endian
4. previous block ID: 32 bytes
5. timestamp: 8 bytes, little-endian
6. transaction root: 32 bytes
7. state root: 32 bytes
8. target: 32 bytes, unsigned big-endian
9. nonce: 8 bytes, little-endian

The decoder rejects truncation, trailing bytes, and unsupported versions. These are useful primitives, but not a complete normative Genesis Block format.

The legacy `GenesisDescriptor` v1 still contains vesting fields and remains only for compatibility/fixtures. The node configuration now requires `GenesisDescriptorV2`, a 124-byte fixed-width descriptor that binds the v0.1 profile version and has no vesting or caller-supplied founder amount. Do not reinterpret v1 bytes in place.

### Genesis v2 construction

The v2 implementation now provides `GenesisDescriptorV2`, `deterministic_genesis_id`, `initialize_genesis_state_v2`, and `build_genesis_v2`. The builder:
- accepts a frozen network profile and public founder recipient commitment;
- derives the 10% founder amount from the hard cap, never accepts a caller-selected amount;
- requires a founder coinbase output and a verifier that proves exactly the founder allocation;
- derives the initial branch state from the same founder commitment;
- computes the transaction and state roots;
- binds the complete canonical descriptor, profile version, canonical header and canonical body bytes into the Genesis ID;
- constructs a height-zero, zero-nonce deterministic anchor. Genesis itself is not RandomX-mined; height one is the first PoW block;
- rejects descriptor/header/root mismatches before returning the genesis block.

`ChainStore::initialize_genesis` remains a storage-only atomic primitive. It now permits zero cumulative work for the deterministic unmined anchor. The caller must pass the result of `build_genesis_v2`; the storage layer itself does not validate consensus.

## 4. Genesis ID and PoW identity

Current header validation returns the ProofOfWork digest as the block hash. The RandomX adapter hashes the canonical 170-byte header. GenesisDescriptor has a separate BLAKE3 descriptor commitment, but current code does not demonstrate that the final genesis block identifier commits to the complete descriptor and body.

The selected v2 rule is a distinct domain-separated Genesis ID: `BLAKE3(HOREN_GENESIS_ID_V2 || descriptor_commitment || canonical_header || body_length_le_u64 || canonical_body)`. Genesis is a deterministic unmined anchor with nonce zero. Normal block IDs from height one onward remain the RandomX digest of the canonical header. P2P identity, sync namespace, storage and configuration use the configured Genesis ID.

A real founder recipient commitment must be generated by the wallet from locally generated secret material. Do not generate or publish founder secrets in GitHub, configuration files, chat, or CI. Therefore a production Genesis ID cannot be finalized until the public recipient commitment and all other network inputs are fixed.

## 5. RandomX candidate profile and missing integration

Existing code contains:
- pinned randomx-rs 1.6.0 adapter;
- official upstream RandomX known-answer test data;
- candidate 2,048-block key epoch and 64-block key delay;
- candidate-branch-relative key resolution;
- genesis bootstrap-key path for early heights.

The v0.1 profile now freezes a 2,048-block key epoch and 64-block delay in `horen-consensus::profile`, consumed by `horen-pow`. The first 63 post-genesis blocks use the network bootstrap key; from height 64 onward the key comes from the designated ancestor on the candidate branch. The RandomX adapter uses the pinned `randomx-rs` light-mode API. The profile specifies:
- exact bytes hashed by RandomX for each block;
- whether Genesis itself is RandomX-mined or a deterministic unmined anchor;
- bootstrap-key derivation;
- key epoch length, delay, and ancestor selection at boundaries;
- behavior when an ancestor is unavailable;
- whether the key source is ancestor PoW digest or another explicitly defined block identifier;
- RandomX flags/mode and supported implementation compatibility;
- target comparison byte order and target-to-difficulty conversion.

The key resolver already requires the key ancestor from the candidate branch. Preserve this during reorgs. Never resolve a RandomX key from the active tip when validating a side branch.

The local miner must use exactly the same canonical header bytes, key selection, RandomX mode, target comparison, and target update function as the verifier.

## 6. Difficulty and cumulative work

The v0.1 code freezes these single-algorithm LWMA values:
- target block interval: 120 seconds;
- window: 60 intervals;
- median-time-past window: 11;
- solve-time clamp: 1 to 720 seconds;
- future-time limit: 360 seconds.

The values are now code constants. Deterministic independent vectors are still required for constant target, fast/slow blocks, solve-time clamps, timestamp regressions, MTP boundaries, integer rounding, target bounds, genesis-to-height-1 bootstrap, and competing branch histories.

Cumulative work must use one exact integer formula derived from the accepted target. Every node must compute byte-identical work. Chain selection compares cumulative work, not height or peer claims.

## 7. Transaction Root

Existing block-body code uses domain-separated BLAKE3 leaves:
- HOREN_COINBASE_LEAF_V1 || canonical_coinbase
- HOREN_TX_LEAF_V1 || canonical_transaction

Internal nodes use HOREN_TX_NODE_V1 || left || right, duplicating the final node for odd levels. Empty bodies use HOREN_TX_EMPTY_V1.

The implementation now uses V2 internal/empty domains and a `HOREN_TX_ROOT_V2` wrapper containing the u64 leaf count and tree root. This removes duplicate-last ambiguity between different leaf counts. A regression test covers the `[A,B,C]` versus `[A,B,C,C]` case.

All leaf payloads must be exact canonical bytes, never JSON, display strings, or platform-native structures. Coinbase ordering must be fixed.

## 8. State Root

Current ChainState commitment sorts nullifiers and output commitments and hashes the complete lists plus total issuance. It is deterministic for the current prototype, but is a flat commitment, not an authenticated updateable state tree.

The prototype now uses independent domain-separated Merkle sets for nullifiers and output commitments, sorted bytewise, with distinct leaf/node/empty/root domains and an explicit item count in each set root. The final state root binds both set roots and total issued units. Membership/non-membership proof APIs and a sparse authenticated key/value tree are not yet implemented.

A sparse Merkle tree is preferable if HOREN needs efficient membership and non-membership proofs for nullifiers and output commitments. Do not call the current flat digest a Merkle State Root. Freeze the selected tree and update rules with cross-implementation vectors.

## 9. Shielded transaction verification boundary

The current transaction envelope is bounded and canonical at the byte-encoding layer. It commits network, expiry, fee, nullifiers, output commitments and opaque proof bytes. It carries network ID, expiry height, fee, nullifiers, output commitments, and opaque proof bytes. Current state rejects duplicate nullifiers and duplicate output commitments.

The repository also has a pinned Orchard/Ironwood verification adapter. That adapter is not yet a complete HOREN transaction system:
- HOREN-specific canonical transaction parsing and bundle decoding are not wired end-to-end;
- ProofVerifier and CoinbaseProofVerifier traits are not backed by a demonstrated production node implementation;
- proof generation, wallet note construction/scanning, value-conservation integration, and complete sighash coverage remain to be integrated and tested;
- consensus must specify the accepted Orchard bundle/circuit version and upgrade policy.

Never ship an AcceptAll verifier or permissive fallback. Existing AcceptAll test doubles are test fixtures only and must never be used by the node runtime.

A production shielded transaction must prove authorization, value conservation, output validity, and binding to network ID, genesis ID, expiry, fees, and all transaction effects. Nullifiers must be checked against candidate branch state and inserted atomically only after every validation stage succeeds.

## 10. Block acceptance, reorg, and sync

The validation crate already contains branch-local validation helpers and storage activation paths. The node runtime has request/response transport and can serve canonical headers/blocks, but received responses are not yet shown to be scheduled, fully validated, inserted, and reorg-activated by the running node.

Required node integration:
1. Maintain bounded candidate-header records and ancestry metadata.
2. Validate headers against actual candidate parent branch, including timestamp, target, RandomX key ancestry, PoW, and cumulative work.
3. Schedule bounded body downloads with peer scoring, timeouts, retries, and per-peer limits.
4. Validate body, transaction root, every shielded proof, nullifiers, coinbase proof, subsidy, state root, and branch-local resulting state.
5. Persist block, delta, undo data, and candidate metadata atomically.
6. Activate best-work chain and roll state forward/backward atomically.
7. Recover candidate and active-chain metadata after restart.
8. Test multiple local node processes with divergent branches, invalid peers, dropped connections, restarts, and deterministic final state.

## 11. Research and provenance reviewed

Architecture references only; no source files were copied for this document.

- Bitcoin Core — MIT. Deterministic genesis/network parameters, block validation, chainwork, and transaction Merkle tree design. https://github.com/bitcoin/bitcoin
- Monero — BSD-3-Clause. RandomX integration, branch-aware chain validation, emission and transaction privacy engineering. https://github.com/monero-project/monero
- Tari — BSD-3-Clause. Modular Rust base node, wallet/miner separation, RandomX mining and LWMA operational experience. https://github.com/tari-project/tari ; https://rfc.tari.com/RFC-0131_Mining
- Zcash Zebra — Apache-2.0/MIT components. Staged structural, semantic, and contextual block validation; persistent state and competing-chain handling. https://github.com/ZcashFoundation/zebra
- Zcash Orchard — MIT/Apache-2.0 dual-licensed repository. Shielded Action format and proof verification reference; not a drop-in HOREN protocol. https://github.com/zcash/orchard
- Zcash Halo2 — MIT/Apache-2.0 dual-licensed repository. Proof-system implementation reference. https://github.com/zcash/halo2

Any future source reuse requires immutable commit pinning, exact file-level license review, retained notices, hashes, modification records, and security review. HOREN must remain independently buildable and must not require a remote upstream service at runtime.

## 12. Verification status and activation gate

At this review:
- cargo and rustc are not installed in the available execution environment;
- Rust compilation, formatting, unit tests, RandomX native execution, multi-process node tests, and fuzzing cannot be truthfully reported as passing;
- v0.1 monetary, difficulty and RandomX profile constants are now frozen in code, but no network-specific network ID, magic, timestamp, bootstrap key, founder recipient commitment or public Genesis ID has been generated;
- no founder secret or recipient commitment exists in the repository (and none should be generated there);
- no production Genesis ID can yet be stated because network-specific public inputs and the founder wallet commitment have not been generated;
- existing code is a prototype foundation, not a public-testnet-ready consensus implementation.

**Activation gate:** do not publish a production Genesis ID, mine public rewards, or invite external users until the profile is ratified, the genesis builder and full validation path are implemented, deterministic vectors pass on at least two independent implementations/platforms, production proof verifiers are wired fail-closed, and multi-node reorg/restart tests pass.

This proposal makes the remaining engineering work explicit and prevents accidental activation of unreviewed consensus assumptions.
