# HOREN transaction envelope and state checks v0.1

**Status:** experimental specification for the current Rust implementation only. Not a complete blockchain specification and not approved for public monetary use.

## 1. Scope

Defines the shielded transaction envelope, Orchard Ironwood bundle integration, branch-local note tree, replay/nullifier checks and HOREN-specific sighash in the Rust implementation. It does not define a complete wallet key hierarchy, production recovery, mempool, RPC, anonymous credentials or PRP.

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

For this prototype: 1–64 nullifiers; 1–64 output commitments; proof length 1–1,000,000 bytes; maximum encoded envelope 1,004,146 bytes; fee container u128 with checked arithmetic. The proof field is one canonical Ironwood V3 bundle encoded with the pinned Zcash v6 bundle component codec and Ironwood value pool. The decoder rejects larger inputs before parsing or allocating variable-length fields. Expiry is inclusive: reject if current height is greater than expiry_height. These are experimental engineering bounds, not mainnet constants.

## 4. State transition

The node parses and enforces bounds; requires the configured HOREN network ID; rejects expired transactions; rejects previously spent nullifiers and reused output commitments; verifies authorization, proof and binding signatures; requires the Orchard bundle value balance to equal the public HOREN fee; and only then mutates branch-local state. The HOREN sighash binds network ID, Genesis descriptor commitment, expiry height and canonical bundle effects. The envelope's ordered nullifier/output lists must exactly match the decoded bundle.

The state stores ordered Orchard note commitments and a canonical compact frontier. The state root commits the Orchard root and tree size. A transaction anchor must equal the parent block's Orchard root. Every transaction in one block uses the parent anchor; coinbase outputs are appended first and ordinary transaction outputs afterwards. The verifier fails closed on malformed bundles, wrong anchors, invalid proofs or mismatched effects. Accept-all verifiers exist only as test doubles.

## 5. Security limitations

The envelope alone does not provide privacy. The Orchard circuit, encrypted outputs, note trial-decryption, nullifier derivation and witness construction are integrated through the pinned shielded adapter, but the integration is not independently audited. Full wallet seed derivation/recovery, durable note discovery and witness refresh across long histories/reorgs, transaction selection, fee policy, and privacy analysis of network metadata remain incomplete. Fees are public by design and may leak information.

## 6. Versioning

Version 1 is experimental. Incompatible changes require a new version and separately reviewed activation. Network ID and Genesis descriptor commitment are fixed by the configured Genesis v2 profile. The checked-in Genesis JSON is a synthetic serialization fixture and is not a valid proof-bearing Genesis.
