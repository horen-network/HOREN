# HOREN RandomX adapter

This crate wraps upstream `randomx-rs = 1.6.0` (BSD-3-Clause) and the
upstream RandomX implementation (BSD-3-Clause). Exact provenance is recorded
in `docs/research/third-party-dependencies.md`.

The verifier uses RandomX light mode (about 256 MiB upstream documented
memory footprint). Full-dataset mining mode uses about 2,080 MiB and is not
implemented here. RandomX VM instances are not Send/Sync; create one VM per
worker thread.

The key schedule uses 2,048-block epochs with a 64-block delayed activation.
Heights 0–63 use a network-specific bootstrap key committed in genesis
parameters, avoiding a circular genesis-hash dependency. From height 64 the
key is the hash of block 0; from height 2,112 it is the hash of block 2,048.
Key lookup must follow the candidate branch.

An upstream RandomX known-answer test is included. This crate does not yet
implement mining templates, genesis, or full block validation.
