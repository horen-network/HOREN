# HOREN reference architecture v1

**Status:** design baseline for review. This document defines boundaries and required contracts; it does not select consensus, transaction model, cryptographic primitives, monetary parameters, or launch settings.

## 1. Design objective

HOREN is intended to be an independent Layer 1 with privacy by default and owner-enforceable protection of funds. PRP is an optional, separately gated protocol feature. The architecture must make these goals explicit without pretending that imported upstream node code already implements them.

The system is divided into consensus-critical state transition logic, non-consensus node services, wallet/client security, and external operational infrastructure. The boundary is a security property: a service that can be unavailable, dishonest, or controlled by one operator must not silently decide whether a transaction is valid.

## 2. Logical architecture

```text
                 WALLET / SIGNING CLIENTS
       key custody | policy UX | proof construction
          recovery ceremony | hardware signers
                         |
                 canonical transaction
                         v
+----------------------------------------------------------+
|                  NODE APPLICATION                        |
| RPC/API | wallet-independent admission | observability   |
+------------------------------+---------------------------+
                               |
                    P2P transport / peers
                               |
+------------------------------v---------------------------+
|                 NON-CONSENSUS SERVICES                   |
| peer discovery | relay policy | mempool policy | sync    |
| rate limits | resource budgets | local indexes           |
+------------------------------+---------------------------+
                               |
                     candidate block / tx
                               v
+----------------------------------------------------------+
|               CONSENSUS-CRITICAL VALIDATOR               |
| canonical decoding | authorization | value conservation  |
| state transition | privacy proof verification             |
| nullifier/spend uniqueness | policy enforcement          |
| issuance / fees | block validity | fork-choice interface |
+------------------------------+---------------------------+
                               |
                      deterministic state
                               |
+------------------------------v---------------------------+
|                  PERSISTENT CHAIN STATE                   |
| block data | state commitments | indexes | undo/recovery |
+----------------------------------------------------------+

External systems (beacons, seed peers, monitoring, release
infrastructure) are inputs/services, never privileged validators.
```

This is a logical target, not a current executable architecture.

## 3. Subsystem contracts

### 3.1 Canonical encoding and parsing

- Every consensus object has one normative byte representation or a precisely specified canonicalization rule.
- Reject duplicate fields, non-canonical encodings, unknown critical fields, out-of-range integers, invalid lengths, and trailing bytes unless the versioned specification explicitly permits them.
- Parsing must be bounded before allocation: maximum message size, nesting/depth, vector counts, proof sizes, and CPU/memory budgets must be explicit.
- No consensus decision may depend on locale, floating-point behaviour, map iteration order, host endianness, wall-clock timezone, or unspecified library defaults.
- Positive and negative byte-level test vectors are required before implementation is considered protocol-compatible.

### 3.2 State transition and value accounting

The validator must expose a deterministic transition:

`(prior_state, canonical_transaction_or_block) -> accepted_new_state | stable_error_code`

The normative rules must define:
- authorization and replay protection;
- input/output or note/value conservation, depending on the eventual state model;
- issuance, fees, burns, rewards, and any redistribution as separate value paths;
- integer units, precision, overflow/underflow, rounding, and maximum values;
- duplicate-spend/nullifier handling and state-root updates;
- version and network binding.

The state model is not selected by this architecture document. UTXO, shielded-note, account, or hybrid models must be compared against the same requirements before an ADR selects one.

### 3.3 Consensus and finality

Consensus determines the accepted history and state order. It must be deterministic for a fixed valid input history and explicit about:
- participant/producer eligibility and adversarial influence;
- fork choice, finality, reorganization depth, and recovery after partitions;
- timestamp constraints and any difficulty/weight adjustment;
- network upgrade activation, downgrade prevention, and emergency abort;
- the security budget and assumptions required for liveness.

Mempool acceptance, relay preference, peer scoring, and local resource policy are not consensus rules. They may differ between nodes without creating divergent valid state.

### 3.4 Privacy subsystem

Privacy is an end-to-end protocol property, not a UI setting. Requirements are tracked separately for:
- sender/ownership ambiguity;
- recipient unlinkability;
- amount/value confidentiality;
- transaction-graph and timing leakage;
- wallet scanning and remote-node trust;
- IP address, peer, and network-origin leakage;
- view/disclosure, audit, backup, and recovery flows.

The selected construction must specify commitments, nullifiers, proof statements, canonical encodings, key hierarchy, parameter provenance, verifier limits, wallet proving requirements, and migration/upgrade semantics. Hiding amounts does not automatically hide sender, recipient, graph, or network origin.

Private transaction construction must fail closed. A client must not silently downgrade to a transparent transaction when privacy construction or proof generation fails. Any exceptional disclosure mode would require an explicit, separately reviewed protocol decision and user authorization.

### 3.5 Self-Defending Money

The objective is stronger than a wallet warning or a spending limit stored only in one app. The strongest owner-defined policies must be enforced in a way that an attacker cannot bypass merely by importing the key into a different wallet.

The design must specify:
- policy creation and policy versioning;
- spending limits and their accounting windows;
- step-up/threshold authorization;
- unusual-transfer signals and deterministic consensus-visible conditions, if any;
- compromised-key containment;
- recovery initiation, challenge, delay, cancellation, completion, and appeal;
- guardian/threshold selection, rotation, loss, collusion, and unavailability;
- policy downgrade prevention and recovery-key separation.

No single central administrator may possess unilateral recovery or confiscation authority. The exact enforcement model remains unresolved and requires a dedicated ADR and independent adversarial review.

### 3.6 PRP

PRP remains disabled and opt-in. It must be a deterministic state transition, not an off-chain raffle or discretionary operator payout.

Before implementation, the specification must define the source of redistributed value, eligibility snapshot, finality threshold, Sybil resistance, randomness input and verification, privacy-compatible uniqueness, payout, rounding/dust, non-claiming, reorg handling, opt-out timing, and shutdown semantics. It must prove conservation and bounded state growth. A public randomness beacon is not automatically safe: threshold compromise, withholding, timing, and chain-reorganization interactions must be modelled.

### 3.7 P2P and external services

P2P is responsible for peer discovery, transport, message relay, synchronization, and resource control. It must not define transaction validity. Threats include eclipse, Sybil peers, censorship, partition, metadata correlation, denial of service, and malicious payloads.

External services such as seed nodes, randomness beacons, explorers, monitoring, build systems, and package registries are not trusted consensus authorities. The protocol must define what happens when each is unavailable, malicious, stale, or equivocating.

## 4. Interface invariants

| Boundary | Required invariant | Failure behaviour |
|---|---|---|
| Parser -> validator | Only canonical, bounded objects cross the boundary | Reject before state mutation |
| Wallet -> node | Wallet claims are not trusted as proof of validity | Node independently validates |
| Mempool -> block validator | Admission policy cannot relax consensus rules | Revalidate every included transaction |
| Privacy verifier -> state transition | Proof validity and value constraints are both checked | Reject atomically |
| Recovery -> authorization | Recovery cannot weaken the policy it replaces | No state transition on ambiguity |
| Beacon -> PRP | Randomness is independently verified and bound to a finalized snapshot | Keep PRP disabled / defer round |
| P2P -> consensus | Peer identity and relay order do not confer authority | Validate content independently |
| Upgrade -> old state | Activation is explicit, versioned, and deterministic | Reject unsupported/ambiguous version |

## 5. Data and error discipline

- Consensus errors must have stable machine-readable codes; human-readable messages are non-normative.
- Validation must be atomic: a failed transaction cannot partially mutate state.
- Logs must not expose secret keys, recovery shares, private transaction witnesses, or unnecessary identifying metadata.
- Observability must distinguish invalid consensus data from local policy rejection, transport failure, resource exhaustion, and unavailable external services.
- Metrics must not become a covert channel that reveals private transaction contents.

## 6. Required architecture decision records

The following ADRs are required before protocol implementation:
1. State model and transaction lifecycle.
2. Consensus, fork choice, finality, and security budget.
3. Privacy construction and key hierarchy.
4. Self-Defending Money enforcement and recovery.
5. Monetary policy and genesis allocation.
6. P2P protocol and network privacy.
7. PRP economics, eligibility, randomness, and opt-in.
8. Upgrade and emergency response model.

An ADR must compare alternatives, state assumptions, identify rejected options and trade-offs, include evidence and test implications, and remain reversible where possible. No default inherited from the imported codebase is considered approved merely because it already exists.
