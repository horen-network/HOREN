# Research comparison matrix

This is a decision framework, not a ranking. RandomX PoW is selected only as a prototype consensus direction; it is not a complete or mainnet-approved consensus protocol. No privacy proof system, randomness source, or recovery construction is approved. Do not assign numeric scores until evaluation weights and threat assumptions are agreed.

## Candidate families and fit

| Area | Candidate family to study | Potential fit | Principal questions / incompatibilities |
|---|---|---|---|
| Node foundation | Bitcoin Core-derived architecture | Mature UTXO validation, networking, mempool, build and test infrastructure | Which Bitcoin-specific assumptions are embedded in consensus, wallet, RPC, chain parameters and upgrade logic? |
| Consensus | Proof of Work | Permissionless resource competition; mature UTXO-chain experience | Hashrate rental/concentration, attack cost, energy, selfish mining, difficulty manipulation, reorg depth and low-reward security |
| Consensus | Proof of Stake | Stake-weighted security without external mining energy | Concentration, long-range attacks, weak-subjectivity/bootstrap, slashing governance, cartel censorship and liveness |
| Consensus | BFT / committee designs | Fast deterministic finality under stated validator assumptions | Committee capture, validator set entry/exit, synchrony assumptions, equivocation evidence, network partitions and recovery |
| Privacy | Monero-style ring/stealth/confidential-value components | Separate sender ambiguity, recipient unlinkability and amount hiding | Anonymity-set quality, decoy selection, proof/verification cost, fee leakage, wallet scanning and network metadata |
| Privacy | Zcash-style shielded notes and proof systems | Strong transaction graph/value privacy with explicit commitments, nullifiers and proof verification | Circuit/version correctness, key hierarchy, proving cost, parameter provenance, upgrade boundaries and implementation complexity |
| Privacy | Elements-style Confidential Transactions | Hides amounts and asset types using commitments while preserving balance checks | Does not by itself satisfy HOREN's full sender/recipient privacy requirement; range-proof limits and asset issuance semantics add complexity |
| Randomness | drand-style threshold beacon | Publicly verifiable threshold-generated randomness | Operator threshold, collusion, withholding, liveness, beacon timing and chain-reorg interaction |
| Randomness | Commit-reveal / VRF families | Potentially verifiable selection entropy or leader selection | Last-revealer bias, grinding, key compromise, registration/Sybil attacks and timing manipulation |
| Self-Defending Money | Threshold authorization / guardian recovery | Can avoid a single-key or single-guardian failure | Guardian collusion/unavailability, recovery race, coercion, key rotation, policy downgrade and metadata leakage |
| Self-Defending Money | Consensus-enforced policy state | Makes critical limits harder to bypass with alternate clients | More complex transaction semantics, liveness/recovery edge cases, upgrade and privacy interactions |

## Evaluation dimensions

Evaluate every candidate against the same threat model and record evidence for:

1. Security assumptions and the precise adversary each construction resists.
2. Known attacks, advisories, audit scope, implementation history and unresolved findings.
3. Decentralization, permissionless participation, concentration and censorship resistance.
4. Safety and liveness under partitions, outages, withholding, reorgs and participant churn.
5. Transaction size, proof size, verifier CPU/memory, wallet proving time and mobile-device constraints.
6. Privacy guarantees for sender, recipient, amount, graph, network origin, wallet scanning and recovery.
7. Consensus determinism, canonical encodings, integer bounds and upgrade compatibility.
8. Licensing, immutable source revision, transitive dependencies, copied-file list and attribution obligations.
9. Operational burden: node hardware, backups, monitoring, recovery, release process and incident response.
10. Migration cost, backwards compatibility, independent implementation feasibility and test-vector coverage.

## Evidence record required per candidate

For each investigated mechanism, store:

- Project, exact upstream repository and immutable commit/tag/specification revision.
- Exact files and APIs under consideration; no broad "copy project X" statements.
- License and compatibility analysis, including transitive dependencies.
- Security assumptions, audit reports, CVEs/advisories, known attacks and residual risks.
- Benchmarks with hardware, compiler, configuration, data set and reproducible command.
- Required HOREN changes, protocol interactions, migration plan and failure behaviour.
- Positive/negative test vectors, fuzzing plan and independent reviewer.

## Selection rules

- Do not combine components just because they are individually mature; composition can invalidate security assumptions.
- Do not choose consensus from throughput benchmarks alone.
- Do not claim full privacy from amount hiding alone.
- Do not use a randomness beacon as a black-box API; model its threshold, withholding, timing and reorg assumptions.
- Do not treat a wallet-only restriction as Self-Defending Money.
- Do not import code until the exact source revision, license, files, modifications and security review are recorded.
- Keep candidates unranked when evidence is incomplete. A missing score is not a zero and must not be silently imputed.
