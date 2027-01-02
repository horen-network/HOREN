# HOREN Node Runtime Audit and Integration Plan v1

**Date:** 2027-01-02  
**Target branch:** `main`  
**Scope:** Rust workspace, node runtime, P2P synchronization, transaction pool, RPC, restart recovery, multi-node tests.  
**Status:** source audit completed; runtime implementation remains blocked on executable verification and several protocol integration contracts.

## Executive finding

The Rust workspace contains useful protocol and storage foundations, but it does not yet contain a runnable HOREN full-node service. The missing work is not just a `main.rs`: the system needs a long-lived orchestration layer that owns peer identity, drives the libp2p swarm, schedules request/response traffic, validates every received object against the correct parent branch, updates persistent storage, exposes read-only operational RPC, and coordinates bounded transaction relay.

Do not label the current workspace a complete node or claim that synchronization/mempool/RPC work is implemented.

## 1. Source audit

### Existing foundations

- `rust/Cargo.toml`: Rust 2024 workspace, minimum Rust 1.90, nine crates; workspace forbids unsafe code.
- `horen-network`: bounded canonical frame and message codecs, network/genesis handshake state machine, signed Gossipsub, Identify, Ping, Kademlia, authenticated TCP/Noise/Yamux and QUIC swarm builder.
- `horen-storage`: redb persistence for blocks, branch deltas, undo records, canonical height indexes and chain metadata; atomic canonical activation/reorganization; read APIs for tip, blocks and state.
- `horen-validation`: contextual block/body validation and node-facing `validate_and_store_block_with_derived_context`; it derives network, height, parent, median-time-past and target from stored ancestry and a genesis descriptor.
- `horen-consensus`: header encoding, target/work arithmetic and a ProofOfWork abstraction.
- `horen-protocol`: experimental transaction and coinbase envelopes plus abstract proof-verifier traits.

### Confirmed gaps

1. **No node executable or runtime crate.** The workspace members list contains only the nine library crates. No `horend` binary, service lifecycle, shutdown path, or configuration loader exists.
2. **No persistent peer identity.** `build_swarm` receives a caller-created libp2p keypair. No safe on-disk identity lifecycle, atomic write, permission policy, backup/rotation policy, or identity corruption handling is wired in.
3. **No request/response protocol.** Existing message payloads include GetHeaders, Headers, GetBlock, Block, Inventory, GetData and Transaction, but the libp2p behaviour does not expose a request-response behaviour or a scheduler that sends/answers these messages.
4. **No block synchronization state machine.** There is no header-first sync coordinator, locator progression, bounded in-flight request window, per-peer request accounting, timeout/stall handling, peer rotation, duplicate suppression, or reorg-aware sync controller.
5. **Gossipsub is relay, not block retrieval.** The existing `publish_frame` only publishes an encoded frame. A receiver must validate it; large block transfer, retries, backpressure, and request/response are not implemented.
6. **Kademlia routing is not operationally completed.** The behaviour uses `MemoryStore`, which is volatile. Identify must be explicitly connected to Kademlia by adding discovered peer addresses to the routing table; merely including both behaviours does not complete peer discovery.
7. **No mempool.** There is no bounded transaction pool, duplicate/replay index, conflict policy for nullifiers, expiry/eviction policy, peer-origin accounting, relay policy, or restart policy.
8. **No operational RPC.** No RPC crate/dependency or HTTP/JSON-RPC service is present. There is no API for health, chain tip, peers, sync status, transaction submission, or controlled shutdown.
9. **Consensus construction is not yet runnable from approved network parameters.** A node needs a fixed, validated genesis descriptor and concrete RandomX and shielded-proof verifier implementations. Production shielded proofs are explicitly not implemented; abstract verifier traits and permissive test doubles must never be used by a node.
10. **No reproducible Rust dependency lockfile was found at `rust/Cargo.lock`.** A lockfile should be generated and committed only from a real Cargo resolution/build environment; it must not be fabricated.
11. **No end-to-end multi-node evidence.** Unit tests for codecs and storage do not demonstrate discovery, synchronization, fork choice under live peer traffic, recovery, or network partition handling.

### Important trust boundary

`ChainStore::insert_block` is deliberately consensus-agnostic. It persists caller-supplied records and state deltas; it does not independently validate PoW, transaction proofs, header/body roots, or state transitions. Production callers must use the validation pipeline and must never expose raw storage insertion to untrusted network input.

The preferred existing validation entry point is `validate_and_store_block_with_derived_context`, but it still requires concrete, reviewed `ProofOfWork`, `ProofVerifier`, `CoinbaseProofVerifier`, and an approved `GenesisDescriptor`. No permissive verifier may be wired into a production binary.

## 2. External architecture research and reuse decision

No third-party source code was copied in this audit. The following projects were used as design references only.

| Project | Mechanism adopted as a design reference | License/provenance decision |
|---|---|---|
| Bitcoin Core / developer P2P guide | Headers-first synchronization, block locator, bounded parallel block downloads, inventory announcements, request/data separation, transaction relay | MIT project; documentation only, no code copied |
| rust-libp2p 0.57.1 | Authenticated encrypted transports, peer identity, Swarm event loop, Identify + Kademlia discovery, Gossipsub for announcements | MIT; existing HOREN dependency is pinned to 0.57.1; no new copied source |
| Paradigm Reth | Modular node orchestration separating networking, consensus, storage, RPC and transaction pool | Apache-2.0 OR MIT; architecture only, no code copied |

Additional project references already recorded in `UPSTREAM.md` include Zebra, Tari and Monero. They remain research targets, not authorization to copy their consensus or cryptographic code.

Any future source reuse must record immutable upstream revision, exact file paths and hashes, license notices, modifications, rationale and security review. Do not copy consensus, RandomX or shielded-proof code without a separate file-level provenance and compatibility review.

## 3. Target runtime architecture

The runtime must be an orchestration layer, not a second implementation of consensus rules.

```text
horend
  ├── Config + Genesis Loader
  ├── Persistent Peer Identity
  ├── Node Supervisor / Graceful Shutdown
  ├── P2P Swarm
  │    ├── Identify + Kademlia discovery
  │    ├── Gossipsub announcements
  │    └── Request/Response block and transaction transfer
  ├── Sync Coordinator
  │    ├── peer selection and scoring
  │    ├── header-first locator sync
  │    ├── bounded in-flight block requests
  │    └── timeout, retry and peer rotation
  ├── Validation Boundary
  │    └── derived-context validation + reviewed verifiers
  ├── ChainStore (redb)
  ├── Bounded Mempool
  └── Read-only RPC + controlled local admin methods
```

### Required invariants

- Network messages are untrusted hints. No announced or received block becomes canonical before complete consensus validation.
- Header synchronization and body synchronization are separate stages. Headers are checked for linkage, target, timestamp and cumulative work before bodies are requested.
- Download requests are bounded globally and per peer. A slow or malicious peer cannot hold the entire sync pipeline hostage.
- The canonical chain is selected only by the protocol's validated cumulative-work rule; storage activation remains atomic.
- Side-branch validation uses state reconstructed from that block's actual parent branch, never the active-tip state by assumption.
- Mempool acceptance is not consensus acceptance. A transaction must be revalidated when included in a block.
- Peer identity keys are private local state, not generated afresh on every restart.
- RPC must not expose arbitrary storage writes or bypass validation.
- Shutdown stops accepting new work, drains/cancels network tasks, flushes durable state and leaves a restartable database.
- No live asset, public testnet, or production-readiness claim is permitted until separate security and operational gates pass.

## 4. Implementation sequence and acceptance tests

### NR-1 — Runnable process and configuration
- Add `horend` binary and a dedicated runtime crate.
- Parse explicit network ID, magic, genesis descriptor, data directory, listen addresses, bootstrap peers and RPC bind policy.
- Validate configuration fail-closed; do not silently select invented consensus constants.
- Acceptance: invalid/missing genesis, duplicate/invalid listen addresses, unwritable data directory and malformed peer addresses fail with actionable errors.

### NR-2 — Persistent identity and supervised swarm
- Load or atomically create an Ed25519 libp2p identity in the data directory; restrict file permissions on supported Unix systems.
- Run the swarm under Tokio; handle listen, dial, connection, Identify, Ping, Kademlia and Gossipsub events.
- Add Identify-observed addresses to Kademlia explicitly; configure bounded routing and bootstrap behaviour.
- Acceptance: the same PeerId survives restart; corrupt identity fails closed; two nodes discover and reconnect after a process restart.

### NR-3 — Request/response and block synchronization
- Add a versioned libp2p request-response protocol for HOREN's existing canonical messages, with explicit request/response size limits.
- Implement locator/header sync, header validation, bounded block download windows, per-peer quotas, timeouts, retry and peer rotation.
- Use Gossipsub only for announcements; fetch block bodies through request/response.
- Acceptance: three nodes converge from genesis; late joiner catches up; duplicate announcements are harmless; stalled peer is replaced; malformed or wrong-network responses are rejected.

### NR-4 — Validation and persistent chain integration
- Bind the runtime only to approved genesis parameters and reviewed production verifier implementations.
- Call derived-context validation for every received block; never call raw `insert_block` from the network path.
- Reconcile in-flight requests and sync state after a reorg.
- Acceptance: invalid PoW, wrong parent, invalid roots, invalid coinbase, invalid proof, wrong network and insufficient cumulative work never become canonical; a valid heavier branch activates atomically.

### NR-5 — Bounded mempool and transaction relay
- Add a dedicated pool with transaction hash index, nullifier conflict index, expiry, size/byte caps, deterministic eviction, peer-origin limits and relay deduplication.
- Keep pool ephemeral initially; on restart rebuild only from explicitly configured wallet/local sources, not blindly trust persisted unconfirmed transactions.
- Acceptance: duplicates, conflicting nullifiers, expired and oversized transactions are rejected; pool caps are respected; valid transactions propagate to peers; included transactions are removed.

### NR-6 — RPC and restart recovery
- Expose read-only health, node identity, peers, chain tip, height, sync progress and block lookup.
- Gate mutating methods to loopback by default; transaction submission must pass mempool validation.
- Add graceful shutdown and restart recovery tests.
- Acceptance: RPC reports consistent state across restart; malformed requests are bounded; remote mutation is disabled by default.

### NR-7 — Multi-node adversarial harness
- Launch at least three independent processes with separate data directories and identities.
- Test partitions, reconnects, slow peers, peer churn, duplicate messages, malformed frames, invalid blocks, competing branches, heavier-chain reorg, abrupt kill and clean restart.
- Record exact toolchain, commands, logs and test outcomes. Run `cargo fmt --check`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings` in a clean Rust environment.

## 5. Current completion status

| Area | Status |
|---|---|
| Source-level audit | Completed for the inspected Rust workspace files |
| Architecture references | Completed; design research only |
| Runnable node process | Not implemented |
| Persistent peer identity | Not implemented |
| Request/response and sync scheduler | Not implemented |
| Mempool | Not implemented |
| Operational RPC | Not implemented |
| Restart and multi-node tests | Not implemented |
| Clean Cargo build/test | Not run; no Rust toolchain execution in this environment |

This document is an engineering audit and implementation contract. It is not evidence that the node runtime, network synchronization, or testnet exists.
