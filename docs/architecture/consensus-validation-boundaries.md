# Consensus validation and policy boundaries

Status: design constraints. RandomX PoW is the current prototype direction; full consensus rules and cryptographic transaction validity are not yet specified.

## Why the boundary matters

Every validating node must independently reach the same accept/reject result for the same protocol version, pre-state, and transaction/block bytes. Consensus validity cannot depend on a wallet's local settings, a remote API, a language model, an operator decision, a machine's wall clock, or an uncommitted database.

The Bitcoin developer guide describes independently validating nodes as the basis of agreement on a chain. It also distinguishes consensus rules from networking behaviour. HOREN must preserve that separation while defining its own rules; Bitcoin's exact rules are not inherited as HOREN decisions.

## Three distinct layers

| Layer | May decide | Must not decide |
|---|---|---|
| Consensus validity | Canonical encoding, authorization proof validity, value conservation, nullifier uniqueness, deterministic state transition, protocol activation | User-interface warnings, remote risk scores, network reputation from a single service |
| Mempool / relay policy | Local fee floor, rate limits, replacement/relay preferences, resource budgets | Whether a block is consensus-valid; irreversible ownership rules |
| Wallet / client policy | Spend limits, confirmation UX, device security, risk warnings, recovery orchestration | Claiming wallet-only controls can prevent spending after the only signing key is stolen |

## Determinism requirements

- All consensus arithmetic uses explicitly bounded integer domains and specified overflow behaviour.
- Serialization is canonical; alternate encodings cannot create distinct hashes or bypass uniqueness checks.
- Every signature, proof, and authorization object has strict length, subgroup/canonical-encoding, and version checks before expensive verification.
- The transition function is pure with respect to external state: no network calls, wall-clock reads, environment-dependent locale, mutable remote configuration, or LLM output.
- Consensus errors have stable categories for vectors and differential tests. Error text itself is not a consensus output unless explicitly specified.
- Resource limits are consensus-defined where exceeding them could produce divergent validity; local policy may be stricter but cannot accept invalid data.

## Privacy and policy interaction

Privacy proofs must prove the same value-conservation and authorization rules that transparent validation would enforce. A wallet warning cannot replace proof verification. Network-layer privacy is separate from transaction-layer privacy: hiding amounts and recipients does not hide the originating IP address or traffic patterns.

## Required test families

1. Same bytes and state produce identical results across independent implementations.
2. Integer boundary and overflow tests for every amount and counter.
3. Canonical/non-canonical encoding pairs.
4. Replay, duplicate-spend/nullifier, wrong-network, and stale-policy cases.
5. Malformed proof/signature inputs, including invalid points and edge encodings.
6. Mempool policy differences do not change block validity.
7. Wallet-only restrictions are shown to be bypassable under signing-key compromise.

No production consensus implementation should begin until the relevant transaction and state-transition rules are normative and test vectors are frozen. Experimental codecs may be used to expose interface gaps, but they must not be wired into a node or treated as consensus-complete.
