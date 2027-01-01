# ADR 0006: Consensus direction for the independent prototype

Status: **Accepted for prototype evaluation; not approved for mainnet.**

## Decision

Build the first independent HOREN consensus prototype around **permissionless Proof of Work (PoW)**, using RandomX as the initial proof-of-work candidate. HOREN will define its own block header, chain identity, difficulty/weight adjustment, fork-choice rules, timestamp constraints, issuance interface, and upgrade rules. No Bitcoin consensus code or Bitcoin chain parameters are normative for HOREN.

RandomX is a reusable PoW primitive, not a complete consensus protocol. Its use does not make HOREN a Monero network and does not transfer Monero's consensus rules or economics.

## Why this direction

- Permissionless mining avoids a fixed validator committee and does not require a stake-weighted governance set.
- RandomX was designed to make general-purpose CPUs competitive by using random program execution and memory-hard techniques. Its reference project documents independent audits and a BSD-3-Clause license.
- A mature, externally reviewed primitive is a safer starting point than inventing a new hash/PoW algorithm.
- The choice gives HOREN a materially different consensus primitive from Bitcoin's SHA-256d without copying another chain's full protocol.

## Costs and unresolved risks

- RandomX's fast mode requires about 2,080 MiB of shared memory; light mode uses about 256 MiB but is substantially slower. This raises the minimum verification and node-resource burden.
- CPU-oriented PoW does not guarantee ASIC resistance, decentralization, or fair mining. Pool concentration, rented hashpower, botnets, energy costs, and low-reward security remain threats.
- PoW provides probabilistic settlement, not instant deterministic finality. Reorg policy and confirmation guidance must be explicit.
- RandomX is implemented in C++; a Rust-first node will need a narrow, audited FFI boundary or a separately validated implementation. Consensus code must not depend on unsafe ad-hoc bindings.
- The upstream audit history is useful evidence, not a substitute for reviewing the exact version, build flags, dependency tree, and HOREN integration.

## Rules before implementation

1. Pin an immutable upstream RandomX revision and verify its BSD-3-Clause license and bundled Argon2/Blake2b obligations.
2. Build a deterministic cross-platform test-vector suite and compare at least two independent implementations or independently built binaries.
3. Specify seed/key-block selection, epoch transitions, block target, retarget window, timestamp median, maximum future drift, fork choice, reorg handling, and anti-grinding rules before enabling mining.
4. Benchmark mining and verification on low-end desktop, laptop, ARM, and server hardware.
5. Simulate hashpower rental, majority attacks, selfish mining, network partitions, long outages, and low-reward conditions.
6. Obtain independent consensus and implementation review before any public testnet.

## Alternatives considered

- **Bitcoin-style SHA-256d PoW:** mature but too closely inherits Bitcoin's consensus lineage and has a materially different hardware economy.
- **Proof of Stake:** avoids mining energy but introduces stake concentration, validator cartel, slashing/governance, long-range, and weak-subjectivity assumptions that are not yet justified for HOREN.
- **BFT committee consensus:** fast finality under explicit validator and network assumptions, but conflicts with the current goal of open permissionless participation unless a robust validator admission/economic model is separately designed.
- **New HOREN-invented PoW:** rejected for the prototype because inventing a new consensus hash would create unnecessary cryptographic risk.

## Scope

This ADR selects a **prototype direction only**. It does not set block time, difficulty constants, rewards, supply, genesis values, network ports, or mainnet launch parameters. Those remain unset until threat modelling, simulations, and independent review pass.

References:
- RandomX source and specification: https://github.com/tevador/RandomX
- RandomX design notes: https://github.com/tevador/RandomX/blob/master/doc/design.md
- Monero technical documentation (context only): https://docs.getmonero.org/
