# HOREN Monetary and PRP Profile v1

**Status:** owner-approved economic architecture; numerical consensus parameters remain unapproved.
**Scope:** independent HOREN Layer 1. This document does not authorize public testnet, mainnet, real-funds use, or PRP activation.

## 1. Approved decisions

1. HOREN has a hard-capped monetary supply. No tail emission is planned.
2. After genesis, block subsidy is paid only to the miner of a valid block. Transaction fees are transferred to the block producer under the eventual fee rules; fees are not new issuance.
3. Genesis may create a one-time Founder Allocation. It is part of, not additional to, the same maximum supply.
4. Founder Allocation is subject to gradual, consensus-enforced vesting. No post-genesis administrator mint, edit, seizure, or discretionary unlock exists.
5. PRP is voluntary and runs monthly.
6. PRP redistributes existing HOREN to randomly selected registered participants. PRP does not issue new coins.
7. PRP eligibility uses anonymous credentials issued by multiple independent attesters. Public identity disclosure is not a protocol requirement.
8. PRP payouts must preserve transaction privacy and be verifiably correct by every validating node.

These decisions supersede older repository text saying founder allocation, issuance direction, or PRP direction had not been selected. They do not freeze numerical parameters or cryptographic constructions.

## 2. Monetary accounting

All consensus amounts are bounded integers in atomic units. Floating-point arithmetic is forbidden.

Let MAX_SUPPLY be the hard cap, GENESIS_FOUNDER_ALLOCATION the one-time founder amount, and MINING_ISSUANCE the cumulative sum of valid post-genesis block subsidies.

The invariant is:

    GENESIS_FOUNDER_ALLOCATION + MINING_ISSUANCE <= MAX_SUPPLY

Genesis allocation is created exactly once by the reproducible genesis transition. There is no privileged mint key or administrative mint endpoint.

After genesis, new issuance is exclusively block subsidy paid to the miner. A valid block's coinbase may claim no more than block subsidy plus valid transaction fees. Only the subsidy is new issuance; fees are existing value transferred to the miner.

The validator rejects overclaim, duplicate coinbase, malformed reward destinations, overflow, and any state transition violating value conservation. If remaining issuance is less than the scheduled subsidy, only the remaining amount may be issued. Once the cap is reached, subsidy is zero. Exact terminal-height and rounding rules must be deterministic and covered by vectors.

## 3. Founder Allocation and vesting

Founder Allocation is a one-time genesis distribution to a shielded recipient commitment. Its amount, recipient commitment, vesting schedule, and descriptor version must be committed by the reproducible genesis specification.

Vesting is enforced by consensus-valid transaction proofs, not wallet UI, RPC policy, hosted services, or trusted administrators. Maturity derives from branch-specific consensus context (for example, block height), never a local clock. Splitting, merging, change creation, re-wrapping, recovery, and reorganization must not weaken or bypass the original lock condition.

Founder spending keys and recovery material must never be stored in this repository, genesis source files, CI logs, node configuration, or release artifacts.

Founder amount, percentage, vesting duration, cadence, start height, and recipient key are not selected. No placeholder value may be activated in a network profile.

## 4. Mining issuance

The intended consensus family is RandomX Proof of Work. Mining subsidy is the only recurring new issuance and is paid only to the valid block producer.

Candidate values previously discussed for modelling were: 21,000,000 HOREN cap, 8 decimal places, 120-second target block interval, 10 HOREN initial subsidy, and a 1,050,000-block halving interval. These are illustrative candidates only, not approved constants. They must not be inserted into mainnet consensus code or genesis until exact atomic-unit accounting, founder allocation, rounding, security budget, and long-run miner incentives have been modelled and explicitly approved.

The final schedule must specify exact integer cap and precision, initial subsidy, reduction schedule, epoch boundary convention, integer rounding, terminal behaviour, cumulative issuance, coinbase maturity, fee policy, and branch-aware reorganization accounting.

A reorganization removes issuance on detached blocks and applies issuance on the selected branch. Supply is derived from the active validated branch, not the sum of all blocks ever observed.

## 5. PRP purpose and operation

PRP is a voluntary monthly redistribution protocol. A holder explicitly opts in and commits an amount of already-owned HOREN. The protocol divides the pool into bounded smaller payouts and assigns them to randomly selected registered participants.

PRP never creates new value. For each finalized round:

    accepted_pool = valid_payouts + explicitly_defined_fees + carried_remainder

Any fee must be explicitly specified, bounded, and disclosed before opt-in. No undisclosed protocol or operator fee is allowed.

Required properties:
- explicit opt-in and clear confirmation of amount and fees;
- no unilateral or recurring debit from a participant wallet;
- immutable round commitment after the contribution cutoff;
- eligibility snapshot committed before randomness is revealed;
- unbiased, publicly verifiable randomness with explicit trust and failure assumptions;
- deterministic selection and payout construction;
- at most one payout per credential per round, unless a later reviewed specification changes this;
- privacy-preserving prevention of self-awards, or an explicit statement of the residual limitation;
- bounded payout count, minimum and maximum payout, deterministic dust handling and remainder carry-forward;
- insufficient eligible participants or randomness outage causes safe deferral, not arbitrary fallback selection or confiscation;
- branch-aware rollback and replay on reorganization;
- strict opt-out and credential revocation/recovery semantics.

## 6. Anonymous eligibility and Sybil resistance

Participants are selected from a registered set represented by cryptographic commitments (for example, a Merkle tree). The public chain must not contain names, passport data, addresses, or a public mapping from a person to a wallet.

Multiple independent attesters issue anonymous credentials after applying a documented uniqueness policy. Threshold issuance is a candidate. The threshold, number of attesters, admission policy, revocation, recovery, collusion assumptions, and governance remain unselected.

A zero-knowledge membership proof establishes eligibility without revealing identity. A domain-separated nullifier prevents reuse of the same credential in the same monthly epoch while avoiding linkability across epochs. Credential issuance and redemption should be unlinkable to the extent supported by the selected construction.

Cryptography cannot prove that two anonymous credentials belong to two different physical humans without an external uniqueness assumption. Sybil resistance therefore depends on attester independence, admission policy, collusion resistance, and operational audits. This trust assumption must be explicit to users.

Attesters cannot mint, select recipients, alter the ledger, or control consensus. Attester outage must not create an emergency privileged bypass.

## 7. Randomness and selection

Eligibility snapshot and contribution pool commitments must be fixed before round randomness becomes knowable. Selection is deterministic from the committed snapshot and a verifiable random value.

Do not use local wall-clock time, miner-controlled timestamps, a single cheaply grindable block hash, or developer-provided randomness as the sole entropy source.

A distributed threshold randomness beacon such as drand may be evaluated, but is not selected or trusted by default. The final design must specify threshold assumptions, independent operators, signature verification, round binding, withholding/equivocation behaviour, fallback, and migration. If randomness cannot be verified, the round pauses or carries forward; it must not silently switch to predictable randomness.

## 8. Privacy and value conservation

PRP integrates with HOREN's shielded note model. Required primitives include note commitments, nullifiers, authenticated commitment trees, note encryption/scanning, authorization, and zero-knowledge proofs of eligibility, non-reuse, deterministic selection, pool accounting, payout bounds, value conservation, and absence of hidden issuance.

A public registry of balances or public sender-recipient payout graph is not acceptable as the default design. The proof system, curves, circuits, setup assumptions, parameter ceremony, implementation, and audit remain unselected. A placeholder verifier or always-accept test stub is not production cryptography.

## 9. Consensus state and reorganization

Monetary, vesting, credential-root, PRP-round, nullifier, pool, and payout state must be deterministic and branch-aware. Persistent storage must support atomic detach/attach, restart recovery, and replay from authenticated checkpoints or snapshots.

Reorganization must roll back founder vesting maturity and spends, block issuance and coinbase maturity, PRP snapshots and round transitions, contribution commitments and payout notes, and credential/payout nullifiers.

No external service or LLM decides consensus validity. External attesters and randomness providers are untrusted inputs verified against protocol rules.

## 10. Open parameters

The following remain unapproved and require modelling, protocol design, test vectors, and explicit owner approval:

- MAX_SUPPLY and atomic-unit precision;
- founder allocation amount/share, recipient commitment, and vesting schedule;
- initial block subsidy, reduction schedule, epoch boundaries, rounding, and terminal behaviour;
- target block time and final difficulty algorithm;
- transaction fee policy and minimum relay policy;
- PRP contribution/payout bounds, payout count, fee, dust and carry-forward rules;
- minimum eligible population and snapshot/cutoff rules;
- attester count, threshold, admission/uniqueness policy, revocation and recovery;
- randomness beacon, fallback and failure policy;
- ZK proof system, circuits, parameter generation, audit and upgrade policy.

Do not infer values from Bitcoin, Monero, Zcash, or earlier illustrative examples. No mainnet genesis may be generated from unresolved values.

## 11. Open-source research and reuse

Use mature projects as engineering references and reuse libraries/components only after licensing and security review:
- Bitcoin Core: reference for transparent PoW issuance, coinbase validation, chainwork, and node operations; not HOREN's normative protocol.
- Monero: research reference for RandomX integration and privacy-oriented transaction design; no assumed protocol compatibility.
- Zcash Orchard and Halo 2: references for shielded notes, commitments, nullifiers, and proof-system engineering; HOREN needs its own protocol integration and audit.
- Zebra: reference for modular Rust full-node architecture, validation pipeline, state, P2P sync, and operational interfaces.
- Semaphore: reference for anonymous group membership proofs and nullifier-scoped anti-replay.
- drand: candidate reference for publicly verifiable distributed randomness, not an unconditional consensus dependency.

For every copied or adapted source component, preserve upstream license, copyright and attribution; record exact upstream repository, version/commit, modified paths and local patches; and run dependency, license, and security review. Research inspiration is not code reuse and must be described accurately.

## 12. Activation gates

PRP remains disabled until a final language-neutral specification and vectors, audited credential issuance and Sybil assumptions, verifiable randomness and safe outage behaviour, production shielded transaction/value-conservation proofs, deterministic selection and payout proofs, reorg/restart tests, adversarial testing, independent privacy/cryptographic/economic/consensus reviews, and separate explicit activation authorization exist.

Founder Allocation remains absent or zero in network configuration until the owner approves its exact amount, recipient commitment, and vesting schedule and reproducible genesis vectors pass.

A private developer regtest is not a public testnet. A public testnet requires separate authorization and valueless test assets. Mainnet and real-funds use require all prior gates, reproducible signed releases, independent audits, resolution of critical findings, operational drills, and explicit launch authorization.

## 13. Implementation status

The Rust prototype now includes parameterized subsidy/cap arithmetic, founder vesting arithmetic, a canonical genesis descriptor and initial founder-state constructor, branch-local cumulative issuance in persistent state deltas, a canonical shielded coinbase envelope, and a monetary block-validation path that checks the reward proof interface against subsidy plus block fees. These are implementation foundations, not production issuance: the proof verifier is not a cryptographic circuit, reproducible genesis and exact monetary parameters are unresolved, coinbase maturity is absent, and founder vesting is not yet enforced by a shielded proof. The repository still does not claim production shielded transfers, anonymous credentials, PRP, a complete full node, or a public network. Implementation status must be reported separately from design status.
