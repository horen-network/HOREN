# ADR 0007: Shielded note-based transaction and state model

Status: **Accepted as the target architecture for the prototype; cryptographic suite remains gated.**

## Decision

HOREN's native transaction model will be a **shielded note-based UTXO model**. The ordinary payment path must keep sender/recipient linkage and values confidential. Publicly visible spend identifiers (nullifiers) prevent double-spending; output commitments and an append-only commitment tree let nodes validate membership without exposing note contents. Value conservation, authorization, fee payment, and note creation/spending must be proven and checked deterministically.

A transparent transaction path will not be the default. If a transparent or public recovery operation is ever supported, it must be an explicit protocol feature with a documented privacy cost, not an automatic fallback when private transaction construction fails.

## Design references, not inherited protocol

- Study Zcash Orchard's note, commitment, nullifier, key-derivation, and shielded-action design.
- Study Halo 2 as a candidate proving system and review its exact version, circuits, transcript, parameter assumptions, and implementation.
- Study Monero's wallet scanning, key separation, network metadata, and operational privacy lessons.
- Do not copy Zcash consensus, ZIP activation schedule, transaction versioning, pool identifiers, or network identity. Do not copy Monero's consensus or address model.

Orchard and Halo 2 are research foundations, not a drop-in HOREN protocol. HOREN needs its own domain separation, network binding, transaction envelope, fee rules, upgrade rules, wallet derivation scheme, and reviewed circuits. A proof-system library alone does not provide transaction privacy.

## Required invariants

1. Every transaction is bound to the HOREN network and protocol version.
2. No note can be spent twice; nullifier uniqueness is enforced in consensus state.
3. Value conservation and issuance are enforced with bounded integer arithmetic and cryptographic value constraints.
4. Malformed, non-canonical, wrong-network, expired-version, or invalid-proof transactions fail closed.
5. Wallet scanning and viewing-key disclosure are scoped and documented; remote-node and timing leakage are treated separately from on-chain privacy.
6. Proof verification has explicit CPU, memory, and size limits to prevent denial-of-service.
7. Privacy is preserved across fees, change, recovery, and any future PRP eligibility proof.
8. No silent transparent fallback is allowed.

## Implementation gates

- Freeze a full threat model for sender, recipient, amount, graph, wallet scanning, IP/peer, timing, and recovery metadata.
- Compare complete protocol constructions, not isolated primitives.
- Pin and review exact Orchard/Halo 2 source revisions, licenses, circuit versions, cryptographic parameters, and known advisories.
- Define HOREN-specific circuits and test vectors only after an independent cryptographic review.
- Benchmark proving and verification on mobile-class and ordinary desktop hardware.
- Add malformed-proof, invalid-encoding, value-conservation, duplicate-nullifier, wrong-network, and upgrade-boundary tests.
- Do not activate shielded transfers on a public network until the implementation and circuit have independent specialist review.

## Consequences

This is a higher-complexity design than transparent UTXO. It is selected because privacy by default is a core HOREN requirement, not an optional wallet feature. The first testnet may use valueless test assets and a deliberately limited feature set; it must not imply production privacy or security.

References:
- Orchard protocol ZIP: https://zips.z.cash/zip-0224
- Zcash protocol specification: https://zips.z.cash/protocol/protocol.pdf
- Halo 2: https://github.com/zcash/halo2
- Orchard implementation: https://github.com/zcash/orchard
- Monero technical specifications: https://docs.getmonero.org/technical-specs/
