# HOREN Rust protocol workspace

This workspace is the clean implementation boundary for the independent HOREN protocol. It is separate from the legacy Bitcoin Core-derived C++ tree at the repository root.

The workspace currently contains:
- `horen-primitives`: protocol-neutral bounded value types;
- `horen-protocol`: an experimental shielded transaction envelope, canonical encoding/decoding, and in-memory replay/nullifier checks;
- `horen-consensus`: an experimental 170-byte block-header codec and contextual validation boundary (no production PoW or difficulty engine);
- `horen-policy`: an experimental owner spending-policy evaluator for per-transaction and fixed-height periodic limits with a step-up authorization boundary.

It does **not** yet contain a production proof verifier, cryptographic circuits, a complete consensus engine, genesis, network parameters, wallet keys, persistent state, P2P transport, or a complete node.

Do not use the legacy C++ daemon as a HOREN node. No Bitcoin consensus, chain identity, transaction serialization, or address format is normative for HOREN.

## Checks

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
```

Unsafe Rust is forbidden workspace-wide. Any future FFI boundary must be isolated in a dedicated crate with an explicit safety case and tests.


## RandomX and proof of work

`horen-pow` wraps the pinned upstream RandomX implementation through
`randomx-rs`. The verifier uses light mode and includes an upstream
known-answer test. The delayed key schedule and genesis bootstrap key are
documented in `docs/architecture/consensus-profile-v0.1.md`.

## Difficulty and chain work

`horen-consensus` now contains an experimental single-algorithm LWMA
difficulty function (60-block window, 120-second target) and exact 256-bit
cumulative work accounting. Equal-work forks do not force a reorganization.
These parameters remain test-network candidates pending simulation and review.
