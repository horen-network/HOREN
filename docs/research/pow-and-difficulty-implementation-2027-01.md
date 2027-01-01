# PoW, difficulty, and chain-work implementation review — 2027-01-01

## RandomX and randomx-rs

- Algorithm source: https://github.com/tevador/RandomX
- Rust binding: https://github.com/tari-project/randomx-rs
- RandomX is BSD-3-Clause and provides the reference C++ implementation and known-answer tests.
- The Tari Rust binding is BSD-3-Clause, wraps the upstream C API, builds RandomX through CMake, and pins its RandomX source as a Git submodule.
- HOREN pins `randomx-rs = 1.6.0`. The binding's submodule pointer is RandomX commit `12f2c2ffe2108d6cf54c391fee33c8bc3646cdab`.
- HOREN uses light mode for verification (about 256 MiB documented memory); full-dataset mode uses about 2,080 MiB and is not implemented in this package.
- The Rust wrapper's VM is not Send/Sync; each verifier/miner worker must own a VM.
- The adapter includes an upstream known-answer vector: key `test key 000`, input `This is a test`, expected digest `639183aae1bf4c9a35884cb46b09cad9175f04efd7684e7262a0ac1c2f0b4e3f`.

HOREN does not copy RandomX source into its tree. The binding and C++ source remain external dependencies; their licenses and provenance are recorded separately.

## Tari difficulty adjustment

Reference: https://rfc.tari.com/print (MT-0120 consensus rules and the MinoTari PoW difficulty RFC).

Tari documents a linear-weighted moving average: each solve-time interval is clamped, weighted by its position in the window, and compared with weighted target time; average difficulty is derived from recent block targets. Tari's current design uses a multi-algorithm system, separate difficulty histories per algorithm, and a composite accumulated-work comparison.

HOREN has one PoW algorithm in this profile, so it does not copy Tari's multi-algorithm accumulated-difficulty product or per-algorithm windows. HOREN adapts the single-algorithm LWMA arithmetic with its own provisional parameters (60-block window, 120-second target, 1–720-second solve-time clamp). This is a new HOREN consensus choice and needs simulation before activation.

## Zebra and libp2p

Zebra is a modular Rust full node with consensus, state, networking and RPC components separated into crates. HOREN uses it as an architecture reference only; it does not inherit Zcash consensus or transaction format.

libp2p provides transport, peer identity, multiplexing, discovery and gossip building blocks. It does not provide HOREN block validity, fork choice, persistent synchronization state or reorganization semantics.

## Orchard

Orchard is a complete Zcash shielded pool specification and implementation, including commitments, nullifiers, note encryption, keys and proof circuits. It is not a generic drop-in proof verifier for HOREN. HOREN must define its own circuit statement and protocol bindings if it adopts related primitives.

## HOREN choices in this change

1. Use upstream RandomX via the Tari Rust wrapper rather than reimplementing the algorithm.
2. Use delayed 2,048-block key rotation with 64-block activation delay and a separate genesis bootstrap key.
3. Use a single-algorithm LWMA profile inspired by Tari, but with HOREN-specific parameters and 512-bit intermediates.
4. Compare forks by strictly greater cumulative expected work. Equal-work ties do not force a reorg.
5. Keep PoW engine failures distinct from invalid proofs; engine failure is local and must not be treated as a peer consensus fault.
6. Keep P2P, storage, full block validation, shielded proofs, Self-Defending Money and issuance as separate modules with their own review gates.

## Licensing

The dependency ledger records RandomX and its Rust wrapper under BSD-3-Clause, and `primitive-types` under MIT OR Apache-2.0. Release builds must retain the relevant upstream notices and produce a complete SBOM from the resolved lockfile.
