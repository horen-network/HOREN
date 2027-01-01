# Monetary policy design requirements

**Approved direction:** HOREN has a hard-capped supply; after genesis, block subsidy is paid only to miners; a one-time Founder Allocation may be created at genesis and must vest gradually; PRP voluntarily redistributes existing coins and never creates supply.

The authoritative decision record, invariants, candidate parameters, unresolved values, and activation gates are in [Monetary and PRP Profile v1](monetary-prp-profile-v1.md).

## Required consensus decisions still open

- Exact hard cap in atomic units and decimal precision.
- Founder allocation amount/share, shielded recipient commitment, and branch-aware vesting schedule.
- Initial block subsidy, reduction schedule, height boundaries, integer rounding, and terminal behaviour.
- Target block time and final difficulty algorithm.
- Fee unit, fee market, proof-computation pricing, and anti-spam policy.
- Coinbase maturity and branch-aware issuance accounting.
- PRP limits, snapshot rules, credential threshold and policy, randomness source/fallback, payout bounds, dust and carry-forward rules.
- Cryptographic proof system, circuits, parameter generation, and upgrade policy.

Previously discussed example values (21 million cap, 8 decimals, 120-second target, 10 HOREN subsidy, 1,050,000-block halving) are modelling candidates only, not approved consensus constants.

## Non-negotiable accounting invariants

1. All consensus value arithmetic uses bounded integers; floating point is forbidden.
2. Total genesis allocation plus all post-genesis mining subsidy never exceeds the hard cap.
3. After genesis, new issuance is only the valid block subsidy paid to the block producer.
4. Transaction fees transfer existing value and are not new issuance.
5. Founder vesting is consensus-enforced and cannot be bypassed by splitting, merging, re-wrapping, alternate wallets, or reorganization.
6. PRP redistributes existing value only; all accepted pool value is accounted for as payouts, explicitly defined fees, or carried remainder.
7. No overflow, underflow, wraparound, or ambiguous rounding can create value.
8. No post-genesis privileged mint, discretionary founder unlock, or hidden allocation exists.
9. Reorganization restores issuance, vesting, and PRP state exactly for the active branch.

Before activation, model long-run miner security budget, fee pressure, concentration, founder distribution effects, PRP incentives, Sybil economics, and edge cases. Economic projections are assumptions, not guarantees.
