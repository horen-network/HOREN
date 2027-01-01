# Node-engine integration map

This is an initial source-navigation map for the imported node-engine foundation. It identifies likely integration seams; it does not authorize edits or imply that HOREN protocol support exists.

| Area | Representative paths | HOREN relevance | Required caution |
|---|---|---|---|
| Chain parameters | `src/chainparams.cpp`, `src/kernel/chainparams.h` | Network identity, genesis, seeds, address prefixes | Define HOREN values only after protocol decisions are frozen |
| Consensus parameters | `src/consensus/params.h`, `src/pow.cpp` | Difficulty, activation, subsidy/consensus configuration | Do not inherit consensus or activation defaults accidentally |
| Block/transaction validation | `src/validation.cpp`, `src/consensus/tx_check.cpp`, `src/consensus/tx_verify.cpp` | Deterministic state-transition checks | Privacy proofs and custom authorization require explicit consensus hooks |
| Transaction primitives | `src/primitives/transaction.h`, `src/primitives/transaction.cpp` | Transaction wire format and data model | A private transaction format is a protocol-level redesign |
| Script and signatures | `src/script/` | Existing authorization engine | Do not assume existing script semantics implement the desired recovery model |
| Wallet | `src/wallet/` | Key storage, construction, policy UX | Wallet-only restrictions are bypassable with another client |
| P2P | `src/net.cpp`, `src/net_processing.cpp`, `src/protocol.h` | Network identity, propagation, DoS protection | Privacy leakage can occur before block inclusion |
| Functional tests | `test/functional/` | Node-level regression and network tests | Add cross-network and upgrade-boundary coverage |

## Safe integration sequence

1. Preserve an untouched upstream baseline and record immutable source provenance.
2. Write HOREN normative rules and test vectors before changing consensus code.
3. Introduce isolated HOREN-specific modules behind explicit interfaces.
4. Keep inherited behaviour and HOREN behaviour distinguishable in tests.
5. Avoid broad search/replace of inherited protocol constants.
6. Require differential tests and independent review for every consensus change.

The current repository remains an imported node-engine foundation. No HOREN-specific consensus implementation is claimed by this map. Source provenance and required third-party notices are documented separately in [UPSTREAM.md](../../UPSTREAM.md).
