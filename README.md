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

The approved direction is a hard-capped supply, with post-genesis block subsidy paid only to miners. A one-time Founder Allocation may be created at genesis and must be included in the same supply cap and gradually unlocked under consensus-enforced vesting. Exact numerical parameters remain unapproved.

### Particle Redistribution Protocol (PRP)

The approved direction is a voluntary monthly redistribution of existing HOREN to randomly selected registered participants. Eligibility is intended to use anonymous credentials issued by multiple independent attesters. PRP does not create coins and remains disabled until privacy, Sybil-resistance, randomness, payout, and security requirements are implemented and independently reviewed.

## Current engineering status

The experimental Rust workspace includes RandomX verification primitives, a candidate LWMA difficulty function, cumulative-work arithmetic, redb-backed persistence with atomic branch state transitions, contextual block validation, and bounded P2P frame/handshake and payload codecs. The network crate includes an experimental libp2p swarm builder with authenticated TCP/QUIC transport, signed gossip, Identify, Ping, and Kademlia discovery.

This is not yet a complete validating node: persistent peer identity, a running node service, request scheduling, block/transaction synchronization, mempool, operational RPC, and end-to-end multi-node testing remain incomplete. The Rust workspace has not yet been verified by a working Rust toolchain in the current development environment.

The production shielded proof system, wallet and scanning, authenticated note tree, reproducible genesis, final monetary constants, consensus-enforced founder vesting, anonymous credential system, PRP, and complete Self-Defending Money enforcement are not implemented.

## Monetary and PRP specification

See [Monetary and PRP Profile v1](docs/architecture/monetary-prp-profile-v1.md) for approved economic direction, invariants, unresolved parameters, open-source research references, and activation gates. Earlier example values are not frozen consensus constants.

## Repository guide

| Path | Purpose |
|---|---|
| `spec/` | Machine-readable draft manifest, schema, and future test-vector requirements |
| `docs/architecture/` | Protocol architecture, subsystem boundaries, and design constraints |
| `docs/architecture/monetary-prp-profile-v1.md` | Authoritative approved monetary and PRP design direction |
| `docs/security/adversarial-test-catalog.md` | Adversarial test families and release blockers |
| `docs/development/workstream-plan-v1.md` | Engineering workstreams, dependencies, and acceptance gates |
| `docs/research/evidence-register.md` | Research evidence and source-reuse requirements |
| `docs/specification/protocol-envelope-v0.1.md` | Experimental shielded transaction envelope and state checks |
| `legacy/README.md` | Explicit boundary for the Bitcoin-derived C++ tree |
| `src/`, `test/`, `depends/` | Legacy Bitcoin Core-derived source and build foundation; not an HOREN protocol node |
| `rust/crates/horen-pow` | Pinned upstream RandomX verifier and delayed branch-relative key schedule |
| `rust/crates/horen-storage` | Experimental persistent block index, atomic genesis initialization primitive, state journal, undo records, and work-based reorg |
| `rust/crates/horen-network` | Bounded P2P codecs and experimental libp2p transport builder; no complete sync engine |
| `rust/` | Independent Rust workspace; not yet a full node |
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

The proposed genesis-block and first-start lifecycle is documented in [Genesis Block and Bootstrap ADR Draft v0.1](docs/architecture/genesis-block-bootstrap-adr-v0.1-draft.md). It is explicitly non-normative: genesis payload/state commitment algorithms, RandomX genesis semantics, exact monetary constants, and founder-allocation proof construction remain unresolved. The node must not initialize or advertise a network from placeholder configuration.
