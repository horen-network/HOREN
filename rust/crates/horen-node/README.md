# HOREN node process

This crate adds the first executable HOREN process, `horend`, and the supervised libp2p runtime.

## Current scope

- Explicit TOML configuration for network ID, magic, genesis hash, protocol version, data directory, listeners and bootstrap peers.
- Fail-closed validation of network identifiers, canonical GenesisDescriptor bytes, descriptor/network-ID consistency and multiaddresses; no invented network or genesis constants.
- Persistent Ed25519 libp2p peer identity stored as protobuf in the data directory.
- Atomic first-write installation, owner-only permissions on Unix, corruption/symlink refusal, and stable PeerId across restarts.
- Authenticated TCP/Noise/Yamux and QUIC transports from the existing `horen-network` crate.
- Long-running Tokio Swarm event loop, listener lifecycle, bootstrap dialing, Identify address insertion into Kademlia, and network-scoped Gossipsub subscriptions.
- Network-scoped Identify and Kademlia protocol names derived from the configured 128-bit network ID, preventing accidental cross-network DHT participation.
- Bounded frame decoding of gossip announcements; received messages are logged as untrusted and are not treated as validated chain data.
- Network-scoped libp2p request/response substreams whose protocol name includes both network ID and genesis hash, using a length-bounded HOREN frame codec and a 16-stream concurrency cap.
- Persistent `chain.redb` database opened by the node; startup refuses a non-empty local chain whose canonical genesis differs from the configured genesis hash.
- Initial `GetHeaders` locator request to each newly connected peer; the node can serve bounded canonical header batches and canonical block bodies from its local validated store.
- Explicit rejection of malformed, unsupported, unknown, and non-canonical block requests.
- Ctrl-C shutdown.

## Build and first run

From the repository's `rust/` directory:

```sh
cargo run -p horen-node -- --init-config
# Edit horen.toml: supply the approved network_id (16 bytes hex),
# magic (4 bytes hex), genesis_hash (32 bytes hex), the canonical
# GenesisDescriptor::encode() bytes as hex, and protocol_version.
cargo run -p horen-node -- --config horen.toml
```

The generated template intentionally leaves consensus/network identifiers blank. HOREN has not yet finalized a deployable genesis descriptor; the node refuses to invent one.

## Security and implementation boundary

The identity file contains a private node key. Protect and back up the data directory; do not commit it, upload it, or share it. The key is not encrypted at rest; filesystem permissions are the protection in this stage.

The current runtime now has request/response transport, requests header batches from connected peers, and serves canonical headers and blocks already present in its local database. It does **not** yet validate downloaded headers against parent ancestry and RandomX, schedule/download missing blocks, validate block bodies against consensus state, insert received blocks, perform reorg-aware synchronization, or bootstrap a canonical genesis. Therefore this is sync plumbing and serving support, not completed chain synchronization. Mempool, RPC, and consensus validation of incoming gossip are also not implemented. Gossipsub remains an announcement/relay channel only. No public testnet or production-readiness claim follows from this executable alone.
