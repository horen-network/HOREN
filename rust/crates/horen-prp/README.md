# horen-prp

PRP research implementation. The consensus activation switch is a hard
constant false and there is no function that mutates chain state.

Implemented primitives:
- Strict drand beacon verification against an out-of-band pinned chain hash.
- Exact-round verification; a missing/withheld round cannot be replaced by a
  later round without changing the committed randomness.
- BBS+ per-verifier pseudonym proof verification for epoch-specific anonymous
  participant credentials and hidden holder nym secrets.
- Payout receiver commitments are disclosed as commitments, not addresses.
- Deterministic BLAKE3 winner ranking, exact integer pool splitting and a
  domain-separated payout Merkle root.
- Conservation check: total payouts equal an existing pool balance; no new
  coins are minted by this algorithm.
- Duplicate participant nullifiers and duplicate payout commitments rejected.

Not complete / not consensus-active:
- Credential issuer governance and issuance uniqueness are not decentralized.
  BBS+ pseudonyms prevent repeat claims only when issuance preserves one
  holder secret per person and per-epoch signer entropy policy is fixed.
- No threshold/decentralized issuer key generation or revocation protocol.
- No proof that the supplied pool balance is actually reserved on-chain.
- No Orchard transaction that converts payout commitments into shielded
  outputs; the result is a deterministic plan, not a transfer.
- No independent audit of BBS+, drand integration or payout algorithm.
- PRP must remain disabled until these issues are resolved, independent
  vectors and audits pass, and activation is separately authorized.

Upstream:
- drand 0.8.0, MIT OR Apache-2.0: strict canonical BLS beacon verification.
  https://github.com/sagikazarmark/drand-rs
- affinidi-bbs 0.5.0, Apache-2.0: BBS+ blind issuance and per-verifier
  pseudonym proofs with selective disclosure.
  https://github.com/affinidi/affinidi-tdk-rs
- No upstream source files were copied.
