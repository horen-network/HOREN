# HOREN test strategy

## Test layers

- **Specification tests:** schema, required fields, forbidden implicit defaults, release gates.
- **Deterministic unit tests:** amount arithmetic, serialization, signature/proof parsing, state transitions.
- **Property tests:** conservation of value, no duplicate spends/nullifiers, deterministic validation, bounds under random inputs.
- **Negative vectors:** malformed encodings, invalid proofs, wrong chain IDs, replayed transactions, overflow, duplicate registration, invalid policy transitions.
- **Functional tests:** multi-node sync, mempool policy, reorgs, partitions, upgrade activation, wallet recovery.
- **Fuzzing:** parsers, serializers, proof boundary adapters, P2P messages, RPC inputs, wallet import/restore.
- **Differential tests:** independent implementations must agree on accept/reject outcomes for the same consensus vectors.
- **Adversarial simulations:** eclipse, censorship, colluding validators/guardians, beacon withholding, recovery abuse, denial of service.
- **Operational drills:** backup restore, key rotation, guardian loss, release rollback, incident response.

## Test-vector rules

Every consensus test vector must state the protocol version, network, pre-state, exact input bytes, expected accept/reject result, resulting state/root, and reason code. Vectors must be stable and language-neutral. Never use wall-clock time, nondeterministic randomness, or remote API responses as implicit test fixtures.

## CI policy

CI should run fast deterministic checks on every change and heavier fuzz/integration suites on scheduled or explicitly requested workflows. Test results must be retained with the commit SHA. A green CI run is not a cryptographic audit or a proof of economic security.
