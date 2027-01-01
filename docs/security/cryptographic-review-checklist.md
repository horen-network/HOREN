# Cryptographic review checklist

Before a cryptographic construction is selected or implemented, record:

- Exact protocol paper, specification version, code repository, immutable commit, and license.
- Security assumptions, reductions, threat model, and known limitations.
- Trusted setup requirements, if any, and ceremony transcript/verification process.
- Curve/group choices, subgroup checks, canonical encodings, domain separation, and hash-to-curve details.
- Randomness generation, entropy failure handling, nonce reuse resistance, and side-channel assumptions.
- Proof soundness, zero knowledge, completeness, and verifier resource bounds.
- Key derivation, key separation, view-key scope, backup, rotation, revocation, and recovery.
- Known vulnerabilities, security advisories, audit scope/date, and fixes since audit.
- Test vectors, negative vectors, fuzz corpus, cross-implementation agreement, and reproducible builds.
- Mobile proving/verifying cost, memory, battery, proof size, sync model, and denial-of-service exposure.

A library audit does not automatically audit HOREN's protocol composition. Independent reviewers must inspect the exact integration and the state-transition rules that consume proofs.
