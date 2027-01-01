# ADR 0008: Consensus-enforced Self-Defending Money

Status: **Target architecture accepted; authorization cryptography and parameters open.**

## Decision

Self-Defending Money must be enforced by transaction validity and consensus state, not only by wallet UI rules. HOREN will design an owner-policy layer attached to shielded spending authority. It must support:

- owner-defined per-transfer and rolling-period limits;
- additional authorization for high-value or unusual transfers;
- configurable delay and cancellation windows for sensitive policy changes;
- recovery after loss or compromise of a spending key;
- key rotation and guardian replacement;
- no unilateral recovery, freeze, or seizure power for a central operator.

The target recovery model is threshold-based owner-selected guardians, with a protocol-enforced delay and a cancellation path. Threshold size, guardian count, time windows, and cryptographic suite are not fixed in this ADR.

## Security rules

1. A single stolen spending key must not bypass the strongest enabled owner policy.
2. Recovery must not be weaker than ordinary spending authorization.
3. No single guardian can spend, freeze, or recover funds alone.
4. Policy downgrade, guardian replacement, and recovery initiation must be authenticated and protected against replay and reorg races.
5. Recovery must remain possible if one guardian is unavailable, while collusion thresholds are explicit.
6. Wallet-only limits are advisory and do not count as protocol enforcement.
7. Policy metadata must not unnecessarily reveal identity, balances, or transaction relationships.

FROST (RFC 9591) is a candidate threshold-signature protocol, not an automatic choice. Its key-generation and corruption assumptions must be assessed against HOREN's guardian model and the selected curve. It does not by itself define recovery, timelocks, policy state, or guardian governance.

The first Rust policy prototype uses a per-transaction cap, a genesis-aligned fixed-height periodic cap, and step-up authorization when a transfer is strictly greater than an owner-selected threshold. This epoch cap is deliberately not a rolling window; it has a boundary-burst trade-off. Cryptographic proofs, policy commitments, branch-state integration and recovery remain unimplemented.

## Required tests

Stolen-key spend attempt; malicious wallet bypass; guardian collusion; guardian loss; compromised guardian; hostile policy downgrade; recovery race; chain reorganization during recovery; cancellation abuse; coercion; and metadata leakage.

No recovery implementation is eligible for real funds before an independent protocol/security review and adversarial recovery drills.

References:
- FROST RFC 9591: https://www.rfc-editor.org/rfc/rfc9591.html
- HOREN threat model: ../security/threat-model.md
- HOREN recovery state machine: ../security/key-recovery-state-machine.md
