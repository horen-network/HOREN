# Privacy-by-default requirements

Privacy is a protocol property, not merely a wallet option. Target protections include amounts, recipient linkage, sender linkage under a stated threat model, and metadata where feasible. Transparent fallback must not be the normal transaction path.

The selected implementation foundation is the Ironwood V3 shielded Action protocol exposed by the upstream orchard Rust crate, pinned to v0.17.0. This is a cryptographic-library selection, not adoption of Zcash transaction format or consensus. HOREN must still bind its own network/genesis domain, maintain independent note-tree/nullifier state, and build/audit HOREN-specific Self-Defending Money and PRP extensions. See ADR 0010.

Do not invent cryptographic primitives. Use the pinned Ironwood V3 API only; never use the historical pre-NU6.2 circuit. Selection does not transfer Zcash's audits or formal claims to HOREN. HOREN-specific integration requires independent cryptographic review, test vectors, performance limits, and migration planning. Do not claim absolute anonymity; transaction cryptography does not solve network-layer privacy.
