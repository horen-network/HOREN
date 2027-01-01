# Self-Defending Money: recovery state-machine requirements

This is a threat-analysis scaffold, not a selected wallet or consensus design.

## Required conceptual states

- **Normal:** configured authorization policy is active.
- **Step-up required:** transaction exceeds an owner-defined threshold or anomaly policy; no funds move until required authorization is collected.
- **Recovery initiated:** an authenticated recovery proposal starts a publicly verifiable delay/window, if the final protocol adopts one.
- **Recovery challenged:** existing authorization path or designated guardians can challenge a hostile recovery attempt under explicit rules.
- **Recovery finalized:** a new key/policy becomes active only after all consensus-verifiable conditions are met.
- **Frozen by owner policy:** optional owner-configured delay/hold; no central party can invoke this state arbitrarily.

## Threat cases that must be tested

1. Attacker steals one device but not recovery factors.
2. Attacker extracts the only signing key.
3. Attacker controls a threshold of guardians.
4. Legitimate owner loses a threshold of guardians.
5. Guardian is offline during recovery window.
6. Attacker initiates recovery before the owner notices theft.
7. Attacker attempts policy replacement with a weaker policy.
8. Owner is coerced or socially engineered into approving.
9. Recovery metadata deanonymizes the owner or links unrelated transactions.
10. A chain reorganization crosses a pending recovery transition.

## Invariants

- The configured strongest protection cannot be bypassed by an alternate wallet implementation.
- Recovery must not silently reduce the security level.
- Guardian thresholds, delays, cancellation rights, and policy updates must be explicit and deterministic.
- No central administrator has unilateral recovery or freeze power.
- Privacy leakage from recovery events is minimized and documented.

The final state machine requires formal transition tables, canonical encoding, replay protection, adversarial tests, and independent review.
