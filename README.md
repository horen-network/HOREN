# HOREN

**An independent Layer 1 protocol focused on privacy, resilient ownership, and transparent rules.**

HOREN is an experimental cryptocurrency and peer-to-peer network project. Its goal is to develop an independent protocol—not a token deployed on another network and not a rebranded existing coin.

> **Current status:** protocol design and engineering foundations. There is no production network, public testnet, audited wallet, or asset for real-world use. Do not send funds or treat proposed features as implemented.

## Core design goals

### Privacy by Default

Privacy is intended to be the normal transaction path, not an optional wallet setting. The Rust prototype now pins the Orchard Ironwood V3 circuit and canonical v6 bundle codec, generates and verifies real shielded proofs, binds authorization to HOREN network/Genesis/height context, checks value balance, tracks nullifiers, decrypts wallet outputs, and maintains the Orchard note commitment frontier and witnesses. This is an experimental integration, not an audited wallet or production-ready privacy network.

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

The Rust workspace now includes a proof-verified Genesis v2 builder, frozen hard-cap monetary constants, branch-aware RandomX validation and local mining, deterministic transaction commitments, and a branch-local Orchard note commitment tree. The shielded adapter uses the pinned Orchard Ironwood V3 circuit with canonical v6 bundle serialization, real proof generation and verification, HOREN-specific sighashes, value-conservation checks, note decryption, nullifier derivation, and membership-witness construction. The protocol state persists ordered note commitments and a canonical frontier, checks transaction anchors against the parent block's Orchard root, and updates that tree in canonical block order.

The node runtime now validates remote headers with branch-derived RandomX keys, requests corresponding block bodies, performs full consensus, shielded transaction and coinbase validation, stores accepted blocks, and activates higher-work branches through the existing atomic chain store. It includes a full canonical-chain verification command. A local testnet generator creates two independent loopback node configurations, real Orchard Genesis/miner coinbase proofs, and two RandomX-mined blocks, the second containing a real private transfer; a launch script starts both nodes, waits for synchronization, then runs full chain verification.

This remains an experimental protocol implementation. The local testnet workflow and Rust tests have been authored but not executed in this environment because cargo/rustc are unavailable. No public testnet or production network has been launched. The workspace now contains an initial wallet core (BIP-39/ZIP-32 testnet key hierarchy, 2-of-3 SLIP-39 recovery, encrypted mnemonic/checkpoint backups, canonical block scanning, witness journal, Orchard transaction construction and fee estimation), a bounded mempool and local authenticated RPC, gossipsub validation/peer scoring, a BBS+ credential issuance/presentation prototype, a pinned-drand verifier and deterministic PRP payout calculator. These additions are not yet compiled or integrated into a verified end-to-end network. Mainnet key parameters, SLIP-39, durable note storage, complete Sybil/Eclipse protection, consensus-bound Self-Defending Money, decentralized credential issuance, on-chain PRP funding/payouts, independent crypto audit and full adversarial test runs remain unfinished.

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
| `rust/crates/horen-node` | Node process, persistent identity, validated block sync, RPC/mempool integration, reconnect and peer-scoring foundation, local testnet generation, and canonical-chain verification |
| `rust/crates/horen-wallet` | BIP-39/ZIP-32 testnet key hierarchy, encrypted backups/checkpoints, private scanning, witness journal, Orchard transaction construction and fee estimation |
| `rust/crates/horen-mempool` | Bounded transaction admission, fee/expiry/anchor checks and nullifier conflict tracking |
| `rust/crates/horen-rpc` | Authenticated loopback HTTP status, mempool and transaction submission API |
| `rust/crates/horen-policy` | Ed25519 owner/step-up authorization and owner-held delayed recovery primitives; not consensus-integrated |
| `rust/crates/horen-prp` | BBS+ credential prototype, pinned drand verification and deterministic disabled-by-default payout calculation |
| `rust/` | Independent experimental validating-node workspace pinned to Rust 1.95.0; build and runtime tests not yet verified |
| `tools/consensus-vectors/` | Independent Python monetary schedule and canonical transaction-envelope reference vectors |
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

Genesis v2 is a deterministic unmined anchor (nonce zero); RandomX mining begins at height one. Node configuration requires a 124-byte v2 descriptor, canonical header/body, and a cryptographically valid Orchard founder coinbase proof. The JSON file at [genesis-v2.json](docs/consensus/vectors/v0.1/genesis-v2.json) is only a serialization input fixture with a deliberately synthetic proof; it is not a valid Genesis vector or launch configuration.

To generate a disposable local-only two-node testnet with real Orchard proofs and two RandomX-mined blocks, including a private transfer, run:

```bash
cargo run --manifest-path rust/Cargo.toml -p horen-node -- --create-local-testnet --config ./horen-local-testnet.toml
bash scripts/run-local-testnet.sh ./horen-local-testnet.toml
```

The generator writes separate node configurations and a testnet-only founder key. Do not reuse that key or the generated network for production. The script starts both loopback nodes, waits for Node 2 to synchronize, stops them, and runs `--verify-chain` against Node 2. This workflow and its tests are implemented but have not yet been executed here because the current environment has no Rust toolchain.
