# HOREN block header and validation boundary v0.1

Status: experimental engineering interface. This is not a complete consensus specification and does not authorize a public testnet or mainnet.

## Header v1 encoding

The Rust crate `horen-consensus` defines an exact 170-byte fixed-width header:

| Offset | Size | Field | Encoding |
|---:|---:|---|---|
| 0 | 2 | version | unsigned little-endian |
| 2 | 16 | network ID | opaque bytes |
| 18 | 8 | height | unsigned little-endian |
| 26 | 32 | previous block ID | opaque bytes |
| 58 | 8 | timestamp | unsigned little-endian seconds |
| 66 | 32 | transaction root | opaque bytes |
| 98 | 32 | state root | opaque bytes |
| 130 | 32 | PoW target | unsigned big-endian integer |
| 162 | 8 | nonce | unsigned little-endian |

The version is currently 1. The encoding is a prototype contract, not yet a frozen network wire format. The hash algorithm and domain separation for block IDs and roots are unresolved. No implementation may silently substitute Bitcoin's header format or hash semantics.

An independent standard-library Python reference model lives in `tools/horen_consensus_reference/`. It is a test oracle only, not production node code or a RandomX implementation. The shared fixture in `spec/test-vectors/consensus-header-v1.json` is used to check byte-for-byte agreement between the reference model and future Rust/node implementations.

## Contextual validation boundary

The current implementation checks:
- expected network identifier;
- exact next height and parent identifier supplied by the caller;
- non-zero target and equality with a target supplied by a future difficulty module;
- timestamp strictly greater than median-time-past;
- timestamp no later than adjusted local time plus an explicit future-drift allowance;
- proof digest no greater than the target, using unsigned big-endian comparison.

The caller must obtain expected parent, height, target, and median-time-past from a validated candidate branch. The header validator does not choose a branch or calculate difficulty.

## Deliberately unresolved consensus decisions

Before this can be used by a node, separate normative decisions and test vectors are required for:
1. RandomX key block selection, epoch length, activation delay, seed derivation and domain separation.
2. Target encoding limits, retarget interval, adjustment formula, clamps, startup rules and timestamp inputs.
3. Chain-work arithmetic and deterministic fork choice.
4. Reorganization depth/resource policy, orphan retention and invalid-branch handling.
5. Genesis header, chain ID, network magic, ports and address prefixes.
6. Block body encoding, transaction ordering, roots, reward validation and fee accounting.
7. Version activation, upgrade signaling and rollback policy.

## Security constraints

- A production PoW adapter must pin an exact upstream RandomX commit, preserve BSD-3-Clause notices, and pass upstream known-answer tests plus HOREN-specific vectors.
- RandomX is not a guarantee that ASICs cannot exist. Its documented design aims to reduce specialized-hardware advantage; the key must change and must not be miner-selectable.
- Fast mode's memory footprint is a real node/miner deployment constraint. Verification mode, memory pressure and DoS limits must be designed explicitly.
- No mock verifier, mock PoW implementation, or test fixture may be compiled into a production node.
- Header validation is pure and does not mutate chain state. Persistent state and branch selection are separate modules.

## Exit criteria

This interface may advance from experimental only after the unresolved rules above are normative, independently reviewed, represented in cross-implementation test vectors, and exercised by multi-node fork/reorg tests.
