# HOREN experimental consensus profile v0.1

**Status: implementation candidate for private test-network engineering only. Not frozen for a public testnet or mainnet.**

This profile records the first executable single-algorithm PoW parameters. It is separate from the legacy Bitcoin-derived C++ chain rules.

## Proof of Work

- Algorithm: upstream RandomX, wrapped by `tari-project/randomx-rs`.
- Verification mode: RandomX light mode, using a cache and default flags.
- Mining mode: not yet implemented. A miner must use the upstream full dataset where appropriate and must not change consensus hashing semantics.
- PoW input: exact canonical HOREN v1 block-header bytes, including the nonce.
- Digest: 256-bit RandomX output, interpreted as an unsigned big-endian integer for target comparison.
- Acceptance: `digest <= target`.
- RandomX key: deterministic ancestor block hash, never miner-selected.
- Epoch length: 2,048 blocks.
- Key activation delay: 64 blocks after the key-block boundary.
- Bootstrap: heights 0–63 use a network-specific 32-byte genesis bootstrap key. This avoids a circular genesis definition. Starting at height 64, the key is the hash of block 0; at height 2,112 it changes to the hash of block 2,048.
- Reorganization: key lookup is relative to the candidate branch, not the local active tip.

The delayed key schedule follows upstream RandomX guidance. It does not guarantee ASIC resistance.

## Difficulty adjustment

The first HOREN candidate adapts the single-algorithm Linear Weighted Moving Average (LWMA) documented by Tari:

- Target block interval (T = 120) seconds.
- Window (N = 60) accepted blocks (61 samples provide 60 intervals).
- Solve-time clamp: ([1, 6T]), i.e. 1–720 seconds.
- Median-time-past window: 11 blocks.
- Future-time limit: (T cdot N / 20 = 360) seconds.
- Weighted solve time: (sum_{i=1}^{N} operatorname{clamp}(t_i-t_{i-1},1,6T)cdot i).
- Weighted target time: ((N(N+1)/2)cdot T).
- Average difficulty: arithmetic mean of ((2^{256}-1)/target_i) for the latest N blocks.
- Next difficulty: average difficulty multiplied by weighted target time and divided by weighted solve time.
- Next target: (lfloor(2^{256}-1)/nextDifficultyfloor), clamped to a non-zero 256-bit value.

All calculations use integer arithmetic with 512-bit intermediates. The implementation rejects incomplete history and zero historical targets. Startup difficulty, retarget activation height, timestamp source, and genesis target still need explicit network-parameter definitions before node integration.

## Chain work and fork choice

Per-block work is:

[
work(target)=leftlfloorrac{2^{256}}{target+1}ightfloor
]

Cumulative work is the checked sum of per-block work. The candidate branch replaces the active branch only when its cumulative work is strictly greater. Equal-work ties do not force a reorganization; the node may retain its current tip until a strictly stronger valid branch arrives.

A production chain manager must validate the full candidate branch and restore branch-specific state before activation. This crate currently provides arithmetic and comparison primitives, not that manager.

## Block and transaction validation still required

This header/PoW/difficulty layer is not a complete block validator. HOREN still needs production proof verification, value conservation, authenticated note-tree roots, coinbase maturity, mempool separation, and a running chain manager. The monetary validator prototype now checks the coinbase proof interface against subsidy plus fees and stores branch-local issuance in the state commitment, but it is not production cryptography.

## Genesis descriptor prototype

`horen-consensus::GenesisDescriptor` now has a canonical versioned encoding and a domain-separated descriptor commitment. It binds the network ID, timestamp, initial target, RandomX bootstrap key, monetary parameters, and optional shielded founder commitment plus vesting schedule. The validation crate can derive the initial state from this descriptor, including the founder issuance and shielded output commitment. This is not yet a complete genesis block builder: block header/body construction, initial chain-work metadata, reproducible network configuration, and independent genesis ceremony remain outstanding.

## Test-network gate

These parameters must be simulated under hash-rate shocks, timestamp manipulation, low-hash-rate bootstrap, reorgs, delayed key activation, and sustained miner concentration. They are not approved for mainnet. Genesis, supply and reward parameters are intentionally not invented here.


## Experimental block-body validation extension (not frozen consensus)

The Rust `horen-validation` crate now defines a bounded canonical block body (v2), with a little-endian version, optional length-prefixed shielded coinbase envelope, transaction count, and length-prefixed canonical shielded transaction encodings. The transaction inclusion root uses BLAKE3 with explicit `HOREN_TX_LEAF_V1`, `HOREN_TX_NODE_V1`, and `HOREN_TX_EMPTY_V1` domains. The prototype state commitment uses BLAKE3 with `HOREN_STATE_COMMITMENT_V2` over sorted nullifiers, output commitments, accumulated fees, and branch-local cumulative issuance. A coinbase leaf uses `HOREN_COINBASE_LEAF_V1` and is included before regular transaction leaves.

The pre-issuance validator checks transaction bodies and rejects any coinbase. The separate monetary validator requires a coinbase, checks its network and height, applies transactions sequentially, computes the exact branch-specific subsidy from the parent's cumulative issuance, adds block fees, invokes the coinbase proof-verifier boundary, records issuance and coinbase output commitments, checks the resulting state commitment, header context, and supplied RandomX PoW engine. It evaluates against a cloned parent state and returns the resulting state only after all checks pass.

This is a test-profile engineering boundary, not final economic or cryptographic consensus. The current transaction envelope has no real shielded proof system, the proof verifier is an interface, and the modeled state commitment is not a production authenticated note tree or value-conservation proof. Coinbase and subsidy integration is experimental and parameterized; it is not yet production-ready. No final network parameters or reproducible genesis allocation are selected, the coinbase proof verifier is only an interface, coinbase maturity is absent, and founder vesting is not cryptographically enforced. Mainnet parameters remain unselected. The genesis descriptor is a parameter container and deterministic commitment, not approval of any particular numeric values or a complete genesis block.
