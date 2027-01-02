# HOREN Genesis Block and Bootstrap — ADR Draft v0.1

> **Superseded for Genesis v0.1 implementation:** This earlier draft predates the frozen engineering profile and still mentions founder vesting. HOREN v0.1 uses the vesting-free 124-byte GenesisDescriptorV2, a deterministic unmined height-zero anchor, and the Genesis ID defined in [Consensus Profile v0.1](../consensus/consensus-profile-v0.1-proposal.md). Founder allocation is 10% and immediately spendable. Use the v2 code/specification for current implementation work; this ADR remains historical design context.

**Status:** design draft; not an approved consensus specification.  
**Workstream:** NR-4.1 / NR-4.2.  
**Normative effect:** none. This document does not authorize a genesis profile, network launch, or consensus change.

## 1. Purpose

Define the construction and first-start lifecycle that must exist before a HOREN node can safely initialize an empty chain database or accept synchronized blocks. The goal is reproducibility: independent implementations given the same approved network profile must produce byte-identical genesis data, the same genesis block ID, and the same initial state.

This draft deliberately separates a proposed construction from the protocol decisions that remain unapproved. No example value in this document is a network constant.

## 2. Current implementation facts

The current Rust implementation already provides:

- `GenesisDescriptor::encode/decode`, with a versioned fixed-order encoding and a BLAKE3 descriptor commitment under `HOREN_GENESIS_DESCRIPTOR_V1`.
- Descriptor fields for network ID, timestamp, initial PoW target, RandomX bootstrap key, monetary parameters, and optional founder recipient commitment and vesting schedule.
- A 170-byte `BlockHeader` v1 containing network ID, height, parent ID, timestamp, transaction root, state root, target, and nonce.
- `validate_header_hash`, which currently returns the supplied PoW engine's digest as the block ID after contextual checks.
- `ChainStore::insert_block`, which persists a record and state delta; for a parentless record it requires height zero and nonzero cumulative work.
- `ChainStore::activate_tip`, which separately selects a candidate and applies canonical state/index changes.

These pieces are not yet a reproducible genesis implementation. In particular, descriptor commitment is not currently bound to a constructed genesis block, the genesis PoW rule is not wired to the descriptor bootstrap key, and insertion plus activation are separate database transactions.

## 3. Candidate construction model

The following model is recommended for further specification work, but is not normative yet.

### 3.1 Network profile input

A network profile must contain exactly one canonical encoded `GenesisDescriptor` plus the expected genesis block ID. The node must reject:
- a descriptor that does not decode canonically;
- a descriptor whose network ID differs from the configured network ID;
- a configured genesis ID that differs from the ID recomputed from the constructed genesis block;
- any unrecognized descriptor or genesis-block version.

The profile must be distributed as immutable, reviewable data. It must not be generated from local wall-clock time, random startup values, or mutable remote configuration.

### 3.2 Genesis block envelope

Candidate fields are the existing v1 `BlockHeader` plus a separately versioned genesis payload:

| Field | Candidate rule |
|---|---|
| Header version | Existing `HEADER_VERSION`; any change requires a new version |
| Network ID | Exact descriptor network ID |
| Height | Zero |
| Parent block | All-zero 32-byte value |
| Timestamp | Exact descriptor timestamp |
| Target | Exact descriptor initial target |
| Nonce | Fixed-width field, included in canonical header encoding |
| Genesis payload | Contains the exact canonical descriptor bytes and the genesis allocation/state initialization record |
| Transaction root | Commits to the canonical genesis payload under a separately specified tree/hash construction |
| State root | Commits to the deterministic initial state after the genesis transition |

The genesis payload must not contain secrets, founder spending keys, wallet seeds, or private recovery material. Founder allocation must be represented by the same privacy-preserving state model intended for normal use; a public address or transparent fallback is not an acceptable shortcut.

### 3.3 Descriptor binding and block ID

The block must commit to the complete descriptor, not merely copy a network ID from it. The recommended direction is to include the descriptor bytes in the genesis payload and commit to that payload through the header's transaction-root field. The initial state commitment must independently commit to the result of applying the genesis transition.

The current header validator treats the PoW digest as the block ID. A candidate consistent path is therefore:
1. construct the canonical genesis payload;
2. derive the payload commitment and initial state commitment;
3. construct the height-zero header with the descriptor's network ID, timestamp and initial target;
4. compute the genesis PoW digest using a precisely specified RandomX bootstrap-key rule;
5. require the digest to satisfy the initial target;
6. use that digest as the genesis block ID.

This path is only a recommendation. It cannot be implemented as consensus until the hash/tree algorithms, RandomX genesis key rule, genesis PoW requirement, and canonical payload encoding are fixed. In particular, a descriptor commitment and a genesis block ID are distinct values and must never be treated as interchangeable.

## 4. Decisions that remain open

The following are consensus decisions and must be explicitly resolved before code can freeze:

1. **Genesis block ID:** use the current PoW digest convention, or introduce a distinct header/block hash. Recommendation: preserve the existing PoW-digest block-ID convention unless a security analysis finds a concrete reason not to.
2. **Genesis PoW:** require a RandomX proof against the initial target, or define a special non-mined genesis exception. Recommendation: do not introduce a PoW exception without an explicit threat analysis; if mined, specify the exact bootstrap-key use and nonce search domain.
3. **RandomX bootstrap key:** specify whether the descriptor key is used directly for genesis only, or is the root of a delayed branch-relative schedule. It must not be miner-selectable.
4. **Payload commitment:** select the exact canonical encoding, hash function, domain separation, Merkle construction, empty-tree semantics, and length limits for genesis payload and transaction root.
5. **Initial state commitment:** select the exact state tree, leaf/key encoding, empty-root constant, ordering, and domain separation.
6. **Founder allocation:** specify zero/nonzero handling, note commitment creation, vesting state, and proof requirements. A nonzero founder allocation cannot be initialized using an always-accept verifier or a placeholder proof.
7. **Monetary profile:** approve exact supply cap, atomic-unit precision, initial subsidy, halving/reduction boundaries, rounding, and founder allocation parameters before producing a real network profile.
8. **Genesis timestamp and target:** freeze exact values per network and define how their validity is independently checked.
9. **Network identity:** specify the relationship among network ID, magic bytes, protocol version, descriptor commitment, and genesis block ID.
10. **State transition:** specify the exact initial state changes and their encoding, including issuance accounting and founder vesting state.

The existing monetary profile explicitly leaves the numerical values open. They must not be inferred from Bitcoin, Monero, or earlier illustrative HOREN examples.

## 5. NR-4.2 startup and persistence design

Once the genesis format is approved, startup should follow this fail-closed state machine:

### Empty database

1. Load and validate the immutable network profile.
2. Decode and re-encode the descriptor; require byte-for-byte canonical equality.
3. Construct the genesis payload and deterministic initial state without network input.
4. Compute payload/state commitments and construct the genesis header.
5. Run the exact genesis PoW/hash validation specified by the frozen profile.
6. Compare the recomputed genesis block ID with the configured genesis block ID.
7. Persist the genesis block, initial state delta, genesis metadata, canonical height-zero index, and chain tip atomically.
8. Only after the transaction commits may the node advertise the chain as initialized or request post-genesis headers.

### Existing database

1. Read the stored genesis metadata and canonical height-zero record.
2. Reconstruct the expected genesis block from the configured immutable profile.
3. Recompute the descriptor commitment, payload/state commitments, and genesis block ID.
4. Require equality of the stored genesis ID, stored canonical genesis ID, and configured genesis ID.
5. Fail startup on any mismatch, malformed record, missing metadata, or inconsistent initial state. Never silently reset or overwrite an existing database.

### Atomicity requirement

The current `insert_block` and `activate_tip` operations are separate transactions. A genesis-specific storage operation should atomically write:
- the genesis block record;
- its initial state delta and undo baseline;
- genesis metadata;
- canonical height 0;
- chain tip metadata;
- the initial state entries.

A crash must leave either a completely uninitialized database or a completely initialized genesis database. A half-initialized database must be detected and fail closed. The storage layer now exposes `ChainStore::initialize_genesis`, which writes the block, delta, undo baseline, genesis metadata, canonical height-zero index, tip metadata, and initial state in one redb write transaction. It rejects any database that is not completely empty. The caller must still validate the genesis consensus data before invoking it. Crash/reopen and refusal-on-existing-data tests have been added, but they have not yet been executed in this environment.

## 6. Required deterministic vectors

Before implementation is considered complete, publish language-neutral vectors containing:
- canonical descriptor bytes and descriptor commitment;
- canonical genesis payload bytes;
- transaction/payload root and initial state root;
- exact 170-byte header bytes;
- RandomX key derivation result and PoW digest;
- target comparison result;
- final genesis block ID;
- exact initial state key/value set and issuance accounting;
- full serialized genesis block bytes.

Negative vectors must cover descriptor byte mutations, wrong network ID, nonzero parent, nonzero height, changed timestamp/target/nonce, payload truncation/trailing bytes, reordered state leaves, altered founder commitment/vesting, wrong bootstrap key, invalid PoW, and configured-genesis mismatch. Include cross-implementation vectors before testnet.

## 7. Implementation boundaries

Until the above decisions are frozen:
- do not create or activate a real HOREN genesis block;
- do not fill the node config template with invented network values;
- do not bypass RandomX or shielded proof verification;
- do not accept a peer-provided genesis as authoritative;
- do not reset a non-empty database to recover from mismatch;
- do not mark the node as synchronized or ready for mining.

NR-4.1 is therefore **drafted, not specified**. NR-4.2's **atomic storage primitive is implemented**, but end-to-end genesis construction, consensus validation, startup initialization, and crash testing remain incomplete. The production proof-verifier blockers remain independent and still prevent safe block-body acceptance.

## 8. Open-source architecture research

Reviewed for this draft; architecture references only, no source files copied or adapted:

- **Bitcoin Core** — `src/kernel/chainparams.cpp` constructs a deterministic genesis block and asserts the resulting block hash; `src/validation.cpp` loads the configured genesis into block storage. Useful for explicit network parameters and startup consistency checks. Project license: MIT. References: https://github.com/bitcoin/bitcoin/blob/master/src/kernel/chainparams.cpp and https://github.com/bitcoin/bitcoin/blob/master/src/validation.cpp
- **Monero** — `src/cryptonote_core/blockchain.cpp` creates the network-specific genesis block when the database is empty and submits it through the block-addition path. Its source also documents historical special cases; HOREN should not copy those semantics. Project license: BSD-3-Clause. Reference: https://github.com/monero-project/monero/blob/master/src/cryptonote_core/blockchain.cpp
- **Paradigm Reth** — separates genesis initialization into an explicit `init` command that initializes the database from a chain specification. Useful for separating network profile parsing from database initialization. Project license: Apache-2.0 OR MIT. References: https://github.com/paradigmxyz/reth and https://reth.rs/docs/src/reth_cli_commands/init_cmd.rs.html

No third-party source code, consensus rules, genesis constants, or transaction formats were imported. These projects are not protocol-compatible with HOREN.
