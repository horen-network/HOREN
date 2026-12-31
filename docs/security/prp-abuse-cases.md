# PRP adversarial and economic abuse cases

PRP remains opt-in and disabled. This register lists attacks that a future design must address.

| Attack | Failure mode | Required mitigation/evidence |
|---|---|---|
| Sybil registration | One actor registers many apparent holders | Privacy-preserving uniqueness mechanism with explicit assumptions |
| Whale concentration | Large holders dominate selection or rewards | Eligibility and weighting analysis; distribution simulations |
| Snapshot manipulation | Actor moves funds around cutoff to qualify | Deterministic snapshot rule, maturity/lock assumptions, reorg handling |
| Beacon bias | Producer or beacon operator chooses/withholds favourable randomness | Publicly verifiable randomness, threshold assumptions, bias-resistance proof |
| Selective withholding | Beacon output withheld when result is unfavourable | Liveness/fallback policy that cannot be manipulated into rerolling |
| Reorg grinding | Competing blocks alter snapshot or entropy | Commit/reveal or delayed finalization analysis; bounded reorg assumptions |
| Privacy deanonymization | Registry links identities, balances, or participation | Private eligibility proof and minimal public state |
| Dust/griefing | Tiny accounts create state or payout overhead | Minimum eligibility and bounded state-cost rules |
| Payout inflation | Arithmetic or duplicate claims create new value | Conservation proof, integer bounds, nullifier uniqueness |
| Coercion/forced enrollment | Users are enrolled without informed consent | Explicit opt-in, clear exit semantics, no default enrollment |
| Governance capture | Parameters changed to favour insiders | Consensus upgrade rules and transparent notice/activation process |

## Questions that must be answered before implementation

What exactly is redistributed: a holder's balance, a protocol pool, a fee fraction, or another source? Is selection uniform per person, per address, per unit held, or another rule? How is personhood/uniqueness achieved without identifying users? What is the precise snapshot finality assumption? What happens if a selected recipient cannot claim? Can a participant exit before a period closes? How are rewards taxed/treated in the protocol's accounting model?

Do not code PRP from the current one-sentence concept. It is not yet a deterministic protocol specification.
