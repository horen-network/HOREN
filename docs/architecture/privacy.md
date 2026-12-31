# Privacy-by-default requirements

Privacy is a protocol property, not merely a wallet option. Target protections include amounts, recipient linkage, sender linkage under a stated threat model, and metadata where feasible. Transparent fallback must not be the normal transaction path.

Before selecting a construction, compare security assumptions, proof system, audit history, known vulnerabilities, proving/verification cost, proof size, mobile performance, double-spend prevention, timing/IP/peer metadata leakage, view-key scope and recovery, and compatibility with Self-Defending Money and PRP.

Do not invent cryptographic primitives. Evaluate mature reviewed constructions and exact versions/licenses. Selection requires independent cryptographic review, test vectors, and migration planning. Do not claim absolute anonymity; transaction cryptography does not solve network-layer privacy.
