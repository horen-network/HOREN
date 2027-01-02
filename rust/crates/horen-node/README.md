# HOREN node process

This crate adds the first executable HOREN process, `horend`, and the supervised libp2p runtime.

## Current scope

- Explicit TOML configuration for network ID, magic, Genesis ID, the canonical 124-byte GenesisDescriptorV2, the 170-byte Genesis header and canonical Genesis body, protocol version, data directory, listeners and bootstrap peers.
- Fail-closed verification of descriptor/network identity, deterministic Genesis ID, header/body consistency, the founder coinbase commitment and its real Ironwood proof; synthetic proof fixtures are rejected.
- Persistent Ed25519 libp2p peer identity stored as protobuf in the data directory.
- Atomic first-write installation, owner-only permissions on Unix, corruption/symlink refusal, and stable PeerId across restarts.
- Authenticated TCP/Noise/Yamux and QUIC transports from the existing `horen-network` crate.
- Long-running Tokio Swarm event loop, listener lifecycle, bootstrap dialing, Identify address insertion into Kademlia, and network-scoped Gossipsub subscriptions.
- Network-scoped Identify and Kademlia protocol names derived from the configured 128-bit network ID, preventing accidental cross-network DHT participation.
- Bounded frame decoding of gossip announcements; received messages are logged as untrusted and are not treated as validated chain data.
- Network-scoped libp2p request/response substreams whose protocol name includes both network ID and genesis hash, using a length-bounded HOREN frame codec and a 16-stream concurrency cap.
- Persistent `chain.redb` database opened by the node; startup refuses a non-empty local chain whose canonical genesis differs from the configured genesis hash.
- Bounded headers-first synchronization: validate candidate headers with branch-derived RandomX keys, request matching block bodies, run full block/Orchard coinbase proof/state-root/issuance validation, persist validated blocks and activate strictly greater-work branches.
- Offline `--verify-chain` command rechecks the canonical chain, Genesis state, RandomX, difficulty, shielded proofs, branch state and cumulative work.
- Explicit rejection of malformed, unsupported, unknown, and non-canonical block requests.
- Ctrl-C shutdown.

## Build and local two-node testnet

From the repository root, run:

```sh
bash scripts/run-local-testnet.sh ./horen-local-testnet.toml
```

The script builds `horen-node`, creates a disposable network if the configs do not exist, starts two independent loopback nodes, waits for node 2 to synchronize both RandomX blocks, including the shielded transfer, stops both nodes, and runs full `--verify-chain` validation on node 2.

To generate the two configs and databases without starting the processes:

```sh
cargo run --manifest-path rust/Cargo.toml -p horen-node -- \
  --create-local-testnet --config ./horen-local-testnet.toml
```

The generator creates a real Orchard founder coinbase proof, a local-only founder key, and two real RandomX-mined blocks; height two contains a shielded transfer. The founder key is stored under node 1's data directory with Unix mode 0600. It is disposable testnet material; never reuse it for a public network or real funds.

For an already initialized node database, full offline verification is available with:

```sh
cargo run --manifest-path rust/Cargo.toml -p horen-node -- \
  --config ./horen-local-testnet-node2.toml --verify-chain
```

The JSON Genesis vector in `docs/consensus/vectors/v0.1/genesis-v2.json` contains a deliberately synthetic proof and is not accepted by the node.

## Security and implementation boundary

The identity file contains a private node key. Protect and back up the data directory; do not commit it, upload it, or share it. The key is not encrypted at rest; filesystem permissions are the protection in this stage.

The runtime now validates and stores downloaded canonical blocks and can activate a higher-work branch. The local script exercises two block transfers, including one shielded transaction and then reopens node 2's database for full verification, but it has not been executed in this environment because cargo/rustc are unavailable. Do not claim a successful build, proof test or multi-process sync until it has been run on a supported Rust toolchain. Peer scoring, explicit request retries/timeouts, mempool, RPC, a complete wallet, long-term witness management and public-network operations remain incomplete. Gossipsub remains an untrusted announcement/relay channel only. No public testnet or production-readiness claim follows from this executable alone.
