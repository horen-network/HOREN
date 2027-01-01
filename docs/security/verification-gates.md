# HOREN verification gates

This checklist is a release-control aid, not a claim that any gate has passed.

| Gate | Evidence required | Current status |
|---|---|---|
| Requirements frozen | Versioned requirements and traceability with explicit conflicts resolved | Open |
| Threat model reviewed | Assets, adversaries, trust assumptions, attack trees, mitigations and residual risks | Open |
| Consensus specified | Exact state transition, fork choice, finality, reorg and upgrade rules | Open |
| Monetary rules specified | Integer supply accounting, issuance, fee and no-hidden-mint proof | Open |
| Privacy construction reviewed | Exact schemes, parameters, encodings, key model, metadata threat analysis and independent audit | Open |
| Self-Defending Money enforced | Non-bypassable authorization plus recovery and policy-update semantics | Open |
| PRP safe | Opt-in, eligibility, Sybil resistance, randomness, privacy compatibility, economic bounds and shutdown semantics | Disabled / open |
| Interoperability | Independent implementations agree on frozen positive and negative vectors | Open |
| Operational security | Reproducible builds, signed artifacts, key ceremony, monitoring, incident response and rollback drills | Open |
| Public test network | Explicit authorization, isolated network IDs, documented limitations and abuse monitoring | Not authorized |
| Mainnet | All prior gates, independent reviews and explicit launch authorization | Blocked |

## Evidence quality

- A passing unit test proves only the tested property for the tested inputs.
- A passing schema or manifest validator proves structural consistency and encoded guardrails only.
- CI passing proves that configured jobs passed for a particular commit; it does not prove unconfigured checks or security properties.
- A benchmark is not a security proof.
- A code review is not a cryptographic audit.
- A testnet launch is not a mainnet-readiness signal.

Any failed or missing gate remains open. Do not convert missing evidence into an assumed pass.
