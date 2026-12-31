# Monetary policy design requirements

**No supply, ticker, premine, subsidy, decimal precision, or fee rule has been approved.**

## Required decisions

- Unit system: base-unit name, decimal precision, maximum representable amount, and canonical formatting.
- Supply: whether a hard cap exists; exact integer definition; whether lost coins are treated as circulating or simply inaccessible.
- Issuance: genesis allocation, block/epoch reward, schedule, rounding, tail emission if any, and terminal behaviour.
- Fees: fee unit, minimum relay policy vs consensus minimum, fee market, privacy-proof size/compute pricing, and anti-spam policy.
- Reward distribution: producer/validator reward, treasury if any, and whether any protocol-level allocation exists.
- PRP: source of redistributed funds, eligibility snapshot, rounding/dust, unclaimed rewards, and proof that redistribution does not create supply.
- Governance: which changes require a hard fork and how users can independently verify monetary invariants.

## Non-negotiable accounting invariants

1. All value arithmetic uses bounded integer types; floating point is forbidden for consensus amounts.
2. Every state transition preserves value except explicitly specified issuance and fee destruction/transfer.
3. No overflow, underflow, wraparound, or ambiguous rounding can create value.
4. Genesis allocation and all future issuance are auditable from consensus data.
5. PRP redistributes existing value only unless a separately approved issuance rule explicitly says otherwise.
6. No hidden founder allocation or discretionary minting authority.

Before a policy is chosen, model long-run security budget, validator/miner incentives, fee pressure, distribution concentration, and edge cases. Economic projections are assumptions, not guarantees.
