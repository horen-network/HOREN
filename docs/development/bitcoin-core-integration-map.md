# Bitcoin Core integration map

This is an initial source-navigation map based on the imported Bitcoin Core tree. It identifies likely seams; it does not authorize edits or imply HOREN support exists.

| Upstream area | Representative paths | HOREN relevance | Required caution |
|---|---|---|---|
| Chain parameters | `src/chainparams.cpp`, `src/kernel/chainparams.h` | Network identity, genesis, seeds, address prefixes | Replace Bitcoin constants only after protocol freeze |
| Consensus parameters | `src/consensus/params.h`, `src/pow.cpp` | Difficulty, activation, subsidy/consensus configuration | Do not inherit PoW or activation defaults accidentally |
| Block/transaction validation | `src/validation.cpp`, `src/consensus/tx_check.cpp`, `src/consensus/tx_verify.cpp` | Deterministic state-transition checks | Privacy proofs and custom authorization require explicit consensus hooks |
| Transaction primitives | `src/primitives/transaction.h`, `src/primitives/transaction.cpp` | Transaction wire format and data model | A private transaction format is a protocol-level redesign |
| Script and signatures | `src/script/` | Existing authorization engine | Do not assume script semantics can implement the desired recovery model |
| Wallet | `src/wallet/` | Key storage, construction, policy UX | Wallet-only restrictions are bypassable with another client |
| P2P | `src/net.cpp`, `src/net_processing.cpp`, `src/protocol.h` | Network identity, propagation, DoS protection | Privacy leakage can occur before block inclusion |
| Functional tests | `test/functional/` | Node-level regression and network tests | Add cross-network and upgrade boundary coverage |

## Safe integration sequence

1. Preserve an untouched upstream baseline and record upstream commit provenance.
2. Write HOREN normative rules and test vectors before changing consensus code.
3. Introduce isolated HOREN-specific modules behind explicit interfaces.
4. Keep upstream behaviour and HOREN behaviour distinguishable in tests.
5. Avoid broad search/replace of Bitcoin constants.
6. Require differential tests and independent review for every consensus change.

The current repository remains Bitcoin Core-derived infrastructure. No HOREN-specific consensus implementation is claimed by this map.
