# Shielded transaction design comparison — 2027-01

This comparison informs HOREN's research direction. It is not approval to copy cryptographic code or to claim equivalent privacy.

## Zcash Orchard

References: https://zips.z.cash/zip-0224 and https://zips.z.cash/protocol/protocol.pdf

- Note commitments, nullifiers, encrypted note data, authorization signatures and zero-knowledge proofs form one integrated protocol.
- Nullifiers are public spent markers; the proof ties each nullifier to a previously committed note without exposing the note's identity.
- Orchard uses the Pallas/Vesta curve cycle, Sinsemilla commitments, Poseidon-based nullifier derivation and RedPallas signatures.
- Its note encryption and viewing-key model are part of the protocol, not optional wallet metadata.

HOREN implication: the current envelope is structurally incomplete. It carries commitments and nullifiers but no encrypted note payload, ephemeral key, anchor, authorization signature, or specified proof. A wallet cannot safely scan and recover received notes from this envelope as it stands.

## Monero

Reference: https://web.getmonero.org/resources/moneropedia/bulletproofs.html

- Ring Confidential Transactions combine sender ambiguity, amount commitments, range proofs and spend authorization.
- Monero's documentation highlights the transaction-size cost of earlier range-proof designs and the efficiency motivation for Bulletproofs.
- Its privacy model differs from a shielded note tree; components cannot be transplanted independently without changing assumptions and metadata leakage.

HOREN implication: compare sender-set privacy, output unlinkability, amount hiding, proof sizes, verification cost and transaction graph leakage as separate dimensions.

## Elements Confidential Transactions

References: https://elementsproject.org/features/confidential-transactions and https://elementsproject.org/elements/confidential-transactions/investigation.html

- Pedersen commitments hide amounts while preserving verifiable value conservation.
- Range proofs establish that committed amounts lie within allowed ranges.
- Blinding/view keys support selective disclosure, but the documented feature does not by itself hide the complete transaction graph or network origin.

HOREN implication: amount confidentiality alone is insufficient for the stated Privacy-by-Default goal. A design must specify sender, recipient, graph, wallet-scanning and network-layer privacy separately.

## Interim engineering decision

1. Keep the shielded-note state model as the current prototype direction, but do not freeze a proof system or curve yet.
2. Treat encrypted note payloads, viewing keys, spend authorization, commitment-tree anchors and nullifier derivation as mandatory missing protocol components.
3. The transaction envelope must not be advertised as private or wallet-usable until these fields and their cryptographic relations are specified and tested.
4. Preserve strict parsing bounds before expensive cryptography. The current envelope cap is 69,682 bytes and remains provisional.
5. Require a threat model, security review, test vectors and wallet interoperability tests before selecting a construction.

## Source projects reviewed

- Zcash Orchard: https://github.com/zcash/orchard
- Monero: https://github.com/monero-project/monero
- Elements: https://github.com/ElementsProject/elements
