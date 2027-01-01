# ADR 0010: Ironwood V3 as HOREN's shielded cryptography foundation

- **Status:** Accepted as the implementation foundation; HOREN-specific integration is not complete.
- **Date:** 2027-01-01
- **Scope:** Shielded note construction, value commitments, note encryption, Action proofs, and coinbase bundles.
- **Does not decide:** HOREN monetary constants, address encoding, transaction wire format, full-node architecture, Self-Defending Money circuit, PRP, or mainnet activation.

## Context

HOREN requires privacy by default: hidden note values and recipient linkage, spend authorization, nullifiers, encrypted note payloads, and consensus-verifiable value conservation. Writing a new proving system and circuit from scratch would add unnecessary cryptographic risk.

The upstream Orchard pool suffered a critical Action-circuit soundness issue in an earlier implementation. The corrected post-NU6.2 circuit and the subsequent Ironwood V3 pool are the relevant current baseline, not the historical pre-NU6.2 circuit. Ironwood separates its note commitment tree and nullifier set and reuses the corrected Action proof construction. The upstream orchard crate provides explicit bundle versions, a dedicated ironwood_v3() selection, V3 note plaintexts, output-only coinbase bundle construction, canonical proof-size enforcement, and a batch validator bound to a verifying key.

## Decision

Use the upstream zcash/orchard crate **v0.17.0**, immutable tag commit:

- orchard: 5fa324e3bd31ca7c6b63edc3f6f9574af589b9b8
- halo2_gadgets 0.6.0 tag commit: 31bae80e65763594e455101911f3fc3f7da4ed21
- Orchard crate license: MIT OR Apache-2.0
- Orchard MSRV: 1.88; HOREN's workspace MSRV is 1.90.

HOREN's integration must select:

- BundleVersion::ironwood_v3();
- OrchardCircuitVersion::PostNu6_3;
- NoteVersion::V3;
- BundleType::Coinbase with spends disabled for block reward outputs;
- BatchValidator::new(&verifying_key) and add_bundle / add_bundle_with_sighashes for proof and signature validation.

The historical BundleVersion::orchard_insecure_v1() and OrchardCircuitVersion::InsecurePreNu6_2 are forbidden in any HOREN network that creates or accepts new funds. Do not use raw proof-batch APIs that bypass the verifying-key restriction checks.

## HOREN-specific integration requirements

1. Keep HOREN's own transaction and block wire formats. Do not copy Zcash v5/v6 transaction serialization, branch IDs, activation heights, or chain consensus.
2. Maintain independent HOREN note commitment tree, anchor, nullifier set, and cumulative value-pool accounting. Never share state with Zcash.
3. Bind HOREN NetworkId, genesis descriptor commitment, transaction expiry, and all effects/auth data into a HOREN-specific transaction sighash. A valid proof or signature from another network must not be replayable on HOREN.
4. Use HOREN-specific address encoding and explicit network prefixes. The Orchard cryptographic receiver/key primitives do not make Zcash addresses valid HOREN addresses.
5. Convert HOREN atomic amounts into NoteValue and valueBalance with checked conversions. Upstream note values are unsigned 64-bit; Action/Bundle value sums and signed value-balance types have narrower constraints. HOREN's u128 total-supply accounting must not be passed into those APIs unchecked.
6. Treat the upstream coinbase bundle as a shielded output construction, not a complete HOREN reward rule. HOREN consensus still computes exact subsidy plus block fees, checks the proof against that claim, applies the hard cap, and records issuance in branch state.
7. Self-Defending Money needs a HOREN-specific proof/state extension that binds owner policy commitments, spend limits, step-up authorization, and recovery. The upstream Action circuit does not implement HOREN's policy.
8. PRP needs a separate HOREN-specific eligibility/credential and distribution proof system. The Action circuit does not prove unique human identity or random-recipient eligibility.
9. Use Ironwood V3's quantum-recoverable note format only as the upstream recovery-capability foundation. It does not make HOREN's whole protocol, metadata layer, or consensus quantum-safe.
10. Preserve upstream notices and license files. Prefer the versioned crate dependency over copying source files; record any forked file's immutable upstream hash, license, local changes, and tests.

## Security and upgrade policy

The upstream formalization and security reviews are useful evidence about the upstream construction only. They do not prove HOREN's custom transaction hashing, network binding, state transitions, issuance, PRP, or Self-Defending Money. HOREN must independently test and audit every integration boundary and any circuit modification.

Pin exact crate versions and verifying-key/circuit versions. Circuit changes require a protocol-version transition, canonical proof-size tests, old-proof rejection tests, and reproducible verifier-key fingerprints. No mainnet or real-funds activation is authorized by this ADR.

## Initial implementation status

The Rust workspace now contains a `horen-shielded` adapter pinned to orchard 0.17.0. It selects Ironwood V3, V3 note plaintexts, and the Post-NU6.3 verifying-key version; it validates authorized bundles with the upstream key-bound BatchValidator. It also checks output-only coinbase bundle flags and the exact negative value-balance claim, verifies the bundle, and returns the shielded output commitments. Checked conversions enforce the upstream u64 note-value and i64 value-balance domains. A HOREN-specific BLAKE3 authorization digest binds canonical transaction effects to NetworkId, genesis descriptor commitment, and expiry height. This adapter is not yet wired into the existing custom transaction envelope or block-validation pipeline, and it does not yet provide wallet-side bundle construction or proving-key management.

## Consequences

- HOREN avoids inventing a shielded note system from scratch and can reuse a mature Rust implementation.
- The transaction and network layers remain HOREN-specific and independent.
- The current custom CoinbaseProofVerifier boundary is transitional; production coinbase validation must carry the canonical Ironwood V3 bundle bytes, decode them canonically, verify the output-only bundle against the computed HOREN reward claim, and commit the resulting note commitments to the branch state.
- The current custom shielded transaction envelope is transitional; it must be replaced or wrapped by canonical Ironwood V3 Action bundles before a public testnet.
- HOREN's Amount(u128) remains useful for supply accounting, but note values and per-transaction value balance require explicit range enforcement.
