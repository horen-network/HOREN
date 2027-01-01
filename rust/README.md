# HOREN Rust protocol workspace

This workspace is the clean implementation boundary for the independent HOREN protocol. It is separate from the legacy Bitcoin Core-derived C++ tree at the repository root.

The workspace currently contains:
- `horen-primitives`: protocol-neutral bounded value types;
- `horen-protocol`: experimental canonical shielded transaction and shielded coinbase envelopes, replay/nullifier checks, and branch-local cumulative issuance state;
- `horen-consensus`: an experimental block-header codec, contextual header boundary, LWMA difficulty, cumulative chain-work arithmetic, parameterized hard-cap subsidy/founder-vesting arithmetic, and a canonical parameterized genesis descriptor;
- `horen-policy`: an experimental owner spending-policy evaluator with a step-up authorization boundary;
- `horen-pow`: a pinned upstream RandomX verifier and delayed, candidate-branch-relative key schedule;
- `horen-storage`: a redb-backed persistent block index, canonical height index, generic state key/value store, per-block undo data, and atomic strictly-higher-work reorganization;
- `horen-validation`: bounded canonical block-body v2 codec with shielded coinbase inclusion, BLAKE3 transaction/reward Merkle leaves, sequential transaction checks, and separate pre-issuance versus monetary block-validation paths;
- `horen-shielded`: pinned `orchard` 0.17.0 Ironwood V3 verifier adapter, explicit Post-NU6.3 circuit selection, canonical bundle-version checks, HOREN network/genesis/expiry-bound authorization digests, checked note-value/value-balance conversions, output-only coinbase bundle verification, and verifying-key-bound proof/signature batch validation.

`horen-storage` is a persistence and chain-transition component, not a block validator. Its caller must validate the full block, RandomX proof, transaction body, proofs, value conservation, and state delta before calling `insert_block`. Its state values are opaque bytes: authenticated UTXO/nullifier semantics and their consensus root are not yet implemented. The genesis descriptor commits to network identity, timestamp, initial target, RandomX bootstrap key, monetary parameters, and the optional shielded founder commitment/vesting schedule; `initialize_genesis_state` derives the initial founder issuance state from it. The monetary path validates a shielded coinbase proof against the exact subsidy-plus-fees claim, updates branch-local issuance and coinbase output commitments, checks the state root, and exposes a branch-aware validate-and-store function. The legacy pre-issuance validation path explicitly rejects bodies containing a coinbase. No complete P2P node, production proof verifier, wallet, or public testnet exists.

The workspace uses Rust 1.90 because the selected stable redb 5.0.1 release requires that MSRV. The dependency is pure Rust and dual-licensed MIT OR Apache-2.0.

Do not use the legacy C++ daemon as a HOREN node. No Bitcoin consensus, chain identity, transaction serialization, or address format is normative for HOREN.

## Checks

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
```

Unsafe Rust is forbidden workspace-wide. Any future FFI boundary must be isolated in a dedicated crate with an explicit safety case and tests.

## RandomX, difficulty and chain work

The RandomX verifier uses the pinned upstream implementation in light mode and includes an upstream known-answer test. The current delayed key schedule and LWMA parameters are experimental test-network candidates, not frozen mainnet consensus.

## Persistent chain storage

The storage layer records all known block headers/bodies and their validated state deltas. Canonical activation compares 256-bit cumulative work and only switches on strictly greater work. Detach and attach operations, state restoration/application, undo records, canonical height indexes and tip metadata are committed in one redb ACID write transaction. Reopening the database preserves the active chain and state.

This is not yet a complete consensus chain manager: consensus validation remains outside the storage crate, and the state key/value schema is deliberately opaque until the HOREN shielded transaction and Self-Defending Money circuits are specified.


## Block and transaction validation boundary

`horen-validation` accepts canonical v2 block bodies containing an optional coinbase envelope followed by bounded shielded transactions. The monetary validation path requires the coinbase; the older transaction-only path rejects a coinbase and remains only for pre-issuance fixtures. It enforces body/transaction size bounds, canonical decoding, transaction Merkle inclusion, network and expiry context, duplicate-nullifier/output rejection, proof-verifier callback success, cumulative fee overflow checks, modeled state commitment equality, header context and RandomX PoW through the supplied engine. Validation works on a cloned parent state and returns it only after every check passes.

The current state commitment is an experimental BLAKE3 commitment over sorted nullifiers, output commitments, and branch-local cumulative issuance (commitment domain v3). Transaction fees are summed per candidate block and deliberately excluded from persistent consensus state; otherwise repeated fee payments could eventually overflow a lifetime accumulator and halt valid transaction processing. `ChainState` persists total issued units in its branch state and enforces a supplied hard cap atomically; mining subsidy can be derived from that branch total after accounting for the Genesis founder allocation. It is not an authenticated note tree and does not prove value conservation. The `ProofVerifier` and `CoinbaseProofVerifier` are integration interfaces, not production proof systems. The coinbase envelope exposes output commitments but not the reward amount; its proof must establish that the hidden outputs equal the exact subsidy plus block fees. The separate `horen-consensus::monetary` module now contains parameterized integer arithmetic for a hard cap, miner subsidy halving/cap clamping, coinbase maximum calculation, and height-based founder vesting. Branch-local cumulative issuance is represented in `ChainState`, included in the v3 state commitment, and persisted through storage deltas so it follows reorganization. The monetary validator is now connected to block-body coinbase structure and the proof-verifier boundary. However, the Ironwood adapter is not yet wired into the custom ShieldedTransaction envelope or block validator; the existing CoinbaseProofVerifier remains an integration interface. The genesis descriptor is not yet assembled into a complete genesis block/header and network launch configuration, and founder vesting is not enforced inside a production shielded circuit. Therefore this is not yet production issuance or a launchable node; PRP is not implemented. This remains a structural/contextual validation pipeline for the envelope prototype, not a complete consensus implementation or launchable node.
