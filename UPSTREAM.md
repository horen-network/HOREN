

## Genesis construction and database-bootstrap research (2027-01-02)

The NR-4.1/NR-4.2 genesis design draft was prepared after reviewing three independent implementations. These are architecture references only; no source code, constants, transaction formats, or consensus rules were copied.

- **Bitcoin Core** — MIT. Reviewed `src/kernel/chainparams.cpp` for deterministic network-specific genesis construction and asserted genesis IDs, and `src/validation.cpp` for genesis insertion into block storage. References: https://github.com/bitcoin/bitcoin/blob/master/src/kernel/chainparams.cpp ; https://github.com/bitcoin/bitcoin/blob/master/src/validation.cpp
- **Monero** — BSD-3-Clause. Reviewed `src/cryptonote_core/blockchain.cpp` for per-network genesis construction on an empty database and initialization through the block-addition path. Its historical special cases are not adopted. Reference: https://github.com/monero-project/monero/blob/master/src/cryptonote_core/blockchain.cpp
- **Paradigm Reth** — Apache-2.0 OR MIT. Reviewed the explicit genesis initialization command and chain-spec-driven database initialization as an operational separation pattern. References: https://github.com/paradigmxyz/reth ; https://reth.rs/docs/src/reth_cli_commands/init_cmd.rs.html

No source files were imported. The references were consulted as current architecture examples, not as evidence that HOREN's consensus design is complete. Exact upstream revisions were not pinned because no upstream code was copied; if future work proposes source reuse, immutable commits, exact files, hashes, modifications and license review must be recorded first.

NR-4.1/NR-4.2 status: a non-normative genesis construction/bootstrap draft exists at `docs/architecture/genesis-block-bootstrap-adr-v0.1-draft.md`. It recommends binding the canonical descriptor into a genesis payload, validating the configured genesis ID against a locally reconstructed block, and adding a single atomic genesis-initialization storage transaction. It does not select consensus hash/tree rules, genesis PoW semantics, monetary constants, or founder proof construction. No executable genesis initialization was enabled.
