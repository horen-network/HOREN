# HOREN

**An independent Layer 1 protocol focused on privacy, resilient ownership, and transparent rules.**

HOREN is an experimental cryptocurrency and peer-to-peer network project. Its goal is to develop an independent protocol—not a token deployed on another network and not a rebranded existing coin.

> **Current status:** protocol design and engineering foundations. There is no production network, public testnet, audited wallet, or asset for real-world use. Do not send funds or treat proposed features as implemented.

## Core design goals

### Privacy by Default

Privacy is intended to be the normal transaction path, not an optional wallet setting. The design must consider sender and recipient privacy, amount confidentiality, transaction-graph leakage, wallet scanning, and network metadata. The cryptographic construction is not yet selected and must receive independent review.

### Self-Defending Money

Funds should be protected by owner-defined spending limits, additional authorization for sensitive transfers, safeguards for unusual activity, compromised-key containment, and recovery without a central administrator. These protections must not depend only on wallet interface checks that an attacker with a stolen key can bypass.

### Particle Redistribution Protocol (PRP)

PRP is a proposed, voluntary redistribution mechanism for participating holders. It is not active. Eligibility, opt-in and exit, privacy, Sybil resistance, randomness, economic limits, and payout rules must be specified and independently reviewed before any implementation or activation.

## What is—and is not—decided

The prototype direction is permissionless RandomX-based Proof of Work and a shielded note-based UTXO model. These are architecture decisions for research and prototype work, not mainnet security approvals.

The experimental Rust workspace includes RandomX verification primitives, a candidate LWMA difficulty function, cumulative-work arithmetic, redb-backed persistence with atomic branch state transitions, contextual block validation, and a bounded P2P frame/handshake codec and canonical header, block, inventory, transaction, ping, and reject payload codecs. The network crate now also provides an experimental libp2p swarm builder with authenticated TCP/QUIC transport, signed gossip, Identify, Ping, and Kademlia discovery. It is not yet a running node service or a block/transaction synchronization engine. The Rust workspace is not yet a complete validating node.

The exact difficulty and fork-choice rules, cryptographic circuits and parameters, genesis, issuance, supply, fees, recovery thresholds, P2P identity, and PRP economics remain open. No inherited Bitcoin defaults fill these gaps. A feature is not implemented merely because it appears in a design document.

## Repository guide

| Path | Purpose |
|---|---|
| `spec/` | Machine-readable draft manifest, schema, and future test-vector requirements |
| `docs/architecture/` | Protocol architecture, subsystem boundaries, and design constraints |
| `docs/security/adversarial-test-catalog.md` | Adversarial test families and release blockers |
| `docs/development/workstream-plan-v1.md` | Engineering workstreams, dependencies, and acceptance gates |
| `docs/research/evidence-register.md` | Research evidence and source-reuse requirements |
| `docs/research/bitcoin-core-license-inventory.md` | Expanded static license and provenance audit |
| `docs/specification/protocol-envelope-v0.1.md` | Experimental shielded transaction envelope and state checks |
| `legacy/README.md` | Explicit boundary for the Bitcoin-derived C++ tree |
| `docs/adr/` | Architecture Decision Records and unresolved decisions |
| `docs/development/` | Implementation stages, release gates, repository governance, and main-integration audit |
| `docs/development/legacy-bitcoin-core-reference-map.md` | Navigation map for auditing and isolating the legacy Bitcoin Core-derived C++ tree |
| `src/`, `test/`, `depends/` | Legacy Bitcoin Core-derived source and build foundation; not an HOREN protocol node |
| `rust/crates/horen-pow` | Pinned upstream RandomX verifier and delayed branch-relative key schedule |
| `rust/crates/horen-storage` | Experimental persistent block index, state journal, undo records, and atomic work-based reorg |
| `rust/crates/horen-network` | Canonical bounded P2P frame codec and network/genesis handshake; no live transport or peer sync yet |
| `rust/` | Independent Rust workspace; not yet a full node |
| `tools/horen_spec/`, `tests/horen_spec/` | Manifest validator and regression tests |

## Validate the current specification

Requirements: Python 3.10 or newer. The specification checks use only the Python standard library.

```bash
python3 -m unittest discover -s tests/horen_spec -v
python3 tools/horen_spec/validate.py spec/protocol.json
```

A passing result verifies only the manifest's structural and safety invariants. It does not establish consensus correctness, cryptographic security, node readiness, or launch readiness.

## How decisions and contributions work

Ideas, issues, and code proposals are welcome. The intended workflow is reviewed changes with merge decisions reserved to project maintainers. Branch-protection settings are managed in GitHub and must be checked before each release; direct pushes may be possible when protection is disabled. See [repository governance](docs/development/repository-governance.md). Opening a pull request does not imply approval.

Before implementation, proposals should explain the problem, alternatives, security and privacy implications, tests, and any unresolved assumptions. See [Contributing](CONTRIBUTING.md), [repository governance](docs/development/repository-governance.md), the [stage-gated implementation plan](docs/development/implementation-plan.md), and the [engineering workstreams](docs/development/workstream-plan-v1.md).

## Security and responsible disclosure

Do not publish exploitable vulnerabilities, private keys, recovery secrets, or sensitive user data in public issues or pull requests. Follow [SECURITY.md](SECURITY.md) for reporting guidance.

## Licensing and source provenance

This repository contains third-party source components. Their original copyright and license notices must remain intact. See [COPYING](COPYING) and [UPSTREAM.md](UPSTREAM.md) for the source provenance and licensing record.
