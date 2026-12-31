# HOREN requirements traceability

This matrix maps product requirements to protocol surfaces, tests, and release gates. A requirement is not complete merely because it appears in a document.

| ID | Requirement | Protocol surface | Required evidence | Gate |
|---|---|---|---|---|
| H-001 | Independent Layer 1 | Genesis, chain ID, consensus, P2P, issuance | Independent genesis vectors; cross-network rejection tests | Testnet |
| H-002 | Privacy by default | Transaction encoding, proofs, wallet, networking | Formal threat model; positive/negative vectors; metadata analysis | Privacy audit |
| H-003 | No silent transparent downgrade | Wallet, mempool, consensus | Downgrade rejection tests; explicit user-facing failure | Privacy audit |
| H-004 | Self-Defending Money | Authorization state, scripts/proofs, recovery | Stolen-key and recovery adversarial tests | Security audit |
| H-005 | Decentralized recovery | Key policy and consensus verification | No privileged recovery key; guardian collusion/unavailability analysis | Security audit |
| H-006 | Voluntary PRP | Enrollment and exit state | Explicit opt-in/exit vectors; no implicit enrollment | PRP gate |
| H-007 | Private PRP eligibility | Eligibility proof and nullifier state | Soundness/privacy review; duplicate-registration tests | PRP audit |
| H-008 | Bounded monetary policy | Issuance, fees, redistribution | Integer-arithmetic proofs; maximum-supply invariants | Consensus gate |
| H-009 | Deterministic validation | Block/transaction state transitions | Cross-implementation vectors; no wall-clock/API dependency | Consensus gate |
| H-010 | Safe upgrades | Versioning and activation | Activation simulation; downgrade/replay/fork tests | Testnet |
| H-011 | Network isolation | Message magic, ports, address prefixes, seeds | Mainnet/testnet/regtest cross-connect tests | Testnet |
| H-012 | Reproducible releases | Build and release process | Reproducible build attestations and signed artifacts | Release |

## Definition of done

For each requirement: approved normative wording; named owner; design decision; implementation commit; positive and negative tests; failure behaviour; review record; and release-gate evidence. Unimplemented rows remain open—do not mark them complete based on documentation alone.
