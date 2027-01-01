# Independent node ecosystem review

**Date:** 2027-01-01  
**Status:** research completed; no external implementation approved for direct import  
**Scope:** identify reusable engineering mechanisms for an independent HOREN Layer 1 without inheriting another chain's consensus or concealing upstream provenance.

## Executive decision

HOREN should move toward a **new Rust-first protocol implementation**, with a deliberately small compatibility boundary around any retained C++ infrastructure. The current Bitcoin Core-derived daemon is a temporary research/reference artifact, not the future HOREN protocol implementation.

This is an architectural direction, not permission to copy a complete third-party node. No candidate reviewed here is a drop-in HOREN implementation. Each candidate implements its own protocol, threat model, and assumptions.

The safest strategy is to reuse mature libraries and narrowly scoped mechanisms after per-component review, while implementing HOREN's normative protocol independently.

## Candidate project review

### 1. Zcash Foundation Zebra

- Repository: https://github.com/ZcashFoundation/zebra
- Role: independent Rust full-node implementation for the Zcash protocol.
- Useful engineering mechanisms to study: workspace/crate boundaries (chain, network, state, consensus, RPC, node services), separation of validation from networking and persistence, structured test infrastructure, release provenance and CI.
- License: repository states MIT and Apache-2.0; some crates are MIT-only. Each crate must be checked individually before reuse.
- HOREN disposition: **architecture reference; no direct node fork**. Zebra validates Zcash rules and cannot become HOREN by changing names or network constants.

### 2. Tari

- Repository: https://github.com/tari-project/tari
- Role: Rust implementation of a separate base-layer protocol, including consensus, P2P, node and wallet applications.
- Useful mechanisms to study: explicit protocol/application boundaries, offline signer, base-node separation, wallet/node APIs, peer networking and protocol RFC process.
- License: repository identifies BSD-3-Clause; individual dependencies and vendored components still require their own checks.
- HOREN disposition: **implementation and RFC reference**. Do not inherit Tari consensus, monetary policy, or transaction semantics.

### 3. CometBFT

- Repository: https://github.com/cometbft/cometbft
- Role: deterministic state-machine replication engine using Tendermint-style Byzantine fault-tolerant consensus.
- License: Apache-2.0.
- Useful mechanisms to study: separation of consensus ordering from application state transitions, deterministic application interface, validator voting and commit protocol.
- HOREN disposition: **consensus candidate for threat-model comparison only**. BFT validator assumptions, stake/validator governance, network partitions and finality semantics may conflict with permissionless participation. No adoption decision has been made.

### 4. Malachite

- Repository: https://github.com/circlefin/malachite
- Role: Rust BFT consensus engine.
- Project status reported by its repository: alpha, under active development, not externally audited.
- Useful mechanisms to study: modular BFT implementation and Rust consensus-engine design.
- HOREN disposition: **research only**. Its current maturity is not sufficient grounds to make it HOREN's security foundation.

### 5. Zcash Orchard and Halo 2

- Orchard: https://github.com/zcash/orchard
- Halo 2: https://github.com/zcash/halo2
- Role: shielded-transaction protocol implementation and zero-knowledge proving system.
- License: both repositories state dual MIT/Apache-2.0 licensing; verify exact crate and parameter provenance before use.
- Useful mechanisms to study: shielded note construction, commitments, nullifiers, proof circuits, proving/verifying APIs and parameter handling.
- HOREN disposition: **cryptographic research candidates, not selected primitives**. HOREN's transaction/state model and threat model must be defined first. A proof system does not automatically provide network anonymity, metadata privacy, safe wallet scanning or recovery.

### 6. Monero

- Repository: https://github.com/monero-project/monero
- Role: privacy-focused cryptocurrency implementation.
- Useful mechanisms to study: privacy-oriented transaction design, decoy selection, wallet scanning, key separation, P2P privacy considerations and operational threat models.
- HOREN disposition: **protocol research only**. Do not transplant Monero consensus, RingCT, address model or wallet format without a separate design and cryptographic review. Inspect exact license and file provenance before any code reuse.

### 7. Bitcoin Core (current HOREN base)

- Repository: https://github.com/bitcoin/bitcoin
- Role: current inherited C++ node implementation in this repository.
- Useful mechanisms to evaluate for possible retention: mature build system, testing/fuzzing patterns, storage and database lifecycle, process lifecycle, logging and operational diagnostics.
- HOREN disposition: **legacy reference and selective infrastructure source only**. Bitcoin consensus, chain parameters, transaction scripts, genesis, monetary policy, address formats, seeds and P2P identity are not HOREN protocol decisions.

## Reuse policy

External code may be brought into HOREN only after all of the following are recorded:

1. Exact upstream repository, immutable commit/tag and retrieval date.
2. Exact file/crate/library paths and SHA-256 hashes.
3. License and copyright obligations for the specific component, including transitive and vendored dependencies.
4. Whether code is copied, adapted, linked as a dependency, or merely used as a design reference.
5. HOREN modifications and local tests.
6. Security assumptions and known limitations.
7. A reason the component is safer than a small independent implementation.
8. A maintainer and upgrade/removal plan.

Never erase upstream notices or rewrite history to imply original authorship. Do not vendor a whole node merely to save implementation time.

## Proposed target boundaries

The following are proposed module boundaries, not frozen protocol choices:

- horen-primitives: protocol-neutral bounded types and canonical byte handling.
- horen-transaction: transaction model and authorization rules, after state-model ADR.
- horen-state: deterministic state transition and persistent state interface.
- horen-consensus: block production, validation, fork choice and finality, after consensus ADR.
- horen-privacy: proof and key interfaces, after cryptographic construction ADR.
- horen-p2p: peer discovery, authenticated transport, relay and anti-eclipse controls.
- horen-wallet: key custody, policy UX, scanning, recovery and offline signing.
- horen-node: daemon lifecycle, configuration, RPC and observability.
- horen-test-vectors: language-neutral positive/negative protocol vectors and differential tests.

No module may quietly make a consensus decision on behalf of another. The consensus-critical transition must be deterministic and must not call an LLM, remote API, wall clock, or operator-controlled service.

## Ten-stage migration plan and exit gates

| Stage | Work | Exit gate |
|---|---|---|
| 1. Source and license audit | Reconstruct provenance, compare imported files, inventory licenses and dependencies | Per-file provenance report and reviewed SBOM |
| 2. Architecture separation | Establish Rust workspace, module contracts and legacy boundary | Clean independent build target; no Bitcoin chain can be mistaken for HOREN |
| 3. Threat model and protocol specification | Define adversaries, trust assumptions, state model, invariants and failure behaviour | Versioned normative specification and reviewed threat model |
| 4. Consensus | Compare PoW, PoS and BFT/hybrid options; quantify attack and liveness assumptions | Explicit ADR, adversarial model and deterministic test vectors |
| 5. Transaction and state engine | Implement canonical encoding, authorization, conservation, replay/double-spend protection and state persistence | Independent reference vectors and differential/property tests |
| 6. Privacy | Select and implement reviewed shielded construction and wallet scanning model | Cryptographic review, proof vectors, metadata threat analysis |
| 7. Self-Defending Money | Implement non-bypassable policy authorization, recovery and compromised-key response | Adversarial recovery/guardian/key-compromise tests |
| 8. Monetary policy and PRP | Specify issuance, fees, supply invariants; design PRP separately and keep disabled | Formal integer accounting, Sybil/randomness analysis and explicit opt-in semantics |
| 9. Independent network | Implement HOREN P2P identity, genesis ceremony, multi-node sync and upgrade process | Reproducible genesis; independent nodes agree on state; no Bitcoin peers or parameters |
| 10. Verification and release | Fuzzing, differential tests, multi-client testing, security review, reproducible builds | No unresolved critical/high findings; testnet release gate approved |

## Hard blockers before protocol implementation

The following decisions remain open and must not be guessed in code:

- Consensus family, validator/miner admission and fork-choice/finality rules.
- UTXO, shielded-note, account or hybrid state model.
- Cryptographic construction, curve/hash choices, proof parameters and key hierarchy.
- Supply, ticker, precision, issuance schedule, fees and any founder allocation.
- Self-Defending Money enforcement and recovery trust model.
- PRP funding source, eligibility, randomness and redistribution amount.
- Genesis ceremony, network identifiers, ports and address encodings.

The order matters. For example, choosing Orchard before defining the HOREN transaction model, or choosing BFT before defining the validator threat model, would create avoidable protocol lock-in.

## Current engineering status

- The existing C++ source still contains Bitcoin-specific consensus and network assumptions.
- Existing HOREN architecture and protocol documents correctly mark consensus, state model, privacy construction, monetary policy and PRP parameters as unresolved.
- No new Rust node, HOREN consensus, HOREN transaction engine or HOREN privacy implementation is claimed by this research document.
- The previous import audit did not establish byte-for-byte equivalence of all imported source files or complete license compliance.
- No clean full build or C++ test suite result is claimed here.

**Release rule:** HOREN must remain experimental and must not accept real funds until the independent protocol exists, multiple nodes interoperate, and the required security reviews and release gates pass.
