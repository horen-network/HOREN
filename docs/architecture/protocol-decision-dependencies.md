# Protocol decision dependencies

Status: planning artifact. It deliberately does not choose consensus, cryptography, issuance, or network parameters.

Decisions are not independent. A choice made too early can invalidate later privacy, recovery, wallet, and economic work.

## Dependency order

| Decision group | Must be resolved first | Must produce | Cannot be treated as complete until |
|---|---|---|---|
| Threat model and adversary assumptions | Product requirements and trust assumptions | Assets, adversaries, capabilities, trust boundaries, failure budgets | Independent review challenges the assumptions |
| State and transaction model | Threat model; privacy goals | State transition model, ownership representation, nullifier/commitment needs, serialization | Conservation, replay, and double-spend invariants have vectors |
| Consensus and finality | Threat model; state-transition rules | Leader/miner selection, fork choice, finality/reorg model, upgrade activation | Attack-cost and partition/reorg analysis is reproducible |
| Privacy construction | Transaction model; threat model | Reviewed proof system, key hierarchy, note/output model, scanning, recovery/view model | Audits, parameter provenance, performance and metadata analysis exist |
| Self-Defending Money | Authorization semantics; transaction model | Non-bypassable spend policy, recovery and policy-update state machines | Stolen-key, guardian-collusion, recovery-abuse and liveness tests pass |
| Monetary policy | State model; consensus; security budget | Supply bounds, issuance schedule, fees, no hidden mint path | Integer proofs/vectors and economic attack analysis pass |
| P2P and network identity | Consensus/finality and privacy requirements | Chain identifiers, peer protocol, transport/privacy strategy, eclipse/Sybil mitigations | Network simulation and compatibility tests pass |
| PRP | Privacy model; monetary policy; identity/eligibility; randomness | Opt-in rules, snapshot, eligibility, randomness, proofs, payout and shutdown | Sybil, beacon, concentration, privacy and supply-bound reviews pass |
| Genesis and upgrade process | All normative protocol decisions | Reproducible genesis ceremony, versioning, activation and rollback/abort semantics | Independent reproducibility and upgrade tests pass |

## Hard ordering rules

- Do not choose a proof system before the transaction/state model is defined.
- Do not choose a consensus algorithm from throughput benchmarks alone; security budget and reorg/finality assumptions come first.
- Do not design PRP payouts before supply accounting, privacy-compatible eligibility, and randomness threat models are settled.
- Do not promise recovery that depends on a single guardian, operator, cloud account, or wallet vendor.
- Do not equate transport encryption with network anonymity.
- Do not implement genesis constants while any consensus or monetary field remains unresolved.

## Exit criteria for protocol freeze

Protocol freeze requires a versioned normative specification, complete machine-readable parameters, language-neutral positive and negative vectors, deterministic reference implementation, independent implementation agreement, threat-model review, cryptographic audit, reproducible genesis procedure, and a documented upgrade policy. Passing a manifest validator is only a bookkeeping/safety check and is not evidence that these criteria have been met.
