# HOREN consensus profile v0.1 — engineering proposal

**Status: V0.1 ENGINEERING PROFILE FROZEN IN CODE — NOT YET PUBLIC-NETWORK ACTIVATED**

This document records the HOREN v0.1 engineering decisions now represented in source. The profile is frozen as a development target; it is not a public-network launch authorization. Independent implementation and platform verification remain required before activation.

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

| Parameter | Selected value | Rationale |
|---|---:|---|
| Maximum supply | 21,000,000 HOREN | Simple, auditable hard cap |
| Atomic precision | 100,000,000 units/HOREN | Familiar precision; integer-only consensus arithmetic |
| Founder allocation | 2,100,000 HOREN | Exactly 10% of cap; issued once at genesis, immediately spendable |
| Mining budget | 18,900,000 HOREN | Remaining 90% |
| Initial block subsidy | 9 HOREN | Geometric schedule sized against mining budget |
| Initial PoW target | 2^240 (big-endian target bytes `0001` followed by 30 zero bytes) | 65,535 expected hashes per block; LWMA adjusts after the initial window |
| Halving interval | 1,051,200 blocks | Approximately four years at 120 seconds |
| Reward schedule | floor(initial subsidy / 2^epoch) in atomic units | Deterministic integer arithmetic |
| Fees | Paid from existing transaction value to miner | Fees are not new issuance |

Every block clamps scheduled subsidy to the branch-local remaining mining budget. The final subsidy is clamped to the remaining budget, after which subsidy is zero. This prevents rounding or a partial final epoch from exceeding 21,000,000 HOREN.

The founder amount is derived as maximum_supply × 1,000 / 10,000 in atomic units. The selected cap is divisible by ten, so no fractional atomic-unit rounding is needed. The genesis builder must reject any supplied founder amount that is not exactly this derived amount.

The constants are implemented in code and covered by authored integer-arithmetic tests. The Rust tests have not been executed in this environment because the Rust toolchain is unavailable; therefore the profile is frozen as an engineering decision but not yet independently verified or activated on a public network.

## 3. Header and genesis serialization findings

The v0.1 block header is fixed at 170 bytes:

1. version: 2 bytes, little-endian
2. network ID: 16 bytes
3. height: 8 bytes, little-endian
4. previous block ID: 32 bytes
5. timestamp: 8 bytes, little-endian
6. transaction root: 32 bytes
7. state root: 32 bytes
8. target: 32 bytes, unsigned big-endian
9. nonce: 8 bytes, little-endian

The decoder rejects truncation, trailing bytes, and unsupported versions. The body v2 encoding is: version u16 LE, coinbase length u32 LE, optional canonical coinbase bytes, transaction count u32 LE, then each canonical transaction as length u32 LE plus bytes. Coinbase is always the first leaf; block bodies are bounded to 4 MiB.

The legacy `GenesisDescriptor` v1 still contains vesting fields and remains only for compatibility/fixtures. The node configuration now requires `GenesisDescriptorV2`, a 124-byte fixed-width descriptor that binds the v0.1 profile version and has no vesting or caller-supplied founder amount. Do not reinterpret v1 bytes in place.

### Genesis v2 construction

The v2 implementation provides `GenesisDescriptorV2`, `deterministic_genesis_id`, `initialize_genesis_state_v2`, `build_genesis_v2`, and conversion to an atomic storage record. The builder:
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

Normal block validation returns the RandomX digest of the canonical 170-byte header as the block ID. Genesis v2 is the deliberate exception: it is an unmined deterministic anchor with nonce zero and zero cumulative work. Its separate identifier binds descriptor, header and body.

The selected v2 rule is a distinct domain-separated Genesis ID: `BLAKE3(HOREN_GENESIS_ID_V2 || descriptor_commitment || canonical_header || body_length_le_u64 || canonical_body)`. Genesis is a deterministic unmined anchor with nonce zero. Normal block IDs from height one onward remain the RandomX digest of the canonical header. P2P identity, sync namespace, storage and configuration use the configured Genesis ID.

A real founder recipient commitment must be generated by the wallet from locally generated secret material. Do not generate or publish founder secrets in GitHub, configuration files, chat, or CI. Therefore a production Genesis ID cannot be finalized until the public recipient commitment and all other network inputs are fixed.

## 5. Frozen RandomX profile

Existing code contains:
- pinned randomx-rs 1.6.0 adapter;
- official upstream RandomX known-answer test data;
- candidate 2,048-block key epoch and 64-block key delay;
- candidate-branch-relative key resolution;
- genesis bootstrap-key path for early heights.

The initial target is fixed at 2^240, corresponding to 65,535 expected hashes per block. The v0.1 profile freezes a 2,048-block key epoch and 64-block delay in `horen-consensus::profile`, consumed by `horen-pow`:
- Heights 1–63 use the network-specific 32-byte bootstrap key from the Genesis descriptor.
- At height h ≥ 64, the key source height is `floor((h - 64) / 2048) * 2048`.
- The key is the 32-byte block ID at that height on the candidate branch (the deterministic Genesis ID for source height zero). Missing ancestry is a hard validation error.
- RandomX hashes exactly the canonical 170-byte block header.
- The pinned `randomx-rs` 1.6.0 adapter uses the light-mode cache/VM path with `RandomXFlag::FLAG_DEFAULT`.
- A proof is valid iff the 32-byte RandomX digest interpreted as unsigned big-endian is less than or equal to the header target.
- Genesis is not RandomX-mined; height one is the first PoW block.

The key resolver already requires the key ancestor from the candidate branch. Preserve this during reorgs. Never resolve a RandomX key from the active tip when validating a side branch.

The local bounded nonce miner uses the same canonical header bytes, candidate-branch key selection, RandomX engine and target comparison as verification. It returns no block when its caller-supplied attempt budget is exhausted.

## 6. Frozen difficulty and cumulative work

The v0.1 code freezes these single-algorithm LWMA values:
- target block interval: 120 seconds;
- window: 60 intervals;
- median-time-past window: 11;
- solve-time clamp: 1 to 720 seconds;
- future-time limit: 360 seconds.

The values are now code constants. Deterministic independent vectors are still required for constant target, fast/slow blocks, solve-time clamps, timestamp regressions, MTP boundaries, integer rounding, target bounds, genesis-to-height-1 bootstrap, and competing branch histories.

The initial target applies while fewer than 61 ancestry samples exist (the first 60 post-genesis blocks). Cumulative work per mined block is `floor(2^256 / (target + 1))`, computed exactly with 256-bit integer arithmetic; cumulative work is the checked sum. Genesis contributes zero work. Equal-work forks do not trigger a reorganization; only strictly greater cumulative work wins.

## 7. Transaction Root v2

Existing block-body code uses domain-separated BLAKE3 leaves:
- HOREN_COINBASE_LEAF_V1 || canonical_coinbase
- HOREN_TX_LEAF_V1 || canonical_transaction

V2 internal nodes use HOREN_TX_NODE_V2 || left || right, duplicating the final node for odd levels. Empty trees use HOREN_TX_EMPTY_V2. The final root is HOREN_TX_ROOT_V2 || leaf_count_u64_le || tree_root.

The implementation now uses V2 internal/empty domains and a `HOREN_TX_ROOT_V2` wrapper containing the u64 leaf count and tree root. This removes duplicate-last ambiguity between different leaf counts. A regression test covers the `[A,B,C]` versus `[A,B,C,C]` case.

All leaf payloads must be exact canonical bytes, never JSON, display strings, or platform-native structures. Coinbase ordering must be fixed.

## 8. State Root v5 and Orchard note tree

The v5 state commitment sorts nullifiers and output commitments independently and commits each set using a count-committing domain-separated Merkle tree. It additionally commits the Orchard note commitment tree root, its leaf count, and the 16-byte little-endian total-issued amount.

The branch-local state stores ordered Orchard note commitments and a canonical compact incremental frontier. On database recovery, the node reconstructs the frontier from the ordered leaves and rejects any mismatch. Each shielded transaction must use the exact Orchard anchor of its parent block. Transactions in a block all prove against that same parent anchor; coinbase outputs are appended first, followed by transaction outputs in canonical body order. This prevents a transaction from spending an output created in the same block.

The adapter can construct a membership witness from the ordered note commitments. A complete wallet still needs persistent note discovery, ownership tracking, witness refresh across reorgs, and secure note/key storage. The state commitment is not a general sparse key/value tree and does not provide generic proofs for arbitrary state keys.

## 9. Shielded transaction integration

The HOREN transaction envelope is bounded and canonical. Its proof field contains one canonical Ironwood V3 bundle encoded using the Zcash v6 bundle component grammar. The exact dependency versions are pinned in Cargo manifests: Orchard 0.17.0, zcash_primitives 0.32.1, zcash_protocol 0.12.1, and incrementalmerkletree 0.9.2.

The integrated verifier:
- decodes the canonical Ironwood V3 bundle and rejects trailing or oversized data;
- checks that the bundle's ordered nullifier and output-commitment lists exactly match the HOREN envelope;
- requires bundle value balance to equal the public HOREN fee;
- checks the Orchard anchor against the parent-block note-tree root;
- verifies Orchard authorization, proof and binding signatures using the HOREN-specific sighash;
- binds network ID, Genesis descriptor commitment, expiry height and canonical bundle effects;
- verifies coinbase bundles as output-only bundles, with an empty-tree anchor and value balance exactly equal to the negative consensus claim.

The shielded adapter now exposes real proof construction, coinbase proof construction, output trial decryption, note nullifier derivation, canonical Orchard frontier updates, and note membership-witness construction. The node configuration and runtime use the fail-closed Ironwood consensus verifier; synthetic test fixtures are not accepted as production proofs.

The remaining wallet work includes a hardened seed/key hierarchy, mnemonic recovery, long-term note scanning over full chain history, persistent witness refresh/reorg handling, transaction selection, fee policy and user-facing wallet integration. The Orchard integration is not independently audited and does not imply HOREN's entire privacy threat model is solved. Never ship an AcceptAll verifier or permissive fallback.

## 10. Block acceptance, reorg, and sync

The node runtime now requests bounded header batches, validates each candidate header against its actual parent branch and RandomX key ancestry, requests the corresponding block body, and performs full block validation before insertion. It verifies the transaction root, every shielded transaction, coinbase proof, subsidy, note-tree anchor, state root and cumulative-work transition. Validated blocks are stored with state deltas and undo data; the existing chain store activates only a strictly greater-work branch. The runtime can continue a multi-page header download using the last downloaded block hash.

A local testnet generator creates two independent loopback node configurations with the same proof-verified Genesis, a real shielded founder coinbase, and two RandomX-mined blocks on node 1; height two contains a real Orchard private transfer spending the founder note. The launch script starts both processes, waits for node 2 to receive and validate both blocks, stops them, and runs full canonical-chain verification.

Remaining network hardening includes peer scoring, explicit request timeout/retry policy, bounded orphan/candidate metadata beyond the existing chain store, invalid-peer penalties, network partition tests, and multi-node competing-branch/restart fault injection. The local testnet generator and script are implemented but have not been executed because the available environment has no Rust toolchain.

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
- Rust compilation, formatting, unit tests, RandomX native execution, the real Orchard proof round-trip test, and multi-process node tests cannot be truthfully reported as passing;
- the local testnet generator creates a disposable network and founder key only when executed on the user's own machine; no production founder key or production Genesis ID has been generated or committed;
- the checked-in JSON Genesis fixture deliberately contains a synthetic proof and is not accepted by node configuration;
- the local testnet launch and full-chain verification workflow is implemented but not yet executed;
- the implementation remains experimental and is not a public-testnet-ready or audited consensus release.

**Activation gate:** do not publish a production Genesis ID, mine public rewards, or invite external users until the v0.1 profile and genesis inputs are independently reviewed, the founder coinbase proof and wallet path are production-ready, node runtime sync/validation is wired end-to-end, deterministic vectors pass on at least two independent implementations/platforms, production proof verifiers are wired fail-closed, and multi-node reorg/restart tests pass.

This proposal makes the remaining engineering work explicit and prevents accidental activation of unreviewed consensus assumptions.
