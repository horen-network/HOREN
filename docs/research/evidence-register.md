# HOREN research evidence register

**Status:** initial evidence index, not a source approval list. URLs are reading references; future design decisions must pin exact immutable revisions and audit materials.

## 1. Node validation and transaction model

### Bitcoin developer guide — block validation and transaction structure
- https://developer.bitcoin.org/devguide/block_chain.html
- https://developer.bitcoin.org/devguide/transactions.html
- https://developer.bitcoin.org/devguide/p2p_network.html

**Observed design lessons:** full nodes independently validate accepted blocks; UTXO transactions reference prior outputs; consensus validity and networking behaviour are distinct. Educational developer documentation is not a substitute for normative consensus code/specification.

**HOREN use:** architecture comparison and node-engine audit only. This does not select UTXO or authorize inherited consensus rules.

## 2. Transaction privacy

### Monero technical specification and privacy documentation
- https://docs.getmonero.org/technical-specs/
- https://web.getmonero.org/resources/moneropedia/bulletproofs.html

**Observed design lessons:** sender ambiguity, recipient privacy, amount confidentiality, and network-layer privacy are separate mechanisms and threat surfaces. Range proofs and confidential amounts carry verification and transaction-size costs.

**HOREN use:** requirements decomposition and candidate research only. No Monero cryptographic code is approved for reuse by this register.

### Zcash Ironwood V3 / Orchard Rust implementation
- https://github.com/zcash/orchard/tree/0.17.0 (tag commit 5fa324e3bd31ca7c6b63edc3f6f9574af589b9b8)
- https://github.com/zcash/halo2/tree/halo2_gadgets-0.6.0 (tag commit 31bae80e65763594e455101911f3fc3f7da4ed21)
- https://zcash.github.io/ironwood/design.html
- https://zcash.github.io/ironwood/formal-verification.html
- https://zips.z.cash/zip-0229
- https://github.com/zcash/zcash/security/advisories/GHSA-ghc3-g8w4-whf9

**Observed design lessons:** Ironwood V3 reuses the corrected post-NU6.3 Orchard Action circuit and Halo 2 proof system while separating pool note trees and nullifier sets. BundleVersion::ironwood_v3 selects V3 note plaintexts and the post-NU6.3 circuit. The API provides a coinbase bundle type with spends disabled and a BatchValidator that binds the verifying key and rejects unsupported cross-address restrictions. The Orchard crate is dual MIT/Apache-2.0 and its current 0.17.0 release has MSRV 1.88. Historical Orchard circuit soundness flaws demonstrate why old circuit versions must be excluded and verifying-key versions pinned.

**HOREN use:** selected cryptographic foundation only. HOREN does not adopt Zcash's transaction format, chain parameters, consensus, pool state, or address encoding. HOREN-specific network binding, state, issuance, policy extensions, PRP, test vectors, and independent audit remain required.

### Elements Confidential Transactions
- https://elementsproject.org/features/confidential-transactions
- https://elementsproject.org/how-it-works

**Observed design lessons:** confidential value commitments can hide amounts/assets while consensus verifies balance constraints. Elements' federation model and asset issuance are distinct design choices; amount confidentiality alone does not deliver full sender/recipient/network privacy.

**HOREN use:** comparative study of value commitments only. Elements' federation is not accepted as HOREN's consensus model.

## 3. Distributed randomness

### drand cryptography and protocol specification
- https://docs.drand.love/docs/cryptography/
- https://docs.drand.love/docs/specification/

**Observed design lessons:** threshold BLS beacon generation depends on a distributed key-generation ceremony and a configured threshold. A beacon has explicit participant, threshold, period, scheme, and chaining assumptions. Withholding and liveness are distinct from bias resistance.

**HOREN use:** candidate input for PRP randomness research only. HOREN must verify beacon outputs and model threshold compromise, withholding, stale rounds, timing, and reorgs. No external beacon is selected.

## 4. Source-reuse evidence required before import

For every candidate file or library, record:
- upstream repository and immutable commit/tag;
- file path and cryptographic hash;
- copyright/license headers and applicable license;
- transitive dependencies and license compatibility;
- upstream test coverage and known vulnerabilities;
- HOREN modifications and local tests;
- protocol assumptions embedded in the code;
- security reviewer and review date.

A repository-level license label is not sufficient to establish compatibility of every imported file. Preserve upstream notices and do not remove attribution while making product-facing documentation HOREN-specific.

## 5. Evidence quality labels

- **Primary specification:** normative protocol document or exact source implementation.
- **Project documentation:** authoritative project-maintained explanatory documentation.
- **Research paper/audit:** independent analysis with a clearly stated scope.
- **Secondary summary:** useful for discovery, not sufficient for protocol decisions.
- **Unverified claim:** must not be used to justify an implementation decision.

## 6. Current limitations

This register is an initial desk-research pass. It does not establish code-level compatibility, prove that systems can be composed, validate a security claim, or replace a legal review. Every ADR must cite exact evidence relevant to its decision and explicitly record missing evidence.
