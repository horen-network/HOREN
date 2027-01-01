# Consensus evaluation framework

**No consensus algorithm is selected.** This document defines how candidates will be compared; it is not a vote for PoW, PoS, or a hybrid.

## Candidate families

| Candidate | Potential strengths | Risks and questions to resolve |
|---|---|---|
| Proof of Work | Simple objective resource metric; mature UTXO-chain history; open participation subject to hardware | Hashrate concentration, rented/borrowed attack capacity, energy cost, mining-pool coordination, selfish mining, long-range not applicable but reorg risk remains |
| Proof of Stake | No external energy race; stake-weighted security budget | Stake concentration, validator cartel/censorship, nothing-at-stake handling, slashing governance, long-range attacks, weak-subjectivity/bootstrap assumptions |
| Hybrid | May combine distinct security properties | More complex assumptions, interactions, attack surface, and harder formal analysis; complexity is not automatically additive security |

## Mandatory evaluation dimensions

1. Permissionless participation and realistic decentralization.
2. Cost to attack, rent, acquire, or concentrate the security resource.
3. Finality, reorganization depth, censorship, and liveness under partitions.
4. Bootstrap trust, checkpoints, weak-subjectivity, and recovery from catastrophic forks.
5. Hardware and bandwidth requirements for validators/miners and ordinary full nodes.
6. Economic security budget over time, including low-fee and low-reward periods.
7. Difficulty/weight adjustment and timestamp manipulation resistance.
8. Compatibility with private transactions and Self-Defending Money state.
9. Upgrade safety, implementation maturity, testability, and auditability.
10. Failure modes if the network loses a large fraction of participants.

## Decision rule

A candidate is not eligible for selection until a written threat model, quantitative attack-cost model, adversarial simulation plan, independent implementation review, and documented dissent are available. A small testnet demonstration is not evidence of mainnet security.

Do not select consensus because it is easiest to inherit from Bitcoin Core. The inherited code currently encodes Bitcoin-specific assumptions and must be deliberately adapted.
