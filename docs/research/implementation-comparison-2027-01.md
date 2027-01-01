# Protocol implementation research notes — 2027-01-01

Research snapshot for architectural comparison only. These notes do not approve code reuse, cryptographic adoption, or a consensus choice. Re-check upstream specifications and security advisories before any implementation decision.

## Bitcoin Core

Bitcoin Core's developer documentation describes full nodes independently validating blocks and transactions against consensus rules. Its P2P guide explicitly notes that consensus rules do not define networking behaviour. This supports a strict separation between consensus validation and relay/transport policy.

**HOREN implication:** reuse of node infrastructure does not automatically give HOREN an independent protocol. HOREN must replace or explicitly parameterize network identity, genesis, consensus, issuance, transaction rules, and wallet assumptions. Source-level changes alone do not establish a new protocol.

Sources: https://developer.bitcoin.org/devguide/block_chain.html ; https://developer.bitcoin.org/devguide/p2p_network.html

## Monero

The Monero technical specification separates sender privacy (ring signatures), recipient privacy (stealth addresses), amount privacy (RingCT), and IP/propagation privacy (Dandelion++ with explicit limitations). Its documentation notes that remote-node wallet use does not provide IP protection by default and that Tor/I2P wrapping is a separate consideration.

**HOREN implication:** "private transactions" is not a single checkbox. The threat model must separately cover sender ambiguity, recipient unlinkability, amount hiding, wallet scanning, remote-node trust, IP leakage, timing, and traffic analysis. A transaction proof system does not by itself solve network metadata leakage.

Source: https://docs.getmonero.org/technical-specs/

## Zcash / Orchard / Halo 2

The Zcash protocol specification defines proof encodings and verifier checks, while ZIP-257 documents a concrete Orchard circuit soundness correction and a corresponding verifying-key change and canonical proof-length rule for NU6.2. This is a practical example that proof-system implementation and consensus rules must evolve together under carefully specified activation.

**HOREN implication:** copying a proof verifier without the exact protocol version, circuit, verification key provenance, canonical encoding checks, and upgrade boundary is unsafe. A cryptographic primitive's reputation is not a substitute for reviewing the exact circuit and deployed rules.

Sources: https://zips.z.cash/protocol/protocol.pdf ; https://zips.z.cash/zip-0257

## Elements

Elements documents Confidential Transactions and asset issuance as consensus-integrated features. Its documentation explains that value commitments are checked for balance and that asset issuance/reissuance has explicit consensus semantics. It also documents that blinding precision and amount bounds can create information leakage when configured inconsistently.

**HOREN implication:** confidential value commitments require explicit range/balance constraints and carefully matched numeric limits. Asset issuance machinery is not a drop-in answer to HOREN's single-native-coin monetary policy or PRP; it adds a different asset authority model and consensus surface.

Sources: https://elementsproject.org/features/confidential-transactions ; https://elementsproject.org/elements/asset-issuance/

## Cross-project conclusions

1. Transaction privacy, network privacy, wallet scanning, and operational privacy must be reviewed as separate layers.
2. Cryptographic verifier code is inseparable from its encodings, parameters, circuit/version, and activation rules.
3. Consensus validity and P2P/mempool policy need distinct interfaces and test suites.
4. "Built on Bitcoin" is not a protocol decision; it is a codebase lineage statement.
5. No source from these projects is approved for import by this research note. Record immutable revisions, file paths, license compatibility, modifications, and independent review before reuse.

## Limitations

This is a focused desk-research snapshot, not a full code audit, formal cryptographic review, economic analysis, or legal opinion. It does not establish that HOREN can safely combine any of these systems.


## RandomX

The upstream RandomX project is a C++11 proof-of-work implementation under BSD-3-Clause. Its documented fast mode uses about 2,080 MiB of shared memory; light mode uses about 256 MiB and is substantially slower. The upstream guidance recommends deriving the key from blockchain data, rotating it on a deterministic schedule, and introducing a delay between the key block and activation so miners cannot choose the key. The reference Monero-style schedule described upstream changes the key at heights where `height % 2048 == 64`, using the block at the preceding 2048-height boundary.

**HOREN implication:** RandomX remains a candidate/prototype direction, not an approved production consensus. Before integration, HOREN must normatively define the seed/key block selection, reorg behaviour, activation height, canonical PoW input bytes, verification resource limits, and pinned upstream revision. The memory requirements also affect mobile/light-node feasibility. RandomX's design goal is to reduce specialised-hardware advantage; it is not a guarantee that ASICs cannot exist.

Source: https://github.com/tevador/RandomX (README, build, license and proof-of-work guidance).

## Independent Rust node architecture: Zebra

Zebra is an independent Rust full-node implementation for Zcash. Its documented architecture is divided into reusable crates for chain types, consensus, networking, state, RPC, and related services. Its node persists chain state and validates the network's consensus rules rather than acting as a thin RPC client.

**HOREN implication:** use the modular separation as an engineering reference: `horen-primitives`, `horen-consensus`, `horen-protocol`, `horen-state`, `horen-network`, `horen-rpc`, and wallet/miner binaries should have narrow interfaces. HOREN must not copy Zebra's Zcash rules or treat its implementation as a security audit of HOREN.

Sources: https://github.com/zcashfoundation/zebra ; https://zebra.zfnd.org/internal/zebrad/index.html

## Integrated Rust base-layer architecture: Tari

Tari's repository describes a Rust implementation containing its base-layer blockchain, consensus rules, P2P stack, node, wallet, miner, and gRPC-facing applications.

**HOREN implication:** study how a protocol repository separates node operation, wallet signing, mining, and application APIs while maintaining a shared protocol implementation. The existence of these components is a useful integration model, not evidence that HOREN's own cryptographic or economic choices are correct.

Source: https://github.com/tari-project/tari

## P2P propagation: rust-libp2p Gossipsub

The rust-libp2p Gossipsub implementation uses a bounded-degree mesh for message propagation and gossip metadata for peer coordination. The protocol specification explicitly treats Gossipsub as a pub/sub routing layer; it does not define blockchain consensus, block validity, fork choice, or durable block retrieval.

**HOREN implication:** Gossipsub may be evaluated for bounded transaction/block announcements, but HOREN still needs authenticated peer identity, request-response block/transaction retrieval, sync rules, rate limits, peer scoring, anti-eclipse strategy, and deterministic validation outside the networking layer. Gossip acceptance must never imply consensus acceptance.

Sources: https://github.com/libp2p/rust-libp2p ; https://github.com/libp2p/specs/tree/master/pubsub/gossipsub ; https://docs.rs/libp2p/latest/libp2p/gossipsub/

## Updated engineering conclusions

1. Build the independent node as a modular Rust workspace; keep the legacy C++ tree isolated and preserve its provenance.
2. Treat RandomX as a separately pinned native dependency behind a narrow PoW interface. Do not implement an unreviewed imitation of the algorithm in Rust.
3. Separate block announcements from block retrieval and consensus validation. P2P protocols are transport/availability mechanisms, not validity rules.
4. Design persistent chain state and reorganisation support before wiring transaction acceptance into a running node; the current in-memory sets are only test scaffolding.
5. Keep wallet authorization, node consensus, and RPC presentation as separate trust domains.
6. None of these comparisons closes the unresolved privacy circuit, issuance, PRP, or recovery design gates.
