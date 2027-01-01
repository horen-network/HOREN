# Self-Defending Money: recovery state-machine requirements

This is a threat-analysis scaffold, not a selected wallet or consensus design. State names below are conceptual. No threshold, delay, timeout, guardian count, or activation rule is approved.

## Required conceptual states

- **Normal:** configured authorization policy is active.
- **Step-up required:** a transaction exceeds an owner-defined threshold or invokes an explicit high-risk condition; no funds move until required authorization is collected.
- **Recovery initiated:** an authenticated recovery proposal starts a publicly verifiable challenge window if the final protocol adopts one.
- **Recovery challenged:** an existing authorization path or designated guardians can challenge a hostile recovery attempt under explicit rules.
- **Recovery finalized:** a new key/policy becomes active only after all consensus-verifiable conditions are met.
- **Frozen by owner policy:** optional owner-configured delay/hold; no central party can invoke this state arbitrarily.

## Transition table to specify

| From | Candidate event | Required validation | Failure cases to test |
|---|---|---|---|
| Normal | Spend requiring step-up | Existing policy version, amount/window limits, required approvals and replay protection | Stale approval, duplicate approval, malformed authorization, wrong policy version |
| Normal | Recovery proposal | Recovery authority proof, account binding, nonce and canonical recovery request | Stolen signing key, replay, unauthorized proposer, competing recovery proposals |
| Recovery initiated | Challenge | Valid challenge authority, challenge window and unique challenge nonce | Late challenge, duplicate challenge, compromised guardian, chain reorg |
| Recovery initiated | Finalize after window | No valid challenge, exact elapsed protocol condition, recovery threshold and policy constraints | Early finalization, clock dependence, missing guardian, reorg crossing deadline |
| Recovery challenged | Resolve challenge | Deterministic evidence/authorization rules and non-central resolution | Conflicting claims, guardian collusion, denial-of-service challenge |
| Recovery finalized | Activate replacement policy | New key/policy satisfies minimum security constraints and explicit owner/recovery proof | Policy downgrade, replayed activation, old-key race, invalid new key |
| Any protected state | Cancel or supersede | Explicitly authorized cancellation path and monotonically ordered policy version | Attacker cancels legitimate recovery, owner loses all factors, stale transaction |

This table lists questions and attack cases; it does not prescribe that every event or state must exist in the final protocol.

## Threat cases that must be tested

1. Attacker steals one device but not recovery factors.
2. Attacker extracts the only signing key.
3. Attacker controls a threshold of guardians.
4. Legitimate owner loses a threshold of guardians.
5. Guardian is offline during a recovery window.
6. Attacker initiates recovery before the owner notices theft.
7. Attacker attempts policy replacement with a weaker policy.
8. Owner is coerced or socially engineered into approving.
9. Recovery metadata deanonymizes the owner or links unrelated transactions.
10. A chain reorganization crosses a pending recovery transition.
11. An attacker floods recovery challenges to prevent legitimate recovery.
12. A wallet/client uses an older policy version to bypass newer restrictions.

## Invariants

- The configured strongest protection cannot be bypassed by an alternate wallet implementation.
- Recovery must not silently reduce the security level.
- Guardian thresholds, delays, cancellation rights, policy versions and updates must be explicit and deterministic.
- No central administrator has unilateral recovery or freeze power.
- Recovery and challenge operations must be replay-protected and resource-bounded.
- Reorganization behaviour must be deterministic; local wall-clock time is not a consensus input.
- Privacy leakage from recovery events is minimized and documented.

The final state machine requires formal transition tables, canonical encoding, explicit time/reorg semantics, replay protection, adversarial tests, recovery drills, and independent review.
