# horen-consensus

Experimental HOREN block-header, difficulty, chain-work, and monetary-arithmetic primitives.

Implemented:
- fixed-width 170-byte v1 header;
- strict exact-length decoding and version rejection;
- explicit unsigned big-endian target comparison;
- contextual checks for network, height, parent, target, and timestamp bounds;
- a narrow proof-of-work trait used by the separate RandomX adapter;
- experimental LWMA difficulty arithmetic and cumulative chain-work calculations;
- parameterized hard-cap mining subsidy arithmetic with integer halving and cap clamping;
- parameterized height-based founder vesting arithmetic using wide integer intermediates.

Not implemented or not integrated:
- a running node service, block template builder, or miner;
- final network monetary constants, reproducible genesis, or founder recipient commitment;
- coinbase transaction encoding and block-level reward validation;
- branch-persisted issuance accounting and reorganization integration;
- consensus proof enforcement for shielded founder vesting;
- a frozen public-testnet or mainnet consensus profile.

The header tests use deterministic proof-of-work mocks. They are test fixtures, not mining or cryptographic proof verification, and must never be wired into a node.
