# HOREN

**An independent Layer 1 protocol focused on privacy, resilient ownership, and transparent rules.**

HOREN is an experimental cryptocurrency and peer-to-peer network project. Its goal is to develop an independent protocol—not a token deployed on another network and not a rebranded existing coin.

> **Current status:** protocol design and engineering foundations. There is no production network, public testnet, audited wallet, or asset for real-world use. Do not send funds or treat proposed features as implemented.

## Core design goals

### Privacy by Default

Privacy is intended to be the normal transaction path, not an optional wallet setting. The design must consider sender and recipient privacy, amount confidentiality, transaction-graph leakage, wallet scanning, and network metadata. The production cryptographic construction remains unimplemented and requires independent review.

### Self-Defending Money

Funds should be protected by owner-defined spending limits, additional authorization for sensitive transfers, safeguards for unusual activity, compromised-key containment, and recovery without a central administrator. These protections must not depend only on wallet interface checks that an attacker with a stolen key can bypass.

### Monetary policy and Founder Allocation

The v0.1 engineering profile now fixes a 21,000,000 HOREN hard cap, 100,000,000 atomic units per HOREN, a one-time 2,100,000 HOREN founder allocation (10%) fully spendable from Genesis with no vesting, and an 18,900,000 HOREN miner issuance budget. The initial subsidy is 9 HOREN with 1,051,200-block halvings; the initial PoW target is 2^240 (65,535 expected hashes). These constants are implemented in code, but no network-specific founder commitment, Genesis ID, or public network has been activated.

### Founder Sovereign Recovery

The approved product direction is owner-controlled wallet recovery without guardians, custodians, hosted recovery services, or a central administrator. The current design draft proposes a 24-word BIP-39 recovery mnemonic and a 2-of-3 SLIP-39 backup set, with all shares remaining under the founder's exclusive physical control. The local wallet password only encrypts the wallet file; it is not the root of ownership. See [Founder Sovereign Recovery ADR Draft v0.1](docs/architecture/founder-sovereign-recovery-adr-v0.1.md).

Cryptographic recovery has a hard limit: if every recovery share is lost, the mnemonic is forgotten, and no copy of the root secret remains, access is irrecoverable. HOREN will not add a hidden administrator or identity-based backdoor to pretend otherwise.

### Particle Redistribution Protocol (PRP)

The approved direction is a voluntary monthly redistribution of existing HOREN to randomly selected registered participants. Eligibility is intended to use anonymous credentials issued by multiple independent attesters. PRP does not create coins and remains disabled until privacy, Sybil-resistance, randomness, payout, and security requirements are implemented and independently reviewed.

## Current engineering status

The experimental Rust workspace includes RandomX verification primitives, a candidate LWMA difficulty function, cumulative-work arithmetic, redb-backed persistence with atomic branch state transitions and genesis initialization primitives, contextual block validation, and bounded P2P frame/handshake and payload codecs. The node crate now contains a persistent peer identity, an experimental libp2p runtime, and a request/response path that can request headers and serve already-stored canonical headers/blocks.

This is not yet a complete validating node: incoming headers and blocks are not accepted into chain state, and full download scheduling, block-body validation, reorganization-aware synchronization, mempool, operational RPC, and end-to-end multi-node testing remain incomplete. The Rust workspace has not yet been verified by a working Rust toolchain in the current development environment.

The deterministic Genesis v2 descriptor/builder, hard-cap monetary profile, branch-aware RandomX key schedule, bounded local nonce miner, transaction count-committing Merkle root, state Merkle-set root, and branch-derived block acceptance/storage path now have prototype implementations and authored tests. Production Orchard transaction parsing/proof generation, wallet and note scanner, authenticated note membership proofs, production node verifier wiring, anonymous credential system, PRP, and complete Self-Defending Money enforcement remain incomplete.

## Monetary and PRP specification

See [Consensus Profile v0.1](docs/consensus/consensus-profile-v0.1-proposal.md) for the frozen engineering constants and activation gates, and [Monetary and PRP Profile v1](docs/architecture/monetary-prp-profile-v1.md) for the wider economic direction and PRP design. The v0.1 profile is not yet a launched network.

## Founder Allocation and recovery specifications

- [Founder Allocation architecture](docs/architecture/founder-allocation.md)
- [Founder Sovereign Recovery ADR Draft v0.1](docs/architecture/founder-sovereign-recovery-adr-v0.1.md)

## Repository guide

| Path | Purpose |
|---|---|
| `spec/` | Machine-readable draft manifest, schema, and future test-vector requirements |
| `docs/architecture/` | Protocol architecture, subsystem boundaries, and design constraints |
| `docs/architecture/monetary-prp-profile-v1.md` | Authoritative approved monetary and PRP design direction |
| `docs/architecture/founder-allocation.md` | Approved 10% immediate Founder Allocation direction and implementation requirements |
| `docs/architecture/founder-sovereign-recovery-adr-v0.1.md` | Owner-controlled recovery design and threat model |
| `docs/security/adversarial-test-catalog.md` | Adversarial test families and release blockers |
| `docs/development/workstream-plan-v1.md` | Engineering workstreams, dependencies, and acceptance gates |
| `docs/research/evidence-register.md` | Research evidence and source-reuse requirements |
| `docs/specification/protocol-envelope-v0.1.md` | Experimental shielded transaction envelope and state checks |
| `legacy/README.md` | Explicit boundary for the Bitcoin-derived C++ tree |
| `src/`, `test/`, `depends/` | Legacy Bitcoin Core-derived source and build foundation; not an HOREN protocol node |
| `rust/crates/horen-pow` | Pinned upstream RandomX verifier and delayed branch-relative key schedule |
| `rust/crates/horen-storage` | Experimental persistent block index, atomic genesis initialization primitive, state journal, undo records, and work-based reorg |
| `rust/crates/horen-network` | Bounded P2P codecs and experimental libp2p transport builder |
| `rust/crates/horen-node` | Experimental node process, persistent peer identity, libp2p runtime, and partial request/response sync |
| `rust/` | Independent Rust workspace; not yet a full validating node |
| `tools/horen_spec/`, `tests/horen_spec/` | Manifest validator and regression tests |

## Validate the current specification

Requirements: Python 3.10 or newer. The specification checks use only the Python standard library.

```bash
python3 -m unittest discover -s tests/horen_spec -v
python3 tools/horen_spec/validate.py spec/protocol.json
```

A passing result verifies only the manifest's structural and safety invariants. It does not establish consensus correctness, cryptographic security, node readiness, or launch readiness.

## Licensing and source provenance

This repository contains third-party source components. Their original copyright and license notices must remain intact. See [COPYING](COPYING) and [UPSTREAM.md](UPSTREAM.md) for the source provenance and licensing record.

## Genesis construction status

The current v0.1 Genesis implementation is described in [Consensus Profile v0.1](docs/consensus/consensus-profile-v0.1-proposal.md) and the deterministic vector at [genesis-v2.json](docs/consensus/vectors/v0.1/genesis-v2.json). Genesis v2 is a deterministic unmined anchor (nonce zero); RandomX mining begins at height one. The node configuration requires a 124-byte v2 descriptor. A production founder proof, network-specific public inputs, Rust build/test verification, and multi-node synchronization tests are still required before launch.
