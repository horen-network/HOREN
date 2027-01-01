# HOREN P2P wire framing v1 (experimental)

**Status: implemented codec prototype; not a deployed or authenticated P2P network protocol.**

## Scope and trust boundary

The Rust crate horen-network implements a deterministic frame envelope, canonical application-payload codecs, a Version/Verack handshake state machine, and a libp2p Swarm builder. The Swarm builder configures encrypted authenticated TCP/QUIC transports and peer behaviours, but no listener or long-running service is started automatically. The repository does not yet provide an operational node runtime, peer scoring, durable peer discovery, block/transaction request scheduling, or chain synchronization. Never expose an application codec without the full validation and resource-control pipeline.

## Frame format

All integer fields are little-endian. A frame is exactly one 32-byte fixed header followed by the declared payload:

| Offset | Bytes | Field |
|---:|---:|---|
| 0 | 4 | Network magic, selected per network |
| 4 | 2 | Exact protocol version |
| 6 | 16 | Network ID |
| 22 | 2 | Message kind |
| 24 | 4 | Payload length |
| 28 | 4 | BLAKE3 checksum prefix |
| 32 | variable | Payload |

Checksum: first four bytes of BLAKE3("HOREN_P2P_FRAME_V1" || magic || version || network_id || kind || payload_length || payload). The checksum detects accidental corruption; it is not authentication or a MAC. Authentication and confidentiality belong to the transport layer.

Unknown message kinds, wrong network magic/ID, wrong protocol version, invalid message-specific lengths, oversized frames, truncated frames, trailing bytes, and checksum mismatch fail closed. The codec caps a block message at a 170-byte header plus 4 MiB body. Header batches, inventory batches, locators, transactions, and reject reasons have explicit maximums in code.

## Initial message identifiers

| ID | Message | Purpose |
|---:|---|---|
| 1 | Version | Protocol, network, genesis, nonce, services, start height |
| 2 | Verack | Acknowledge the version exchange |
| 3 / 4 | Ping / Pong | Liveness nonce |
| 5 / 6 | GetHeaders / Headers | Header synchronization |
| 7 / 8 | GetBlock / Block | Block retrieval |
| 9 / 10 | Inventory / GetData | Object announcement and retrieval |
| 11 | Transaction | Transaction relay |
| 12 | Reject | Bounded protocol rejection reason |

The Rust crate now includes canonical codecs for GetHeaders, Headers, GetBlock, Block, Inventory/GetData entries, Transaction, Ping/Pong, and Reject payloads. Every decoder is bounded and rejects malformed or trailing data. These are serialization codecs only: there is still no complete request scheduler, response correlation, chain-sync state machine, or validator-to-network node service. A release must add protocol vectors and multi-peer integration tests before advertising support.

## Version handshake

The 74-byte Version payload contains protocol version, network ID, genesis hash, connection nonce, service flags, and claimed start height. The state machine accepts Version only once, checks exact protocol/network/genesis equality, rejects zero or self-connection nonces, and permits Verack only after a valid Version.

The claimed start height is peer-provided metadata, not proof of chain validity. A node must not trust it for consensus or select a chain from it.

The transport foundation in the Rust crate composes TCP with Noise and Yamux and also enables QUIC. Gossipsub uses signed messages in strict validation mode. Identify and Ping provide peer metadata and liveness; Kademlia currently uses an in-memory peer store. Network topics are namespaced by the complete network ID.

The handshake assumes the transport already authenticated the remote peer. A Version message is not identity proof. The current state machine also does not implement timeouts, duplicate-peer resolution, or multi-peer nonce tracking.

## Transport decision

Transport foundation now uses rust-libp2p 0.57.1 (MIT, Rust 1.88 minimum) with TCP + Noise + Yamux and QUIC, signed Gossipsub, Identify, Ping, and Kademlia memory-store discovery. HOREN application topics are namespaced by the full network ID. This is a transport/peer-behaviour foundation only: the repository does not yet run a long-lived swarm task, persist peer records, apply peer scoring/connection limits, or implement request/response block and header synchronization. Keep HOREN's application message identifiers and validation independent from the transport library. Pin exact crate versions and commit Cargo.lock before building distributable nodes.

Do not hand-roll encryption, peer identity, NAT traversal, or multiplexing. Do not use unauthenticated gossipsub as a substitute for block validation. Peer-received objects remain untrusted until the full HOREN validator accepts them.

## Public-network gates

Before public testnet: complete all payload codecs, transport integration, handshake timeouts, inbound/outbound limits, peer scoring, address diversity, eclipse/Sybil mitigations, sync scheduling, reorg-safe sync, mempool separation, anti-amplification rules, fuzzing, multi-node partition/restart tests, and network metadata threat review. Public testnet also remains blocked on genesis and consensus parameters.
