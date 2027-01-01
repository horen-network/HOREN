# Particle Redistribution Protocol (PRP)

**Approved direction; inactive and not implemented.** PRP is a voluntary monthly protocol that redistributes existing HOREN to randomly selected registered participants. It never creates new coins. The owner selected anonymous credentials issued by multiple independent organizations as the eligibility direction. Public identity disclosure is not a protocol requirement.

The authoritative specification is [Monetary and PRP Profile v1](monetary-prp-profile-v1.md).

## Approved product decisions

- Monthly rounds.
- Explicit opt-in by each contributor; no automatic wallet debit.
- Randomly selected registered participants as recipients.
- Multiple independent attesters issue anonymous uniqueness credentials.
- Privacy-preserving eligibility proofs and epoch-scoped nullifiers.
- Private payouts integrated with the shielded note model.
- PRP redistributes existing value only.
- PRP remains disabled until independent review and separate activation authorization.

## Required protocol properties

- Freeze the eligibility snapshot and contribution pool before randomness is knowable.
- Use deterministic, verifiable selection; never use miner-controlled timestamps or developer-provided randomness as the sole entropy.
- Prevent credential reuse within an epoch without linking users across epochs.
- Bound contributor amounts, payout amounts, payout count, fees, and state growth.
- Define minimum eligible population, exclusions, self-award policy, rounding, dust, and unclaimed rewards/carry-forward.
- Handle attester outage, credential revocation/recovery, beacon withholding/equivocation, and chain reorganization safely.
- Prove eligibility, selection, pool accounting, value conservation, and absence of hidden issuance with production zero-knowledge proofs.
- Keep names, public identity mappings, balances, and sender-recipient payout graph private by default.

## Sybil-resistance limitation

Multiple independent attesters and anonymous credentials are the selected direction, not a proof of perfect personhood. Cryptography alone cannot establish that two anonymous credentials belong to two different physical humans. Security depends on the attesters' uniqueness policy, independence, threshold assumptions, collusion resistance, revocation and recovery design. Attesters must not control consensus, select recipients, or mint coins.

A threshold such as 3-of-5 is only a candidate and is not approved.

## Randomness

A distributed threshold beacon such as drand may be evaluated, but no external beacon is selected or trusted by default. Specify independent operators, verification, round binding, withholding/equivocation, fallback, and migration. If randomness cannot be verified, pause or carry the round forward rather than selecting recipients through a predictable fallback.

## Activation gate

PRP stays disabled until the final language-neutral specification and vectors, credential/Sybil design, randomness protocol, production shielded proofs, payout proofs, reorg/restart tests, adversarial testing, independent privacy/cryptographic/economic/consensus reviews, and a separate explicit activation decision are complete.
