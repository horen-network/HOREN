# HOREN implementation plan

Phase 0 — decisions: requirements traceability, threat model, consensus comparison, state/transaction model, reviewed privacy construction, issuance/fees, genesis/network IDs, address format, upgrades; resolve privacy/PRP and Self-Defense/consensus conflicts.

Phase 1 — protocol layer: explicit HOREN chain selection/parameters; unique genesis and vectors; deterministic issuance/transaction rules; no network-ID overlap; unit/property/functional/fuzz tests.

Phase 2 — privacy: selected transaction format and proof verifier; malformed-proof and negative vectors; wallet interoperability, metadata leakage, mobile performance.

Phase 3 — Self-Defending Money: authorization/recovery state machines; non-bypassable threshold/guardian or alternative reviewed enforcement; stolen-key, collusion, recovery, hostile-policy-update tests.

Phase 4 — PRP (separate gate): opt-in, snapshot, eligibility, randomness, payouts, shutdown; prove supply bounds and incentives; implement only after privacy-compatible proof and randomness review.

Phase 5 — testnet/hardening: reproducible builds, signed releases, seed nodes, monitoring, incident response, public testnet, independent protocol/cryptographic/operational review. Mainnet only after all release gates pass.
