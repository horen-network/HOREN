# HOREN adversarial test catalog

**Status:** test-design baseline. These are required test families, not evidence that the tests or protocol features already exist.

## 1. Test philosophy

Every normative invariant needs:
1. a positive vector proving a valid transition is accepted;
2. a negative vector proving a nearby invalid transition is rejected;
3. a boundary vector for minimum, maximum, and overflow conditions;
4. a stateful sequence for replay, ordering, reorganization, and recovery;
5. an independent implementation or oracle where feasible.

Tests must distinguish protocol validity from local relay policy. Fuzzing and CI can find defects but do not prove cryptographic soundness or protocol security.

## 2. Consensus and state-transition cases

| Test family | Adversarial input / sequence | Required result |
|---|---|---|
| Canonical serialization | Alternate encodings of the same logical object | Accept only the normative encoding |
| Parser bounds | Oversized lengths, deep nesting, huge vectors, truncated fields | Stable rejection without unbounded allocation |
| Integer safety | Max values, overflow, underflow, negative-to-unsigned conversion, rounding edges | No wraparound or value creation |
| Value conservation | Inputs/commitments do not balance outputs, fees, issuance | Reject with no partial state mutation |
| Replay / network binding | Transaction replayed on another network or protocol version | Reject |
| Duplicate spend | Same input/nullifier spent twice, including competing blocks | At most one valid spend in accepted state |
| Ordering | Same transactions in different block/order contexts | Deterministic validity and state result |
| Reorganization | Valid competing branches, rollback and replay | State follows the normative fork/finality rule |
| Upgrade boundary | Old/new versions immediately before, at, and after activation | Deterministic version handling |
| Invalid block atomicity | Invalid transaction appears after valid transactions in candidate block | Entire invalid block rejected; no partial commit |

## 3. Privacy cases

- Invalid, malformed, non-canonical, wrong-version, and oversized proofs are rejected.
- A proof cannot authorize value creation, hidden inflation, or a duplicate nullifier.
- Sender, recipient, amount, graph, timing, wallet scanning, and network-origin claims are tested independently.
- Wallets do not silently disclose a transaction or create a transparent fallback when private construction fails.
- Viewing/disclosure keys reveal only their documented scope and cannot spend.
- Backup, restore, device migration, and key rotation do not accidentally reuse secret nonces or leak witnesses.
- Remote-node responses cannot silently substitute an incomplete or malicious view of wallet history.
- Error messages, RPC responses, telemetry, and fee estimation do not reveal private witness material.
- Metadata leakage is tested under realistic multi-peer and remote-node configurations, not inferred from proof-system properties.

## 4. Self-Defending Money cases

- Stolen primary key attempts a spend under each policy level.
- Policy update is attempted using only the compromised key.
- Guardian threshold is not met; guardian set colludes; guardian set is unavailable; one guardian is compromised.
- Recovery is raced against a legitimate spend, a policy update, and a chain reorganization.
- Recovery challenge expires, is replayed, is cancelled, or is submitted on the wrong network.
- Recovery credentials are rotated while an old device remains online.
- A recovery procedure cannot silently lower spending limits or replace the owner policy with weaker rules.
- A user can safely recover after losing a device without a central operator being able to seize funds.
- The protocol remains live when optional guardians are unavailable, subject to the chosen recovery policy.

Expected outcome: no unauthorized state transition; all legitimate recovery paths have explicitly specified liveness assumptions. Ambiguous cases must fail closed and be surfaced to the owner.

## 5. PRP cases (must pass before activation)

- Eligibility snapshot is taken from a finalized, versioned state.
- Reorgs around snapshot height cannot be exploited to enter/exit eligibility opportunistically.
- Sybil splitting, address rotation, dusting, and identity churn do not create extra weight unless explicitly allowed by the specification.
- Beacon withholding, collusion, delayed publication, equivocation, stale rounds, and timing manipulation are tested.
- The selected randomness cannot be ground by a block producer or last revealer under the stated threat model.
- Every payout is deterministic, conserved, bounded, and reproducible by all nodes.
- Opt-out takes effect at the exact specified boundary; no implicit enrollment.
- Rounding, dust, unclaimed rewards, and state growth have explicit bounded behaviour.
- PRP can be disabled or safely deferred without corrupting consensus state.
- Participation and payout do not reveal more transaction or ownership information than the approved privacy model permits.

PRP must remain disabled if any required proof, randomness source, or eligibility condition is unavailable or unverifiable.

## 6. P2P and operational cases

- Eclipse and Sybil peer sets; malicious address advertisements; seed-node outage.
- Partition, asymmetric connectivity, latency spikes, message duplication, reordering, and delayed delivery.
- Malformed messages, oversized inventory, decompression bombs, and repeated expensive proof submissions.
- Clock skew, stale timestamps, and wall-clock manipulation.
- Disk full, database corruption, interrupted writes, crash during block connect/disconnect, and restart recovery.
- Slow peers, peer churn, bandwidth exhaustion, and request amplification.
- Release artifact mismatch, compromised dependency, compromised build runner, and unsigned/incorrectly signed release.
- Backup restoration and disaster recovery from a verified chain state.

## 7. Required artefacts per test

Each test record should include:
- stable test ID and requirement ID;
- exact protocol version and network identifier;
- input bytes or deterministic sequence;
- initial state commitment and expected final state commitment;
- expected accept/reject result and stable error code;
- reference implementation/version;
- regression test location and reviewer;
- whether the test is unit, property, fuzz, differential, integration, or adversarial simulation.

## 8. Release blockers

The following are release blockers, not warnings:
- any disagreement between independent implementations on frozen vectors;
- any consensus nondeterminism or unbounded parser/resource behaviour;
- any value-conservation, replay, duplicate-spend, or authorization bypass;
- any proof-verification ambiguity or unreviewed cryptographic parameter;
- any route around the strongest Self-Defending Money policy;
- any undisclosed transparent fallback;
- any PRP path that is enabled without a separate reviewed activation decision;
- any genesis, supply, or consensus parameter not reproducibly derived from an approved specification;
- any unresolved critical/high security finding.

A green CI run is necessary for code changes but never overrides these blockers.
