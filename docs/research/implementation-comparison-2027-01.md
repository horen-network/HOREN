# Protocol implementation research notes — 2027-01-01

Research snapshot for architectural comparison only. These notes do not approve code reuse, cryptographic adoption, or a consensus choice. Re-check upstream specifications and security advisories before any implementation decision.

## Bitcoin Core

Bitcoin Core's developer documentation describes full nodes independently validating blocks and transactions against consensus rules. Its P2P guide explicitly notes that consensus rules do not define networking behaviour. This supports a strict separation between consensus validation and relay/transport policy.

**HOREN implication:** reuse of node infrastructure does not automatically give HOREN an independent protocol. HOREN must replace or explicitly parameterize network identity, genesis, consensus, issuance, transaction rules, and wallet assumptions. Source-level changes alone do not establish a new protocol.

Sources: https://developer.bitcoin.org/devguide/block_chain.html ; https://developer.bitcoin.org/devguide/p2p_network.html

## Monero

The Monero technical specification separates sender privacy (ring signatures), recipient privacy (stealth addresses), amount privacy (RingCT), and IP/propagation privacy (Dandelion++ with explicit limitations). Its documentation notes that remote-node wallet use does not provide IP protection by default and that Tor/I2P wrapping is a separate consideration.

**HOREN implication:** "private transactions" is not a single checkbox. The threat model must separately cover sender ambiguity, recipient unlinkability, amount hiding, wallet scanning, remote-node trust, IP leakage, timing, and traffic analysis. A transaction proof system does not by itself solve network metadata leakage.

Source: https://docs.getmonero.org/technical-specs/

## Zcash / Orchard / Halo 2

The Zcash protocol specification defines proof encodings and verifier checks, while ZIP-257 documents a concrete Orchard circuit soundness correction and a corresponding verifying-key change and canonical proof-length rule for NU6.2. This is a practical example that proof-system implementation and consensus rules must evolve together under carefully specified activation.

**HOREN implication:** copying a proof verifier without the exact protocol version, circuit, verification key provenance, canonical encoding checks, and upgrade boundary is unsafe. A cryptographic primitive's reputation is not a substitute for reviewing the exact circuit and deployed rules.

Sources: https://zips.z.cash/protocol/protocol.pdf ; https://zips.z.cash/zip-0257

## Elements

Elements documents Confidential Transactions and asset issuance as consensus-integrated features. Its documentation explains that value commitments are checked for balance and that asset issuance/reissuance has explicit consensus semantics. It also documents that blinding precision and amount bounds can create information leakage when configured inconsistently.

**HOREN implication:** confidential value commitments require explicit range/balance constraints and carefully matched numeric limits. Asset issuance machinery is not a drop-in answer to HOREN's single-native-coin monetary policy or PRP; it adds a different asset authority model and consensus surface.

Sources: https://elementsproject.org/features/confidential-transactions ; https://elementsproject.org/elements/asset-issuance/

## Cross-project conclusions

1. Transaction privacy, network privacy, wallet scanning, and operational privacy must be reviewed as separate layers.
2. Cryptographic verifier code is inseparable from its encodings, parameters, circuit/version, and activation rules.
3. Consensus validity and P2P/mempool policy need distinct interfaces and test suites.
4. "Built on Bitcoin" is not a protocol decision; it is a codebase lineage statement.
5. No source from these projects is approved for import by this research note. Record immutable revisions, file paths, license compatibility, modifications, and independent review before reuse.

## Limitations

This is a focused desk-research snapshot, not a full code audit, formal cryptographic review, economic analysis, or legal opinion. It does not establish that HOREN can safely combine any of these systems.
