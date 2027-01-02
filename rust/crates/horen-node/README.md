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

The current runtime establishes authenticated peer transports and discovery plumbing. It does **not** yet implement HOREN application-level request/response, block synchronization, mempool, RPC, or consensus validation of incoming gossip. Gossipsub is used for discovery/announcements only. No public testnet or production-readiness claim follows from this executable alone.
