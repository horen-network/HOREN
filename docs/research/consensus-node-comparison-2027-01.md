# Consensus and node implementation comparison — 2027-01

Research snapshot used to shape HOREN's consensus module boundaries. These projects are references for engineering mechanisms, not protocol templates to copy.

## RandomX

Upstream: https://github.com/tevador/RandomX

- BSD-3-Clause licensed C++ implementation with a C API.
- Random code execution plus memory-hard techniques; outputs a 256-bit digest.
- Fast mode is documented at approximately 2080 MiB shared memory; light mode at approximately 256 MiB with materially lower throughput.
- Upstream recommends a blockchain-derived, non-miner-selectable key and documents a delayed key rotation schedule.
- Multiple independent audits were performed in 2019; that is not a substitute for reviewing the exact revision HOREN pins or for auditing HOREN's integration.

HOREN consequence: isolate RandomX behind a small adapter crate/FFI boundary; do not let RandomX define HOREN's block format, seed schedule, difficulty algorithm, fork choice or network parameters. Benchmark light verification and memory-pressure behaviour before selecting node defaults.

## Zebra

Upstream: https://github.com/ZcashFoundation/zebra

- Independent Rust full-node implementation with separate structural, semantic and contextual validation stages.
- Maintains finalized state separately from recent competing branches and can switch to a branch with more accumulated work.
- Modular crates separate chain types, consensus, networking, state and RPC.
- Dual MIT/Apache-2.0 licensing at repository level, with crate-level exceptions.

HOREN consequence: preserve explicit validation stages and isolate branch state from block parsing. A simple parent-hash check is not chain selection; branch work, reorg handling and state rollback need their own tested subsystem.

## Tari

Upstream: https://github.com/tari-project/tari
RFCs: https://rfc.tari.com/base_layer

- Rust implementation documents its base-layer node, consensus, P2P, mining and wallet components separately.
- RFC library distinguishes implemented, accepted, proposed and deprecated protocol documents.
- P2P design documents end-to-end encryption and DHT mechanisms separately from block consensus.
- Tari uses a multi-algorithm PoW design; HOREN should not inherit that complexity without a demonstrated security or decentralization need.

HOREN consequence: maintain a status distinction between normative, experimental and proposed protocol decisions; keep P2P transport separate from consensus validity.

## Decisions applied to HOREN

1. Introduce a small Rust consensus crate with no unsafe code and no external dependencies yet.
2. Make the block header encoding explicit and strictly decoded.
3. Keep difficulty calculation, chain-work, fork choice, persistent state and RandomX integration outside the header codec.
4. Do not select block interval, epoch, retarget, reward or genesis values until comparative analysis and simulation are complete.
5. Require deterministic test vectors and at least two independent node implementations before any public testnet.

## Sources

- RandomX upstream README and license: https://github.com/tevador/RandomX
- Zebra Book, validation and chain-state overview: https://zebra.zfnd.org/next/
- Tari base-layer RFC index: https://rfc.tari.com/base_layer
