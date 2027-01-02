# horen-policy

Experimental deterministic spending policy with a concrete Ed25519 verifier.

Implemented primitives:
- Fixed-height spending periods and per-transaction/period limits.
- Independent owner and step-up Ed25519 authorities.
- Signatures bind policy commitment, version, amount, height and transaction sighash.
- Owner-controlled offline recovery key rotates authorities after a deterministic delay.
- Canonical fixed-width policy encoding and domain-separated commitment.
- Rejected authorization leaves allowance state unchanged.

Important: this crate is not yet integrated into HOREN's consensus transaction
format, block state, state root, storage undo/reorg path or shielded bundle
authorization. It is not an active protocol spending restriction. Consensus
integration and independent review are required before any protection claim.

The production verifier uses ed25519-dalek (BSD-3-Clause). Accept/reject mocks
remain under cfg(test) and are not linked into the node.
