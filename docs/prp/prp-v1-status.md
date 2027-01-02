# PRP v1 — disabled research implementation

The `horen-prp` crate contains the first deterministic research implementation:

- drand 0.8.0 verification against an out-of-band pinned chain hash.
- Exact committed beacon-round verification; a missing round is not silently
  replaced with a later round.
- BBS+ blind credential issuance, holder finalization and per-verifier
  pseudonym proof verification using affinidi-bbs 0.5.0.
- Deterministic issuer-key/epoch-specific nym entropy binds repeat presentations
  by the same holder secret within an epoch and changes pseudonyms across epochs.
- Credential presentations reveal only an eligibility marker, epoch and an
  opaque payout commitment; the holder nym secret and payout receiver remain
  hidden.
- A deterministic BLAKE3 ranking, exact integer pool split and payout Merkle
  root.
- Duplicate epoch nullifiers and duplicate payout commitments are rejected.
- Payout total must equal a caller-supplied existing pool balance.

## Unresolved security requirements

- Issuer governance and uniqueness are not decentralized. A holder can
  generate multiple independent nym secrets, and a single issuer key can issue
  multiple credentials. A separately governed identity/uniqueness process and
  threshold issuer design are still required; BBS+ does not itself solve Sybil
  resistance.
- A threshold/decentralized issuer key protocol and credential revocation are
  absent.
- The caller-supplied pool balance is not proven to be reserved in consensus.
- Payout commitments are not yet converted into shielded Orchard outputs.
- No independent PRP audit or end-to-end payout vectors exist.

The crate's `PRP_ENABLED` constant is false, and
`apply_to_consensus` always returns Disabled. No code path in this crate can
activate PRP. Do not turn it on until the unresolved items, privacy review,
independent implementation and audit are complete and activation is separately
authorized.
