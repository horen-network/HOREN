# Independent HOREN consensus vectors

The file monetary-v1.json contains fixed profile values and a canonical v1
transaction envelope. verify.py re-derives the monetary schedule, founder
allocation, hard-cap terminal block and transaction serialization using only
Python's standard library. It is intentionally a second implementation rather
than a wrapper around Rust code.

Run locally:

    python3 tools/consensus-vectors/verify.py

This is an independent arithmetic/serialization cross-check, not a full
consensus implementation or cryptographic audit. RandomX, LWMA, header hashing,
Orchard proofs, state roots and fork selection still need independent vectors
and a second implementation. The script has not been executed in this session.
