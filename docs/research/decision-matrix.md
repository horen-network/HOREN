# Research comparison matrix

The following is a first-pass map of mechanisms to investigate. It deliberately does not rank or select a winner.

| Project | Relevant mechanisms to study | What HOREN must independently establish |
|---|---|---|
| Bitcoin Core | UTXO validation, P2P, chainstate, mempool, test framework | Whether UTXO is the right state model; all Bitcoin consensus assumptions to remove |
| Monero | Stealth addresses, ring signatures, confidential amounts, Dandelion++ | Current cryptographic assumptions, anonymity-set limits, fee/verification costs, metadata leakage, compatibility with policy state |
| Zcash Orchard / Halo 2 | Shielded notes/actions, nullifiers, commitments, proof system | Circuit soundness, exact audited versions, proving costs, trusted setup assumptions, integration and upgrade risks |
| Elements | Confidential Transactions, asset commitments, range proofs | Whether hiding amount/type meets HOREN's sender/recipient requirements; federation/sidechain features are not equivalent to permissionless consensus |
| drand | Threshold randomness beacon | Threshold assumptions, operator diversity, withholding/equivocation, liveness, timing and manipulation risk |

## Research protocol

For every mechanism capture: immutable source/spec revision; license; security assumptions; audit scope; CVEs/advisories; known attacks; benchmark hardware; transaction/proof sizes; verifier CPU/memory; mobile proving cost; network metadata; integration changes; migration path; and reviewer.

Do not combine components merely because they are individually mature. Composition can invalidate assumptions or create new metadata and consensus risks.
