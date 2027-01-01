# HOREN transaction envelope and state checks v0.1

**Status:** experimental specification for the current Rust implementation only. Not a complete blockchain specification and not approved for public monetary use.

## 1. Scope

Defines the shielded transaction envelope and local replay/nullifier checks in `rust/crates/horen-protocol`. It does not define block headers, RandomX integration, difficulty, fork choice, genesis, issuance, wallet keys, proof circuits, P2P messages, persistent database or production recovery.

## 2. Canonical encoding

All integers are unsigned little-endian. Version 1 is encoded in this exact order:

| Field | Width |
|---|---:|
| version (must be 1) | u16 |
| network_id | 16 bytes |
| expiry_height | u64 |
| fee (abstract atomic units) | u128 |
| nullifier_count | u16 |
| output_commitment_count | u16 |
| proof_length | u32 |
| nullifiers | count × 32 bytes |
| output commitments | count × 32 bytes |
| proof | proof_length bytes |

No trailing bytes are permitted. Unknown versions, truncation, invalid counts, oversized proof, duplicate nullifiers or duplicate output commitments within a transaction are rejected.

## 3. Experimental bounds

For this prototype: 1–64 nullifiers; 1–64 output commitments; proof length 1–65,536 bytes; maximum encoded envelope 69,682 bytes; fee container u128 with checked arithmetic. The decoder rejects a larger input before parsing or allocating variable-length fields. Expiry is inclusive: reject if current height is greater than expiry_height. These are provisional testnet engineering bounds, not mainnet constants. Denomination, supply, issuance, fee market, block limits and proof system remain unspecified.

## 4. State transition

The node must parse and enforce bounds; require the configured HOREN network ID; reject expired transactions; reject previously spent nullifiers and reused output commitments; verify authorization and value conservation with the active circuit; checked-add fees; and only then mutate state. Failure must not partially mutate state.

A production proof verifier is not implemented. The Rust trait is an integration boundary; permissive verifier implementations are unit-test-only.

## 5. Security limitations

The envelope alone does not provide privacy. No commitment hash, nullifier derivation, signature, encryption, circuit, key hierarchy or wallet scanner is implemented. State is in-memory and unauthenticated; no state root or durable atomic database exists. The fee is public and may leak information. These are known blockers.

## 6. Versioning

Version 1 is experimental. Incompatible changes require a new version and separately reviewed activation. Network ID is configured locally for now; no genesis-derived ID is frozen.
