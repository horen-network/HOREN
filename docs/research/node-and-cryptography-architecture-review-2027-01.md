# Node and cryptography architecture review — 2027-01-01

This review informs implementation choices; it does not freeze HOREN consensus or authorize copying third-party code.

## Projects reviewed

### Zebra — Zcash Foundation
Repository: https://github.com/ZcashFoundation/zebra  
Documentation: https://zebra.zfnd.org/next/

Useful mechanisms: separate structural, semantic, and branch-contextual validation; persistent finalized state with non-finalized competing branches; full-node sync and peer-serving lifecycle; release/versioned database migration discipline.

HOREN application: preserve staged validator boundaries and branch-specific state. Zebra's Zcash rules, proof formats, and network protocol are not HOREN rules.

### Tari
Repository: https://github.com/tari-project/tari  
Base-node RFC: https://rfc.tari.com/RFC-0111_BaseNodeArchitecture  
Base-layer overview: https://rfc.tari.com/base_layer

Useful mechanisms: modular base-node services with asynchronous message boundaries; separation of base node, P2P communications, wallet, and miner; RandomX integration and operational PoW experience; explicit peer communications security.

HOREN application: use modular node services and independently reviewable boundaries. Do not copy Tari consensus or its hybrid mining model.

### Monero
Repository: https://github.com/monero-project/monero  
Technical documentation: https://docs.getmonero.org/technical-specs/

Useful mechanisms: production RandomX integration and operational PoW engineering; peer-to-peer relay and wallet/network metadata threat analysis; explicit distinction between transaction privacy and network-layer privacy.

HOREN application: compare operational attack surfaces and RandomX lifecycle. No Monero transaction or consensus rules are inherited.

### rust-libp2p
Repository: https://github.com/libp2p/rust-libp2p  
Crate reviewed: libp2p 0.57.1, MIT, Rust 1.88 minimum.

Useful mechanisms: authenticated encrypted transports (Noise/TLS), TCP/QUIC, multiplexing, Identify, Kademlia, connection limits, request/response.

HOREN application: recommended transport, not consensus. HOREN retains its own message schemas and validates every received object.

### Zcash Orchard and Halo 2
Repositories: https://github.com/zcash/orchard and https://github.com/zcash/halo2  
Protocol upgrade reference: https://zips.z.cash/zip-0257

Useful mechanisms: integrated shielded note, commitment, nullifier, encryption and proof construction. Circuit/version/verification-key changes are consensus upgrades, not ordinary library upgrades. Security incidents show why circuit-level soundness, exact versions, and upgrade boundaries need independent scrutiny.

HOREN application: compare as the leading research baseline for a shielded design. Orchard is not a drop-in HOREN transaction format; any adaptation needs its own protocol design, circuit review, license review, test vectors, and audit.

## Reuse and license discipline

This update introduces no copied third-party source code. The new HOREN P2P frame codec is original code and uses the already-pinned BLAKE3 dependency. The transport recommendation is based on the upstream libp2p project; it is not yet a runtime dependency.

Before any future source import, record immutable upstream commit/tag, exact paths, content hashes, license and notices, modifications, dependency closure, security review, and rationale. GPL-licensed Monero code is architecture reference only unless a separate compatibility review approves a specific reuse path.
