# Self-Defending Money design comparison — 2027-01

## Miniscript and structured spending policies

Reference: https://bitcoin.sipa.be/miniscript/

Miniscript represents spending conditions as a structured, composable policy language. It enables static analysis of satisfactions, resource costs, and some security properties. Its semantics are tied to Bitcoin Script and Bitcoin's execution environment, so HOREN must not import Bitcoin script rules as its protocol.

HOREN consequence: express owner policies as a small, analyzable data model with explicit limits and authorization requirements. Avoid ad-hoc wallet-specific templates. Keep the policy language separate from the cryptographic proof encoding and from the consensus state transition.

## FROST threshold signatures

Reference: RFC 9591 — https://www.rfc-editor.org/rfc/rfc9591.html

FROST provides two-round threshold Schnorr signing, distributing signing authority across participants. Its security assumptions include secure key-share generation/distribution and fewer than the threshold number of corrupted participants. FROST is a signing primitive, not a complete recovery protocol, timelock, guardian governance system, or spending policy.

HOREN consequence: FROST remains a candidate for distributed guardian authorization only after curve/ciphersuite compatibility, DKG, share backup, nonce safety, participant availability, and guardian replacement are analysed. Never equate threshold signing with safe recovery.

## Safe Smart Account modules

Reference: https://docs.safefoundation.org/smart-account/modules

Safe separates optional authorization/automation modules from the core multisignature account and documents spending-limit and social-recovery module use cases. Module enablement itself is security-critical because modules may authorize execution.

HOREN consequence: keep owner policy logic modular but consensus-enforced. Policy changes, module-like capabilities, guardian changes and recovery must themselves be protected by the owner's strongest authorization path. A wallet plugin or external service is not a security boundary.

## Prototype choice for HOREN

- Implement a deterministic policy evaluator with per-transaction cap, fixed-height periodic cap, and step-up authorization above an owner threshold.
- Periods are genesis-aligned epochs (height divided by period_blocks) for a bounded, deterministic prototype. This is **not** a true trailing rolling window and can permit boundary bursts; the trade-off is explicit and must be reconsidered before testnet.
- Keep cryptographic authorization behind a trait; there is no permissive production verifier.
- Keep recovery state machine, guardian DKG, threshold signature suite, cancellation, timelocks and policy updates outside this first spend-policy module until they have their own formal transition specification.
- The policy state must be part of branch-specific consensus state. On reorg, restore the state associated with the selected branch; do not use local wall-clock time.

## Reviewed sources

- Miniscript: https://bitcoin.sipa.be/miniscript/
- FROST RFC 9591: https://www.rfc-editor.org/rfc/rfc9591.html
- Safe modules: https://docs.safefoundation.org/smart-account/modules
