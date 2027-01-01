# Third-party dependency and source notices

This is a direct-dependency ledger, not a complete software bill of materials.

| Dependency | Pinned version/source | License | HOREN use | Provenance |
|---|---|---|---|---|
| `randomx-rs` | crates.io `=1.6.0` | BSD-3-Clause | Rust binding for consensus PoW verification | Tari Development Community; https://github.com/tari-project/randomx-rs |
| RandomX C++ | submodule commit `12f2c2ffe2108d6cf54c391fee33c8bc3646cdab`, bundled by the pinned wrapper release | BSD-3-Clause | Actual PoW implementation | https://github.com/tevador/RandomX |
| `primitive-types` | crates.io `=0.14.0` | MIT OR Apache-2.0 | U256/U512 difficulty and chain-work arithmetic | Parity Technologies; https://github.com/paritytech/parity-common |
| `redb` | crates.io `=5.0.1` | MIT OR Apache-2.0 | ACID persistent block/state tables and atomic canonical-chain transitions | Christopher Berner; https://github.com/cberner/redb |
| `blake3` | crates.io `=1.8.9` | CC0-1.0 OR Apache-2.0 OR Apache-2.0 WITH LLVM-exception | Domain-separated prototype transaction Merkle tree and modeled state commitment | BLAKE3 team; https://github.com/BLAKE3-team/BLAKE3 |

HOREN does not copy or modify RandomX C++ source. Any release containing these dependencies must reproduce the relevant license texts and copyright notices in source distributions and accompanying documentation/materials for binary distributions.

The selected redb release requires Rust 1.90; the HOREN Rust workspace MSRV is set accordingly. The storage design uses redb's transactional B+tree tables and crash-safe commit semantics. HOREN-specific chain rules and state schemas remain original work.

Before release, run license and vulnerability scans against the resolved Cargo.lock and produce an SPDX or CycloneDX SBOM. This repository does not yet contain a generated lockfile for the new dependency graph.
