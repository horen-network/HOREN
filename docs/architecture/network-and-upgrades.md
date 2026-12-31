# Network identity, P2P, and upgrades

## Network identity

Each HOREN network must have independently generated and tested:
- genesis block and genesis hash;
- message-start bytes and default port;
- data-directory and cookie/RPC identity;
- address and extended-key prefixes / human-readable parts;
- DNS/fixed seeds and peer discovery policy;
- chain-specific consensus and activation parameters.

Do not copy Bitcoin values or reuse the same values across HOREN networks by convenience. Cross-network transaction replay and accidental peer connection must be tested.

## P2P security

Specify protocol version negotiation, peer scoring, inbound/outbound diversity, eclipse resistance, address gossip, DoS resource limits, encrypted transport, peer authentication assumptions, and privacy leakage from transaction propagation. Tor/I2P support is a separate network-layer design; it does not follow automatically from private transaction proofs.

## Upgrade process

Every consensus upgrade needs:
1. normative specification and unique version identifier;
2. activation condition and exact boundary semantics;
3. old/new node compatibility analysis;
4. test vectors immediately before, at, and after activation;
5. reorg, delayed activation, minority-upgrade, and rollback simulations;
6. independent review and release communication plan.

No operator, foundation, or API can unilaterally change consensus. Emergency procedures must not create an undocumented privileged consensus authority.
