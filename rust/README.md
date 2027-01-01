# HOREN Rust protocol workspace

This workspace is the clean implementation boundary for the independent HOREN protocol. It is intentionally separate from the legacy Bitcoin Core-derived C++ tree at the repository root.

The first crate contains protocol-neutral bounded types only. It does not implement or select consensus, block format, genesis, network constants, transaction serialization, signature rules, monetary supply, denomination, fee policy, cryptographic primitives, privacy proofs, or wallet key derivation.

Do not use the legacy C++ daemon as a HOREN node. The Rust workspace becomes a HOREN node only as its protocol modules are specified, implemented, tested, and reviewed.

## Checks

```sh
cargo fmt --manifest-path rust/Cargo.toml --all -- --check
cargo test --manifest-path rust/Cargo.toml --workspace --all-targets
cargo clippy --manifest-path rust/Cargo.toml --workspace --all-targets -- -D warnings
```

The workspace forbids unsafe Rust by default. Any future FFI boundary must be isolated in a dedicated crate with an explicit safety case and tests.
