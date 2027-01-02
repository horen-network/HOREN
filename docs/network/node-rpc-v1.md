# HOREN node RPC v1

Before starting P2P, the node streams a storage-integrity audit over every block, delta and undo record, checks canonical ancestry/metadata, replays canonical state deltas and compares the result with the materialized state table. An inconsistent database causes startup to fail closed; this detects corruption but does not automatically repair it.\n\nThe node starts an HTTP API on `127.0.0.1:30332` by default.

Environment:
- `HOREN_RPC_BIND`: optional socket address override.
- `HOREN_RPC_TOKEN`: bearer token. Mandatory for any non-loopback bind.
  Never place it in source control or node TOML.

A remote bind without a non-empty token fails closed. Requests are bounded to
2 MiB; raw transaction hex is bounded separately. RPC commands are delivered
to the node event loop over a bounded channel so the HTTP handler cannot bypass
consensus/mempool validation.

## Endpoints

### GET /v1/status

Returns network ID, Genesis hash, canonical height/tip and current mempool
entry/byte counts.

### GET /v1/mempool

Returns a bounded snapshot of transaction IDs and aggregate pool usage.

### POST /v1/transactions

JSON body:

```json
{"raw_transaction_hex":"<canonical HOREN transaction bytes in hex>"}
```

The node decodes the canonical envelope, checks the active network, expiry,
branch Orchard anchor, already-spent nullifiers, duplicate pool conflicts,
real Ironwood proof, fee floor and pool resource limits. Successful admission
returns HTTP 202 and the transaction ID. Accepted transactions are published
on the transaction gossip topic.

No RPC method accepts or returns mnemonics, spending keys or viewing keys.

## P2P admission hardening in this implementation

- Gossipsub manual validation is enabled. Only canonical transaction frames on
  the transaction topic are accepted; malformed, wrong-network and unsupported
  topic messages are rejected.
- Gossipsub peer scoring is enabled with default topic scoring and a conservative
  IP-colocation threshold of four peers.
- Kademlia routing-table insertion is manual; a peer address is added only
  after an authenticated connection is established.
- Bootstrap peers are retried with exponential backoff capped at five minutes.
- The mempool is bounded and checks spent-nullifier conflicts against the
  current canonical branch. It is revalidated after canonical tip activation.

## Known limitations

- Mempool state is currently in memory and is lost on restart.
- No transaction lookup/history endpoint yet.
- No per-token or per-IP RPC rate limiter; non-loopback use should remain behind
  a trusted network boundary even with bearer authentication.
- Netgroup filtering and IP-colocation scoring do not prove ASN/hosting-provider
  diversity and are not a complete Eclipse defence.
- Block gossip is not admitted by this runtime; block sync still uses the
  validated request/response path.
- Peer partition, packet-loss, restart and DB-corruption fault-injection suites
  have not been run.
- Two local testnet nodes receive separate RPC ports (30337 and 30338) from
  `scripts/run-local-testnet.sh`.
