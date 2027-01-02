# Self-Defending Money v1 — cryptographic primitive status

The `horen-policy` crate now contains:
- A canonical 168-byte owner-policy encoding and domain-separated BLAKE3
  commitment.
- Independent Ed25519 owner and step-up authorities.
- Signatures bind policy commitment/version, amount, block height and the
  consensus transaction sighash.
- A separate owner-held offline recovery key can rotate the owner, step-up and
  recovery public keys after a deterministic delay.
- Recovery is not delegated to a network operator or central administrator.
- Invalid authorization does not mutate spend-period accounting.

The Ed25519 verifier uses ed25519-dalek 2.2.0. Test-only accept/reject
verifiers remain under cfg(test).

## Critical boundary

This crate is **not yet part of consensus**. The policy commitment and
authorization proofs are not fields in the canonical shielded transaction,
not stored in ChainState, not included in the state root and not replayed by
the storage undo/reorg path. The current node does not call this verifier when
accepting spends. Therefore protocol-level spending limits and recovery are
not yet enforced, despite the implemented cryptographic primitive.

Before activation, the policy must be bound to the shielded spend without
revealing private policy metadata, included in canonical state and transaction
encoding, verified by every node, and covered by independent vectors,
reorg/restart tests and adversarial bypass tests. No wallet-only checks count
as protocol enforcement.
