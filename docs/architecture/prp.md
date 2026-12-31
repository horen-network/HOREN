# Particle Redistribution Protocol (PRP)

**Proposed and disabled.** Current concept: voluntary monthly redistribution of a defined portion of eligible funds to randomly selected registered holders. Percentage, eligibility, proof system, and randomness source are not selected.

Requirements: explicit opt-in/exit; deterministic verifiability; unbiased selection resistant to block-producer, whale, registration, and beacon manipulation; Sybil resistance without public identity; privacy-compatible eligibility; defined snapshot/reorg, rounding, dust, minimum payout, exclusions, unclaimed funds; strict economic bounds; beacon outage/equivocation/withholding/shutdown behaviour.

A public registry or balances undermine privacy. A private eligibility proof must prevent duplicate registrations and prove correct selection without revealing identity. This is a protocol research problem, not a generic random-number API.

drand may be researched, not trusted by default. Specify threshold assumptions, operators, verification, timing, reorgs, fallback, and bias opportunities. No activation before complete specification, economic analysis, privacy proof, adversarial testing, and independent audit.
