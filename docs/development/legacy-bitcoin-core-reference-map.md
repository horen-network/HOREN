# Legacy Bitcoin Core source reference map

This is a source-navigation map for auditing and isolating the imported Bitcoin Core-derived C++ tree. It is not an integration plan for the independent Rust HOREN node and does not authorize consensus changes or imply HOREN support exists. The Rust implementation is the intended independent protocol node; the legacy tree is retained only as a clearly attributed research/reference area unless a future reviewed decision explicitly reuses a component.

| Upstream area | Representative paths | Legacy reference relevance | Required caution |
|---|---|---|---|
| Chain parameters | `src/chainparams.cpp`, `src/kernel/chainparams.h` | Network identity, genesis, seeds, address prefixes | Replace Bitcoin constants only after protocol freeze |
| Consensus parameters | `src/consensus/params.h`, `src/pow.cpp` | Difficulty, activation, subsidy/consensus configuration | Do not inherit PoW or activation defaults accidentally |
| Block/transaction validation | `src/validation.cpp`, `src/consensus/tx_check.cpp`, `src/consensus/tx_verify.cpp` | Deterministic state-transition checks | Privacy proofs and custom authorization require explicit consensus hooks |
| Transaction primitives | `src/primitives/transaction.h`, `src/primitives/transaction.cpp` | Transaction wire format and data model | A private transaction format is a protocol-level redesign |
| Script and signatures | `src/script/` | Existing authorization engine | Do not assume script semantics can implement the desired recovery model |
| Wallet | `src/wallet/` | Key storage, construction, policy UX | Wallet-only restrictions are bypassable with another client |
| P2P | `src/net.cpp`, `src/net_processing.cpp`, `src/protocol.h` | Network identity, propagation, DoS protection | Privacy leakage can occur before block inclusion |
| Functional tests | `test/functional/` | Node-level regression and network tests | Add cross-network and upgrade boundary coverage |

## Safe legacy-tree handling sequence

1. Preserve an untouched upstream baseline and record upstream commit provenance.
2. Write HOREN normative rules and test vectors before changing consensus code.
3. Keep new HOREN protocol implementation in the independent Rust workspace; do not wire legacy Bitcoin consensus into the Rust node.
4. Keep upstream behaviour and HOREN behaviour distinguishable in tests.
5. Avoid broad search/replace of Bitcoin constants.
6. Require differential tests and independent review for every consensus change.

The repository still contains a Bitcoin Core-derived C++ tree, but that tree is not the normative HOREN node. The independent Rust workspace must define and validate HOREN's own protocol. No HOREN-specific consensus implementation is claimed by this map.
