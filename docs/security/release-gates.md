# Security and release gates

Do not advertise a HOREN public testnet or mainnet until the gates pass.

Protocol: consensus/fork-choice/finality/difficulty/genesis/network IDs frozen; issuance/supply/premine/fee arithmetic specified; transaction/address/signature formats and upgrade process specified.

Privacy: reviewed default construction; sender/recipient/amount and metadata leakage documented; proof/nullifier negative vectors; view-key/backup model reviewed; independent cryptographic audit.

Self-Defending Money: stolen-single-key threat model; strongest policy cannot be bypassed by another client; recovery/guardian collusion reviewed; transitions tested; independent review.

PRP: opt-in/exit; private eligibility/Sybil resistance; randomness/manipulation resistance; supply/rounding bounds; separate activation gate and audit.

Network/operations: eclipse/DoS/reorg/censorship tests; reproducible builds and release provenance; fuzz/regression/external review; public testnet findings triaged before mainnet.
