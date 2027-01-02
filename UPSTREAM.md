# Upstream source provenance

## Bitcoin Core source snapshot

- Upstream repository: https://github.com/bitcoin/bitcoin
- Imported branch label: `master`; the import is a source-tree snapshot and does not retain the upstream Git history.
- Reconstructed upstream revision for the comparison documented in this repository: `bc8779d0269c3da882cbc0da8910e1eac7d98080`.
- **Important:** this revision was reconstructed from upstream commit history. The original import process did not record an immutable upstream revision in machine-readable provenance. It must not be represented as independently proven importer metadata.
- HOREN initial import commit: `fd36508db2c303c59394d68288f2cbb7acc5ef89e6f6002e774f6b6279160348`.
- HOREN source-file restoration commit: `f42fb0300ef7d453c28b34b75e9088efc82cb07f861b6d6ff37be88836cb41ea`.
- HOREN Git object IDs are 64 hexadecimal characters; upstream Bitcoin Core commit IDs above are 40 hexadecimal characters. They belong to different repositories and must not be conflated.
- Finalized tree comparison: 3,320 upstream entries and 3,387 HOREN entries; zero upstream paths were missing; HOREN contained 67 additional paths (54 files and 13 directories).
- Four same-path files had different byte lengths: `.github/workflows/ci.yml`, `CONTRIBUTING.md`, `README.md`, and `SECURITY.md`.
- The initial import tree had 3,299 entries and was missing 12 upstream blob files; later restoration commits brought the finalized path set to completeness.
- **Verification limitation:** path-set completeness is not byte-for-byte content identity. A full per-file cryptographic content comparison against the pinned upstream revision has not yet been completed. The differing files also require a documented patch review.
- Preserve all upstream copyright notices and applicable license terms. The root [COPYING](COPYING) file does not replace per-component license review.

## License and attribution status

The root project carries MIT terms, but the imported tree contains separately licensed components and notices. Known license-bearing files include:

- `COPYING`
- `contrib/debian/copyright`
- `contrib/macdeploy/LICENSE`
- `src/crc32c/LICENSE`
- `src/crypto/ctaes/COPYING`
- `src/ipc/libmultiprocess/COPYING`
- `src/leveldb/LICENSE`
- `src/minisketch/LICENSE`
- `src/secp256k1/COPYING`

This is an initial inventory, not a complete SBOM or legal compatibility conclusion. Before distributing binaries, generate a per-file and transitive-dependency license inventory, retain notices, and review obligations for every bundled component.

## Local workflow patch

The upstream `.github/workflows/ci.yml` is retained with its original Bitcoin Core copyright and MIT notice. HOREN narrows its triggers to source/build/test inputs so documentation-only protocol work does not queue the full multi-platform C++ build matrix. The dedicated `HOREN specification checks` workflow handles manifest, validator, and specification regression tests. Revisit the path filters when HOREN-specific C++ directories are added.

## Future third-party code policy

Before copying/adapting code, record the immutable upstream commit, exact files, cryptographic hashes, license, modifications, security review, and rationale. Preserve copyright/license notices. Research targets only (not approved for code import): Monero https://github.com/monero-project/monero ; Zcash https://github.com/zcash/zcash ; Orchard https://github.com/zcash/orchard ; Halo 2 https://github.com/zcash/halo2 ; Elements https://github.com/ElementsProject/elements ; drand https://github.com/drand/drand .

Do not assume these projects' cryptography, consensus, code, or licenses are directly interoperable.


## Additional architecture research (2027-01)

The following projects were reviewed as architectural references for the current P2P and node-integration work. This is not a code-import record; no source files from these repositories were copied in the P2P frame-codec update.

- **ZcashFoundation/Zebra** — independent Rust full-node architecture; staged structural, semantic and contextual validation, persistent finalized state, and competing-chain handling. Reference: https://github.com/ZcashFoundation/zebra and https://zebra.zfnd.org/next/
- **tari-project/tari** — modular base-node, consensus, P2P, wallet and miner decomposition; RandomX and node service architecture. Reference: https://github.com/tari-project/tari and https://rfc.tari.com/RFC-0111_BaseNodeArchitecture
- **monero-project/monero** — mature production PoW chain, RandomX integration, peer protocol and wallet/network privacy threat surfaces. Reference: https://github.com/monero-project/monero. Treat as architectural research unless a future file-level license and provenance review approves reuse.
- **libp2p/rust-libp2p** — transport security, authenticated peer identity, stream multiplexing, peer discovery and request/response building blocks. Candidate released crate version reviewed: 0.57.1; MIT. Reference: https://github.com/libp2p/rust-libp2p
- **zcash/halo2 and zcash/orchard** — mature shielded proof-system and transaction-construction references. They are not drop-in HOREN circuits; adapting them would require a separate protocol, circuit, key, parameter, audit, and license decision. References: https://github.com/zcash/halo2 and https://github.com/zcash/orchard

The HOREN P2P wire envelope is an original implementation in this repository. Its transport integration should use libp2p rather than hand-rolling encryption, peer authentication, NAT traversal, or multiplexing. Any future import must pin immutable upstream revisions, retain all notices, and document exact modified files.



## Shielded cryptography, note tree and wallet primitives (2027-01-02)

The following released crates are pinned as dependencies rather than copied into HOREN source. They are build-time dependencies; HOREN does not call a remote Zcash service at runtime.

- **orchard 0.17.0** — MIT OR Apache-2.0. Used for the Ironwood V3 bundle, Orchard circuit, proof generation/verification, note encryption/decryption, nullifier derivation and action commitments. HOREN adds its own transaction envelope, HOREN sighash domains, network/Genesis binding, fee policy, parent-anchor rule and branch-local state. Package: https://crates.io/crates/orchard/0.17.0 ; source: https://github.com/zcash/orchard
- **zcash_primitives 0.32.1** — MIT OR Apache-2.0. Used only for the canonical v6 Orchard bundle component reader/writer. HOREN does not import Zcash transaction consensus or block rules. This release requires Rust 1.91.0. Package: https://crates.io/crates/zcash_primitives/0.32.1
- **zcash_protocol 0.12.1** — MIT OR Apache-2.0. Supplies the protocol branch identifier and canonical value representation required by the pinned v6 component codec. Package/source: https://crates.io/crates/zcash_protocol/0.12.1 ; https://github.com/zcash/librustzcash
- **incrementalmerkletree 0.9.2** — MIT OR Apache-2.0. Used for Orchard frontier and membership-path types. HOREN persists its own canonical frontier encoding and ordered note leaves, and reconstructs the frontier on state recovery. Package: https://crates.io/crates/incrementalmerkletree/0.9.2

Architecture research (no source copied):
- **Zcash librustzcash** — reviewed the separation between shielded protocol primitives, wallet backend, chain scanning and transaction construction. HOREN currently integrates protocol-level note decryption and witness construction but does not yet include a complete wallet backend. https://github.com/zcash/librustzcash
- **Zcash Foundation Zebra** — reviewed staged validation and chain-state integration; used as a design reference for fail-closed block acceptance. https://github.com/ZcashFoundation/zebra
- **Monero** — reviewed production privacy and wallet/network metadata threat surfaces. https://github.com/monero-project/monero
- **Bitcoin Core** — reviewed block sync, chainwork and reorganization architecture. https://github.com/bitcoin/bitcoin
- **rust-libp2p 0.57.1** — MIT. Used as a released dependency for authenticated transport, peer identity, stream multiplexing and request/response networking. https://github.com/libp2p/rust-libp2p

The Orchard and librustzcash projects explicitly warn that their components remain under active development; their use does not make HOREN independently audited or production safe. HOREN has no runtime dependency on a Zcash node, API, server, or external network, but the current shielded proof circuit and v6 bundle codec are build-time dependencies on the pinned Orchard/Zcash Rust crates. Eliminating that source dependency would require a separately audited HOREN-maintained fork or an independently specified proof system; this has not been done and must not be claimed. The exact direct crate versions above are pinned in Cargo manifests. A full transitive SBOM and Cargo.lock review must be generated once a Rust toolchain is available.

## Node runtime integration (2027-01-02)

- **rust-libp2p 0.57.1** (MIT): HOREN uses the released libp2p API for Ed25519 identity protobuf persistence, authenticated Noise/Yamux TCP, QUIC, Tokio Swarm polling, Identify, Ping, Kademlia and signed Gossipsub. The P2P runtime follows the official rust-libp2p ping example and Kademlia Identify-address integration guidance. No third-party Rust source was copied; HOREN calls the published crate API. The exact crate version is pinned in `rust/crates/horen-network/Cargo.toml` and `rust/crates/horen-node/Cargo.toml`.
  - References: https://github.com/libp2p/rust-libp2p/tree/v0.57.1 ; https://libp2p.github.io/rust-libp2p/libp2p/kad/index.html
  - License: MIT (upstream repository).
- **Bitcoin Core P2P developer guide** (MIT documentation/project): the existing HOREN message model and later sync design use request/data separation and network-aware peer communication as architectural references. This NR-1/NR-2 implementation does not copy Bitcoin wire messages or consensus logic.
  - Reference: https://developer.bitcoin.org/devguide/p2p_network.html
- **Paradigm Reth** (Apache-2.0 OR MIT): used as a modularity reference only; no source imported into this runtime.
  - Reference: https://github.com/paradigmxyz/reth

No upstream source file was copied into the HOREN node runtime in this change. Third-party dependencies remain subject to a future generated SBOM and transitive license inventory before binary distribution.


## Request/response and chain-sync research (2027-01-02)

The NR-3 sync transport and serving path were designed after reviewing these independent projects and their current documentation. These are architecture references, not source imports:

- **libp2p/rust-libp2p 0.57.1** — MIT. The released request-response behaviour provides negotiated per-request substreams, a pluggable bounded codec, explicit request/response events, and response channels. HOREN uses the pinned libp2p request-response API and a small original length-delimited codec around HOREN's existing canonical frame format; it does not use CBOR/JSON as the consensus wire format. References: https://github.com/libp2p/rust-libp2p/tree/v0.57.1 ; https://docs.rs/libp2p-request-response/0.29.0/ ; https://libp2p.github.io/rust-libp2p/libp2p/request_response/index.html
- **Bitcoin Core P2P developer guide** — MIT project/documentation. The headers-first model separates header discovery/partial header checks from parallel block-body retrieval, rather than trusting a single peer's block stream. HOREN adopts the separation as a design reference only; it does not copy Bitcoin message encodings, limits, consensus rules, or checkpoints. Reference: https://developer.bitcoin.org/devguide/p2p_network.html
- **ParityTech Substrate / Polkadot SDK sc_network** — the client/network components are GPL-3.0-or-later WITH Classpath-exception-2.0; Substrate primitives and utilities are separately Apache-2.0. Documentation reviewed as an architecture reference only. Its chain-scoped /sync/2 request-response protocol separates block requests/responses from transaction notifications and gossip. The docs explicitly describe the networking API as unstable; HOREN does not import Substrate source or SCALE message definitions. Reference: https://paritytech.github.io/substrate/master/sc_network/index.html
- **Paradigm Reth** — Apache-2.0 OR MIT. Reviewed as a modular execution/networking architecture reference; no code imported for NR-3. Reference: https://github.com/paradigmxyz/reth

Historical NR-3 boundary (superseded by the node sync integration recorded below): at that earlier commit, responses were decoded but not accepted into chain state. The bounded codec still rejects oversized lengths before allocation, rejects trailing bytes, caps concurrent streams at 16, and namespaces the sync protocol by network ID and Genesis hash. No third-party source files were copied.


## Genesis construction and database-bootstrap research (2027-01-02)

The NR-4.1/NR-4.2 genesis design draft was prepared after reviewing three independent implementations. These are architecture references only; no source code, constants, transaction formats, or consensus rules were copied.

- **Bitcoin Core** — MIT. Reviewed `src/kernel/chainparams.cpp` for deterministic network-specific genesis construction and asserted genesis IDs, and `src/validation.cpp` for genesis insertion into block storage. References: https://github.com/bitcoin/bitcoin/blob/master/src/kernel/chainparams.cpp ; https://github.com/bitcoin/bitcoin/blob/master/src/validation.cpp
- **Monero** — BSD-3-Clause. Reviewed `src/cryptonote_core/blockchain.cpp` for per-network genesis construction on an empty database and initialization through the block-addition path. Its historical special cases are not adopted. Reference: https://github.com/monero-project/monero/blob/master/src/cryptonote_core/blockchain.cpp
- **Paradigm Reth** — Apache-2.0 OR MIT. Reviewed the explicit genesis initialization command and chain-spec-driven database initialization as an operational separation pattern. References: https://github.com/paradigmxyz/reth ; https://reth.rs/docs/src/reth_cli_commands/init_cmd.rs.html

No source files were imported. The references were consulted as current architecture examples, not as evidence that HOREN's consensus design is complete. Exact upstream revisions were not pinned because no upstream code was copied; if future work proposes source reuse, immutable commits, exact files, hashes, modifications and license review must be recorded first.

NR-4.1/NR-4.2 status: a non-normative genesis construction/bootstrap draft exists at `docs/architecture/genesis-block-bootstrap-adr-v0.1-draft.md`. It recommends binding the canonical descriptor into a genesis payload, validating the configured genesis ID against a locally reconstructed block, and adding a single atomic genesis-initialization storage transaction. It does not select consensus hash/tree rules, genesis PoW semantics, monetary constants, or founder proof construction. No executable genesis initialization was enabled.


## Atomic genesis storage primitive (2027-01-02)

- Added `ChainStore::initialize_genesis` as a storage-only operation. It accepts a caller-validated height-zero record and deterministic initial state changes, refuses any non-empty/partially initialized database, and commits the block, state delta, undo baseline, genesis metadata, canonical height-zero index, tip metadata, and initial state in one redb write transaction.
- Added tests for persisted/reopened genesis state and indexes, rejection of malformed genesis shape, and refusal to replace an already initialized chain. These tests are authored but have not been executed because a Rust toolchain is not available in the current development environment.
- The API does not validate the descriptor, genesis block ID, RandomX, payload/state roots, or founder proof. Those remain the responsibility of the not-yet-implemented consensus construction and validation path. No upstream code was copied for this storage operation.


## Founder wallet recovery research (2027-01-02)

The Founder Sovereign Recovery ADR was prepared after reviewing four independent open-source wallet projects and their recovery designs. These are architecture/standards references only; no third-party source code was copied or imported.

- **Bitcoin Core** — MIT. Reviewed deterministic HD wallet restoration and the operational distinction between key recovery and wallet metadata backup. HOREN uses the general principle that a root backup must deterministically reproduce wallet keys; it does not copy Bitcoin address formats or assume Bitcoin derivation paths are suitable for HOREN shielded keys. References: https://github.com/bitcoin/bitcoin ; https://github.com/bitcoin/bitcoin/blob/master/doc/managing-wallets.md
- **Monero** — BSD-3-Clause. Reviewed mnemonic-seed restoration, optional seed-offset passphrase behavior, wallet-password reset, and chain rescan requirements. HOREN uses these as wallet-recovery UX and threat-model references only; it does not copy Monero key formats or wallet code. References: https://github.com/monero-project/monero ; https://www.getmonero.org/resources/user-guides/restore_account.html ; https://www.getmonero.org/resources/user-guides/restore_from_keys.html
- **Trezor Firmware / SLIP-39** — firmware monorepo has mixed licensing: core/storage are generally GPLv3, crypto is mostly MIT, and individual files may carry separate notices. Reviewed the published SLIP-39 threshold backup model and 2-of-3 recovery semantics. HOREN references the published standard and documentation only; no firmware source or GPL code was copied. Exact standard revision and implementation/library must be pinned before code is written. References: https://github.com/trezor/trezor-firmware ; https://docs.trezor.io/trezor-firmware/core/misc/slip0039.html
- **Argent Contracts** — GPL-3.0. Reviewed contract-based guardian/social recovery and delayed escape as a contrasting design. HOREN deliberately does not adopt guardian recovery for the founder allocation because the requirement is recovery without depending on other people. No Argent source is imported. Reference: https://github.com/argentlabs/argent-contracts

No upstream source files, cryptographic implementations, wallet formats, or contract code were imported. Before any future dependency or source reuse, pin an immutable revision, review exact files and license obligations, and document hashes, modifications, and security rationale. SLIP-39 and BIP-39 are proposed interoperability standards, not yet frozen HOREN wallet consensus or key-derivation rules.

The ADR explicitly rejects a recovery backdoor: if all recovery shares and all copies of the root secret are lost and the mnemonic is forgotten, cryptographic ownership cannot be reconstructed by the protocol. No server, guardian, identity provider, or developer override is introduced.


## Consensus and shielded-validation research (2027-01-02)

The HOREN consensus profile proposal was prepared after reviewing current upstream implementations and documentation. These are architecture/protocol references only; no source files were copied in this documentation change.

- **Bitcoin Core** — MIT. Reviewed deterministic network genesis parameters, block validation, chainwork, and transaction Merkle tree architecture. https://github.com/bitcoin/bitcoin
- **Monero** — BSD-3-Clause. Reviewed RandomX integration, branch-aware chain validation, emission and transaction privacy engineering. https://github.com/monero-project/monero
- **Tari** — BSD-3-Clause. Reviewed modular Rust base-node/wallet/miner separation, RandomX mining and LWMA operation. The Tari mining RFC describes a 90-block LWMA window in its own multi-PoW profile; HOREN does not adopt Tari's constants. https://github.com/tari-project/tari ; https://rfc.tari.com/RFC-0131_Mining
- **Zcash Foundation Zebra** — repository includes Apache-2.0 and MIT licensed components. Reviewed staged structural, semantic and contextual block validation, persistent chain state, and competing-chain handling. https://github.com/ZcashFoundation/zebra
- **Zcash Orchard** — MIT/Apache-2.0 dual-licensed repository. Reviewed shielded Action format and proof verification. HOREN now integrates the pinned Orchard circuit and bundle codec into its envelope and consensus state, but it is not an audited or complete user wallet. https://github.com/zcash/orchard
- **Zcash Halo2** — MIT/Apache-2.0 dual-licensed repository. Reviewed proof-system integration requirements. https://github.com/zcash/halo2

No source code, consensus constants, transaction formats, or cryptographic parameters were imported or copied for this research. The monetary values in the consensus profile document are frozen engineering constants in code, not activated public-network parameters. Any future code reuse requires immutable commit pinning, exact file-level license review, retained notices, hashes, modification records, and security review.


## HOREN v0.1 genesis, monetary profile, Merkle roots and local mining (2027-01-02)

The implementation choices in this tranche were informed by current public source and protocol documentation from at least three independent projects:

- **Bitcoin Core** — MIT. Reviewed deterministic chain parameters/genesis identity, target-based proof of work, cumulative chainwork and transaction Merkle commitments. Reference: https://github.com/bitcoin/bitcoin
- **Monero** — BSD-3-Clause. Reviewed RandomX use, branch-history-dependent consensus inputs, emission arithmetic and privacy transaction validation. Reference: https://github.com/monero-project/monero
- **Tari** — BSD-3-Clause. Reviewed modular Rust node/miner architecture, RandomX mining and LWMA difficulty design. Reference: https://github.com/tari-project/tari ; https://rfc.tari.com/RFC-0131_Mining
- **Zcash Foundation Zebra** — repository contains Apache-2.0/MIT components. Reviewed staged validation, persistent branch state and reorganization architecture. Reference: https://github.com/ZcashFoundation/zebra

These projects were used as architectural references only. No source code, consensus constants, wire formats, or cryptographic parameters were copied.

HOREN v0.1 engineering decisions now implemented in source:
- Monetary profile: 21,000,000 HOREN hard cap; 100,000,000 atomic units per HOREN; founder allocation exactly 10% (2,100,000 HOREN), created once at Genesis and immediately spendable; mining budget 18,900,000 HOREN; initial subsidy 9 HOREN; halving every 1,051,200 blocks; integer-only right-shift reward schedule with final subsidy clamped to the remaining budget. The final issuance block is height 10,334,401 and its exact remaining subsidy is 436,800 atomic units.
- Genesis descriptor v2 is fixed-width (124 bytes), includes the profile version, network identity, timestamp, initial target, RandomX bootstrap key and public founder recipient commitment; it has no founder vesting fields.
- Genesis is a deterministic unmined anchor with nonce zero. The v2 Genesis ID is domain-separated BLAKE3 over the descriptor commitment, canonical header, canonical body length and canonical body bytes. Height one is the first RandomX-mined block.
- Initial PoW target is 2^240 (65,535 expected hashes); RandomX key epoch/delay are 2,048/64 blocks and are defined in the consensus profile crate; the PoW crate re-exports the constants and resolves the key against the candidate branch.
- The local nonce miner uses the same ProofOfWork interface and target comparison as block validation, with a bounded attempt budget.
- Transaction Merkle root v2 commits the leaf count. State root v5 uses count-committing Merkle sets for nullifiers and output commitments, plus the Orchard note-tree root/size and cumulative issuance.

Verification caveat: these changes include authored regression tests, but no Rust compiler/toolchain was available in the execution environment. cargo fmt, cargo check, cargo test, RandomX execution, cross-platform vectors and multi-process network tests have not been run. These changes must not be described as build-verified or public-testnet-ready.



## Node sync, branch activation and local two-node testnet (2027-01-02)

Architecture references reviewed for this integration:
- **rust-libp2p 0.57.1** — MIT. Authenticated peer transport, request-response substreams and peer identity. https://github.com/libp2p/rust-libp2p
- **Bitcoin Core** — MIT. Headers-first synchronization, locator semantics and cumulative-work chain selection. https://github.com/bitcoin/bitcoin
- **Zcash Foundation Zebra** — Apache-2.0/MIT components. Staged header/body validation, branch-local state and reorganization handling. https://github.com/ZcashFoundation/zebra

The node runtime now validates received headers against the candidate branch, resolves the branch-specific RandomX key, requests the matching body, verifies the complete block including Orchard coinbase proof and state root, persists it, and activates only strictly greater-work branches. The offline `--verify-chain` command rechecks canonical headers, RandomX, difficulty, shielded proofs, branch state and cumulative work.

The `--create-local-testnet` command generates a disposable network identity, a real local Orchard founder key/proof, two independent node configs and databases, and two real RandomX-mined blocks, with an Orchard private transfer in height two. `scripts/run-local-testnet.sh` starts both loopback nodes, waits for node 2 to accept both blocks, stops the processes, and runs full chain verification against node 2. The generated key is testnet-only and is written with restrictive file permissions.

This workflow and its tests are implemented in source but were not executed in this environment: cargo/rustc are unavailable. Do not claim compilation, real multi-process synchronization, or proof test success until the script and test suite are run on a supported Rust toolchain.