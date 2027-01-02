# horen-mempool

Bounded local transaction admission for HOREN.

The crate deliberately separates consensus block validation from relay policy.
It performs canonical envelope structure checks, network and expiry checks,
minimum fee policy, nullifier conflict reservation, per-peer quotas, aggregate
pool bounds and shielded proof verification against the current Orchard anchor.
Mutation is delayed until all checks pass. After a chain reorganization, callers
can revalidate the entire pool against the new canonical anchor.

This is an in-memory admission core. It does not yet expose node RPC endpoints,
persist the pool across restarts, relay inventory/getdata messages, implement
rate limiting by IP/netgroup, or replace the node runtime's gossip handling.
Do not expose it to untrusted peers until integrated with authenticated peer
identity, request throttling, bounded framing and the real Ironwood verifier.

The structure/queue approach is informed by Bitcoin Core's separation of
consensus validation from mempool policy (MIT) and Zebra's staged validation
and peer-set architecture (MIT OR Apache-2.0). No upstream source was copied.
