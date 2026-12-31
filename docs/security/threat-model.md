# Initial HOREN threat model

Assets: spend/recovery authority; transaction confidentiality/unlinkability; supply correctness; consensus safety/liveness; PRP eligibility/randomness; software integrity; user/network metadata.

Adversaries: remote attacker; malicious/eclipsing peer; censoring/reordering producer; reorg attacker; stolen-key/device attacker; malicious/colluding guardians; PRP Sybil/selection manipulator; compromised beacon operator; malicious dependency maintainer; dishonest release operator.

Objectives: no invalid state transition or unauthorized inflation; no central consensus operator; scoped/testable privacy; stolen single key cannot defeat strongest owner policy; PRP cannot mint unbounded value or bias selection; reproducible/provenance-tracked releases.

Attack surface: parsing/proof verification; authorization/recovery; mempool vs consensus; peer discovery/transport/eclipse; timestamps/difficulty/finality/reorg; supply arithmetic/overflow; backups/signers/guardians; PRP snapshots/eligibility/beacon; dependencies/build/release signing.

Every consensus-critical component needs unit/property tests, negative vectors, fuzzing where appropriate, and failure-mode analysis. Cryptographic components require independent specialist review. CI is necessary, never sufficient, for security.
