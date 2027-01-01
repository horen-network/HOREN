# HOREN implementation plan

This is a stage-gated plan, not a promise of a delivery date. Work must stop at a gate when a required protocol decision or independent review is missing. No mainnet, public testnet, or real-funds use is authorized.

## Stage 0 — requirements and threat model

**Work**
- Freeze the product requirements and distinguish mandatory properties from candidate implementations.
- Complete the threat model, trust boundaries, adversary capabilities, security assumptions and residual-risk register.
- Resolve conflicts between privacy, Self-Defending Money, PRP, decentralization, usability and recovery.
- Build requirement-to-test traceability.

**Exit evidence**
- Reviewed requirements with no unresolved contradictions.
- Threat model reviewed by someone other than the author.
- Each requirement has a verification method and an owner.
- No consensus or economic parameter has been inferred from Bitcoin defaults.

## Stage 1 — state and transaction protocol

**Work**
- Decide the state model and transaction lifecycle.
- Specify canonical serialization, network binding, authorization, value conservation, nullifier/duplicate-spend rules, fees and resource limits.
- Define mempool/relay policy separately from consensus validity.
- Write language-neutral positive and negative vectors before production code.

**Exit evidence**
- Versioned normative transaction/state-transition specification.
- Explicit integer ranges and overflow/underflow behaviour.
- Replay, wrong-network, duplicate-spend, malformed-encoding and boundary vectors.
- At least two independent implementations agree on all frozen vectors before a network release.

## Stage 2 — consensus, finality and upgrades

**Work**
- Compare PoW, PoS, BFT and hybrid families using the same attack model and security-budget assumptions.
- Specify leader/miner selection, fork choice, difficulty/weight adjustment, timestamps, finality, reorg handling and chain recovery.
- Define upgrade activation, downgrade prevention, abort and emergency procedures.
- Reproduce attack-cost calculations and adversarial network simulations.

**Exit evidence**
- Explicit consensus decision record with alternatives and dissent.
- Deterministic reference implementation and reorg/partition vectors.
- Independent security review of assumptions and simulations.
- Chain parameters and genesis remain unset until this stage is accepted.

## Stage 3 — privacy construction

**Work**
- Compare complete transaction constructions, not isolated primitives.
- Define sender, recipient, amount, transaction-graph, wallet-scanning, remote-node and network-origin privacy separately.
- Specify keys, viewing/disclosure, backup, recovery and migration semantics.
- Review proof systems, circuit/version, encodings, parameters, verifier limits and mobile proving cost.

**Exit evidence**
- Exact construction and version selected through an ADR.
- Parameter provenance, independent cryptographic audit and documented limitations.
- Malformed-proof, canonical-encoding, value-conservation and metadata-leakage tests.
- Fail-closed behaviour when a private transaction cannot be safely constructed; no silent transparent fallback.

## Stage 4 — Self-Defending Money

**Work**
- Specify policy creation, threshold authorization, step-up approval, recovery initiation, challenge, finalization, cancellation and policy update.
- Test stolen-key, guardian-collusion, guardian-loss, coercion, recovery-race and chain-reorganization cases.
- Ensure the strongest policy cannot be bypassed by an alternate wallet implementation.

**Exit evidence**
- Reviewed deterministic state machine and exact transition vectors.
- No unilateral central recovery/freeze authority.
- Recovery is not weaker than the spending authorization it replaces.
- Independent security review and adversarial recovery drills.

## Stage 5 — monetary policy

**Work**
- Define base units, precision, supply bounds, genesis allocation (including the parameterized Founder Allocation descriptor), issuance, fees, rounding and reward distribution.
- Specify Founder Allocation as a genesis-only issuance with consensus-enforced gradual vesting; keep amount, share, schedule and recipient key commitments unset until separately approved.
- Prove all value paths, including mint/burn/fee/reward paths, are explicit and bounded.
- Model security budget, concentration, low-reward periods and long-term incentives.

**Exit evidence**
- Complete integer accounting specification and vectors.
- No hidden or discretionary mint path.
- Reproducible supply audit from genesis through arbitrary state transitions.
- Economic assumptions and sensitivities published; projections are not presented as guarantees.

## Stage 6 — P2P, network identity and operations

**Current foundation:** horen-network defines bounded canonical frames and payload codecs, a strict network/genesis handshake, and a libp2p TCP/QUIC behaviour with signed gossip, Identify, Ping and Kademlia. It does not yet provide a persistent node runtime, peer scoring, request scheduling, or chain synchronization.

**Work**
- Integrate the HOREN frame codec with a reviewed encrypted transport (candidate: rust-libp2p TCP/QUIC + Noise/TLS + Yamux), then implement request/response block and header sync.
- Define protocol/network identifiers, peer discovery, transport security, eclipse/Sybil mitigations, resource limits and privacy leakage.
- Specify seed-node independence, monitoring, reproducible builds, signed artifacts, key ceremonies, backup and incident response.
- Define release rollback and protocol-upgrade compatibility.

**Exit evidence**
- Isolated network identifiers and reproducible genesis procedure.
- Multi-node sync, partition, eclipse, restart and upgrade tests.
- Reproducible build and signed-release evidence.
- Operational drills completed and documented.

## Stage 7 — PRP (separate optional feature gate)

**Work**
- Specify source of redistributed value, opt-in/exit, eligibility, snapshot finality, randomness, privacy-compatible uniqueness, payout, rounding, dust and unclaimed rewards.
- Prove conservation and bounded state growth.
- Test Sybil, whale, snapshot, beacon, reorg, withholding, coercion and governance attacks.

**Exit evidence**
- Complete deterministic specification and language-neutral vectors.
- Independent privacy, randomness and economic reviews.
- Strict opt-in and safe shutdown semantics.
- PRP remains disabled unless a separate explicit activation decision passes all gates.

## Stage 8 — authorized public test network

A public test network requires a separate explicit authorization. It must use unique chain/network identifiers, valueless test assets, documented limitations, monitoring, abuse handling and a clear reset/upgrade policy. A private developer regtest is not a public testnet and does not establish launch readiness.

## Stage 9 — mainnet readiness

Mainnet remains blocked until every prior gate is complete, independent protocol/cryptographic/economic/operational reviews are published, critical findings are resolved, release artifacts are reproducible and signed, and launch authorization is explicit. No single successful CI run or benchmark can substitute for this evidence.
