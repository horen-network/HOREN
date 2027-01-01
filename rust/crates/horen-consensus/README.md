# horen-consensus

Experimental HOREN block-header codec and contextual-validation boundary.

Implemented:
- fixed-width 170-byte v1 header;
- strict exact-length decoding and version rejection;
- explicit unsigned big-endian target comparison;
- contextual checks for network, height, parent, target, and timestamp bounds;
- a narrow proof-of-work trait for future RandomX integration.

Not implemented:
- RandomX engine or pinned upstream revision;
- RandomX seed/key schedule;
- difficulty adjustment or chain-work calculation;
- fork choice, reorganization, orphan handling, or persistent chain state;
- genesis block, network parameters, mining policy, or block rewards.

The test proof implementation is a deterministic mock. It is not mining or cryptographic proof verification and must never be wired into a node.
