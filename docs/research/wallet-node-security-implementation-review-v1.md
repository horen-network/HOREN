# Wallet, node, network security and PRP implementation review v1

**Date:** 2027-01-02  
**Repository baseline:** `main` at `0de9ee6f9acb8281a245b82e8603a56b1e1c8fbee16e0270951954261f2d0317`  
**Status:** architecture and source review recorded; requested subsystems are not yet complete or independently verified. This document is not a claim of implementation.

## 1. Scope and non-negotiable invariants

This review covers the requested wallet, transaction ingress, P2P hardening, Self-Defending Money, PRP, independent vectors, cryptographic review, Genesis identity and reproducible-build work.

The following existing HOREN decisions remain unchanged:

- Independent HOREN Layer 1; privacy is the default.
- RandomX PoW is the only post-Genesis issuance mechanism.
- Hard cap: 21,000,000 HOREN; founder allocation: exactly 10%, fully spendable from Genesis, no vesting.
- The founder's secret material is generated and retained locally; never place it in source control, configuration, logs, hosted services or chat.
- PRP remains disabled. A beacon being available is not an activation condition.
- Do not add a transparent fallback, permissive verifier, hidden administrator, custodian recovery path or privileged spend override.
- Do not change consensus rules without normative specification and independent vectors.

## 2. Open-source research and reuse decisions

The projects below were examined for concrete mechanisms. This pass is architecture research only: no source files were copied. Any future code import must pin an immutable upstream revision, record file hashes and exact licenses, retain notices, document modifications, review transitive dependencies and obtain security review.

### 2.1 Wallet and mnemonic recovery

**Bitcoin Core — MIT.** Reference: https://github.com/bitcoin/bitcoin  
Useful mechanisms: deterministic keychain restoration, wallet seed separation from local wallet encryption, explicit wallet backup/restore behavior. HOREN must not inherit Bitcoin's transparent UTXO wallet format for Orchard notes.

**Monero — BSD-3-Clause (project-level).** Reference: https://github.com/monero-project/monero  
Useful mechanisms: deterministic mnemonic restoration, separation of spend and view capabilities, account/subaddress derivation, and explicit wallet/network metadata threat surfaces. HOREN should use these as design references, not import Monero's CryptoNote key formats into Orchard.

**rust-bip39 2.2.2 — MIT OR Apache-2.0.** Reference: https://github.com/rust-bitcoin/rust-bip39/tree/v2.2.2  
Useful mechanism: maintained BIP-39 encoding/validation and seed derivation with zeroization support. The library does not implement SLIP-39 threshold backup shares. Do not write a custom mnemonic or Shamir implementation as a shortcut.

**Orchard 0.17.0 — MIT OR Apache-2.0.** Reference: https://github.com/zcash/orchard/tree/0.17.0  
Useful mechanisms: ZIP-32 Orchard spending-key derivation, full/incoming viewing keys, indexed address derivation, note decryption and nullifier derivation. HOREN now has an initial testnet-only wallet crate using these APIs. Orchard 0.17.0's `zeroize` feature zeroizes spending and spend-authorizing keys; view-key handling still needs an explicit memory-lifetime design.

**slip39-core 0.1.5 — Apache-2.0.** Reference: https://github.com/ironbirdlabs/slip39-core  
Useful mechanisms: standard SLIP-39 mnemonic share encoding, 2-of-3 Shamir split/recovery, OS CSPRNG, zeroizing secret buffers and published reference vectors. HOREN uses it to split the 256-bit BIP-39 entropy into one group of three shares with a two-share threshold. HOREN fixes the SLIP-39 passphrase to empty and iteration exponent to 1; restore checks the header/cost before decryption. This is a dependency, not copied source.

**Zcash incrementalmerkletree 0.9.2 — MIT OR Apache-2.0.** Reference: https://github.com/zcash/incrementalmerkletree  
Useful mechanisms: append-only commitment trees and incrementally updatable witnesses. HOREN already uses this at protocol/state level. A wallet must still persist its own note positions, witnesses and rollback checkpoints, and must process every commitment in canonical order.

**Recovery decision boundary:** the wallet now creates a 24-word BIP-39 phrase from 256-bit entropy and can split that entropy into three standard SLIP-39 shares with a 2-of-3 threshold. The SLIP-39 passphrase is fixed empty because a wrong passphrase is not detectable by the standard; a separate optional BIP-39 passphrase must be supplied at restore and the wallet fingerprint checked. The HOREN ZIP-32 coin type remains provisional testnet-only. No custom SLIP-39 implementation is permitted.

### 2.2 Node transaction admission and P2P

**Bitcoin Core — MIT.** References: https://github.com/bitcoin/bitcoin/blob/master/src/validation.cpp ; https://github.com/bitcoin/bitcoin/blob/master/src/txmempool.cpp ; https://github.com/bitcoin/bitcoin/blob/master/src/net_processing.cpp  
Useful mechanisms: separate consensus validity from local relay policy; bounded mempool admission and eviction; peer misbehavior accounting; transaction relay capacity limits; persist/reload mempool as a separate, non-consensus cache. HOREN must implement its own shielded transaction policy and must not copy Bitcoin script/UTXO rules.

**Zcash Foundation Zebra — MIT OR Apache-2.0 (crate-specific notices still apply).** References: https://github.com/ZcashFoundation/zebra ; https://docs.rs/zebra-network/latest/zebra_network/  
Useful mechanisms: staged structural, semantic and contextual validation; persistent state and competing-chain handling; request/response networking abstracted behind a peer set; proactive replacement of dropped outbound connections. Zebra is a full Zcash client, not a drop-in HOREN node.

**rust-libp2p 0.57.1 — MIT.** Reference: https://github.com/libp2p/rust-libp2p/tree/v0.57.1  
Useful mechanisms: authenticated peer identity, Noise transport security, stream multiplexing, Kademlia discovery, Identify, Ping, Gossipsub and bounded request/response codecs. HOREN already pins this crate for transport; transport encryption does not itself solve Sybil or Eclipse attacks.

**Monero — BSD-3-Clause (project-level).** Reference: https://github.com/monero-project/monero  
Useful mechanisms: production PoW peer/wallet privacy threat modelling, peer connectivity and abuse surfaces. HOREN should evaluate peer diversity and transaction-origin leakage independently of proof-system privacy.

### 2.3 PRP randomness and credentials

**drand — distributed threshold-BLS randomness beacon.** References: https://github.com/drand/drand ; https://docs.drand.love/docs/specification/  
Useful mechanisms: distributed key generation, threshold signatures, publicly verifiable beacon rounds, chained beacon continuity and explicit threshold/liveness assumptions. A consumer must pin the chain identity/public key out-of-band and verify every beacon. drand does not solve participant eligibility, Sybil resistance, credential issuance or payout correctness.

**SLIP-0039 — final standard.** Reference: https://github.com/satoshilabs/slips/blob/master/slip-0039.md  
Useful mechanism: interoperable threshold mnemonic backups. This is a backup format, not an anonymous participant credential protocol and not a PRP Sybil defence.

## 3. Existing HOREN implementation facts

The current repository has useful lower-level foundations:

- `horen-shielded`: Orchard Ironwood V3 bundle encoding/verification, proof construction, output trial decryption, nullifier derivation and witness construction.
- `horen-protocol`: bounded canonical shielded transaction envelope and duplicate-nullifier/output checks.
- `horen-validation`: block and shielded transaction validation, branch-context checks and state transition.
- `horen-storage`: persistent blocks, state deltas/undo and cumulative-work reorganization.
- `horen-network`: bounded P2P framing, transaction message encoding, inventory, headers/block messages and request/response sync codec.
- `horen-node`: authenticated libp2p transport, node identity and validated block/header synchronization.
- `horen-policy`: an experimental spending-policy evaluator with an abstract `AuthorizationVerifier` boundary.

These foundations do not close the requested features. The repository README explicitly says there is no audited wallet, RPC/mempool, PRP or complete Self-Defending Money enforcement. The Rust testnet workflow has been authored but not executed.

## 4. Implementation acceptance matrix

| Requested area | Current state | Required work before it can be marked implemented |
|---|---|---|
| Secure key generation and hierarchy | Not implemented as a user wallet | CSPRNG-backed entropy; BIP-39/ZIP-32 derivation; pinned HOREN coin type; purpose-separated keys; zeroized secret lifetimes; deterministic test vectors |
| Wallet create/restore and mnemonic recovery | Partially implemented | BIP-39/ZIP-32 testnet wallet, mnemonic restore, encrypted mnemonic backup and SLIP-39 2-of-3 entropy recovery; needs stable mainnet coin type, durable note store, build/test and recovery drill |
| SLIP-39 2-of-3 backup | Implemented in source; uncompiled | slip39-core 0.1.5, 2-of-3 shares, strict one-group header checks and bounded iteration exponent; still needs upstream-vector interoperability and Rust test execution |
| Incoming private-payment scanning | Primitive only | Validated canonical block feed, complete historical scan, external/internal IVKs, note ownership records, replay-safe persistence, no trusted indexer assumption |
| Witness updates and reorgs | Consensus tree/witness primitives only | Persistent wallet witness frontier per note; ordered commitment processing; detach rollback and attach replay; crash-safe checkpoints; deep-reorg and restart tests |
| Input selection, fees, transaction construction/send | Builder primitives only | Wallet coin selection, fee policy, change, note witness selection, transaction expiry, signing, proof generation, atomic broadcast and failure recovery |
| Node API | Not implemented | Versioned local RPC, auth/permissions, bounded request/response sizes, strict parser, health/status and wallet isolation |
| Transaction admission and validation | Consensus validation exists for blocks; no complete ingress path | Mempool admission pipeline: parse → structure → network/expiry → nullifier conflict → anchor → proof/signature/value/fee checks; no partial mutation |
| Mempool | Not implemented | Bounded memory/bytes/entries, per-peer quotas, duplicate suppression, fee-aware eviction, expiry, dependency/conflict policy, restart semantics and reorg reconciliation |
| Transaction relay | Message codec only | Peer relay policy, inventory/getdata, origin privacy, backpressure, duplicate suppression and peer penalties |
| Multiple independent nodes/reconnect | Partial runtime foundation | Authenticated libp2p, branch-aware sync, netgroup bootstrap selection, peer scoring and capped reconnect backoff; needs real multi-process and long-duration failure tests |
| Sybil/Eclipse resistance | Partial foundation | One bootstrap peer per IPv4 /16 or IPv6 /32, Gossipsub IP-colocation scoring, manual Kademlia insertion after authenticated connection and capped reconnect backoff; still lacks ASN diversity, inbound/outbound limits, peer rotation policy and Eclipse simulations |
| Competing branches | Chainwork/reorg storage foundation | End-to-end competing-branch validation, branch-relative data requests, bounded orphan metadata, invalid-peer penalties and restart/reorg fault injection |
| DB crash/corruption recovery | Structural/state audit implemented; automatic repair not implemented | Startup streams all block/delta/undo records, checks canonical ancestry and replays state against materialized state; still needs corruption fault injection, redb recovery/reindex path and backup/restore drill |
| Network partitions/unstable links | Not tested | Partition, asymmetric loss, latency, duplication, reordering, reconnect storms and split-brain recovery simulations |
| Protocol-level spending limits | Experimental policy logic only | Policy commitment in shielded transaction/state; deterministic consensus evaluation; branch-local usage accounting; no wallet-only enforcement |
| Step-up authorization and compromised-key containment | Abstract verifier only | Real cryptographic policy-update and step-up authorization; key rotation/containment state machine; replay protection; proof binding to transaction and policy version |
| Decentralized recovery | Product direction only | Normative recovery authority model, recovery authorization proofs, delay/rotation/anti-takeover analysis and independent review. Founder recovery remains owner-only; no guardians/admin added by implication |
| Anonymous participant credentials | Not implemented | Credential scheme, issuer governance, unlinkability, revocation/epoch semantics, issuance uniqueness and verifier vectors |
| PRP Sybil resistance | Not implemented | Threat model for duplicate identities, issuer collusion, credential farming, bribery and participation caps |
| Independent randomness | Research only | Select and pin beacon chain identity/public key/threshold assumptions; verify rounds locally; define stale/withheld rounds and reorg binding |
| Deterministic redistribution and payouts | Not implemented | Normative eligibility snapshot, entropy/selection algorithm, exact rounding, deterministic payout tree, conservation proof and independent implementation |
| PRP activation | Disabled | Must remain disabled until all credential, Sybil, randomness, privacy, payout and audit gates pass and activation is separately authorized |
| Independent consensus vectors | Partial authored tests only | External vectors for serialization, PoW, LWMA, cumulative work, forks, issuance, transaction roots, state roots and reorgs |
| Hard cap/issuance | Frozen code profile; Rust tests not run | Independent integer-arithmetic vectors, full-schedule supply proof and cross-implementation agreement |
| Private cryptography | Orchard integration exists; not audited | HOREN-specific vectors, note encryption/decryption, nullifier and witness tests, proof verification vectors, metadata analysis and independent cryptographic audit |
| Genesis/network identity | Template/descriptor implementation exists; real identity not fixed | Owner-generated public founder commitment, final network ID/magic/bootstrap key, reproducible descriptor/header/body and Genesis ID; no secret generation in CI or repository |
| Reproducible build | Not verified | Pinned Rust toolchain, locked dependencies, clean isolated build, deterministic build inputs, artifact hashes and independent rebuild comparison |

## 5. Required sequencing

1. Establish an actual Rust-capable execution environment and record the toolchain. Do not use GitHub Actions as a development shell.
2. Add and verify wallet key derivation/recovery first. Freeze HOREN's ZIP-32 coin type and backup implementation before promising stable addresses.
3. Build the persistent scanner/witness engine on validated block data, including reorg rollback and restart.
4. Implement node RPC, mempool admission and relay as separate modules. Consensus validity must remain distinct from relay policy.
5. Harden P2P peer diversity and storage recovery; run multi-node adversarial network simulations.
6. Replace the abstract Self-Defending Money verifier with real consensus-bound authorization proofs and adversarial tests.
7. Specify PRP credentials and selection/payout vectors independently. Keep the activation flag hard-disabled until a separate audit and explicit authorization.
8. Generate independent vectors and obtain independent cryptographic/consensus review.
9. Finalize network identity and run deterministic clean builds plus a complete multi-node testnet drill.

## 6. Current execution limitation

The connected GitHub integration can read and commit repository files but does not provide a shell or `cargo` execution. The user's currently available device is an iPhone; the previously registered Mac host is offline. No Rust toolchain or remote development shell is connected in this session. Per the repository's standing rule, GitHub Actions were not triggered as a substitute.

Therefore this review deliberately does **not** add uncompiled wallet, mempool, policy or consensus code and pretend it passed. A cryptographic implementation that cannot be compiled, tested, and checked against pinned upstream APIs would create false confidence and could compromise ownership or consensus.

## 7. Completion rule

A row above may be changed to **implemented** only when source code exists and its integration boundary is real; to **tested** only when exact commands and passing output exist; to **reviewed** only after independent review evidence; and to **authorized** only after the owner has approved the relevant activation. Documentation, mocks and test-only accept-all verifiers do not satisfy these gates.
