# ADR 0009: PRP remains an optional, disabled protocol extension

Status: **Accepted safety constraint; economics and mechanism not selected.**

## Decision

The Particle Redistribution Protocol (PRP) remains **disabled by default and absent from initial consensus-critical releases**. It may be developed only as a separately versioned protocol extension after the base currency, privacy system, and owner-policy model are stable.

The intended concept remains voluntary, explicit opt-in monthly redistribution. No percentage, eligibility threshold, registration rule, funding source, or payout schedule is selected here.

## Non-negotiable constraints

- Opt-in and exit must be explicit and enforceable.
- PRP must not create value outside the base monetary policy or bypass supply conservation.
- Eligibility must resist Sybil registration without publishing a public identity/balance registry.
- Selection randomness must be publicly verifiable and resistant to block-producer, participant, beacon, and last-revealer bias.
- Snapshot finality, reorg handling, rounding, dust, unclaimed rewards, and shutdown behaviour must be deterministic.
- PRP must not weaken transaction privacy or Self-Defending Money.
- No external randomness provider may become a trusted central operator.

A drand-style threshold beacon, commit-reveal, and VRF constructions may be compared, but none is approved. A randomness beacon is not unbiased merely because its output is publicly verifiable.

## Activation gate

PRP requires a separate ADR and explicit activation decision, complete integer accounting, privacy-preserving uniqueness/eligibility proofs, Sybil and whale-attack analysis, randomness bias analysis, test vectors, adversarial simulations, and independent economic/cryptographic review.

If these requirements cannot be met without unacceptable privacy or centralization trade-offs, PRP must remain permanently optional or be abandoned. The base chain must remain safe and useful without it.
