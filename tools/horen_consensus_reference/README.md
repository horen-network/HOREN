# HOREN consensus reference model

This package is an independent, standard-library-only Python oracle for the
experimental 170-byte HOREN block-header v1 encoding and its current
contextual validation boundary. It exists to create cross-language test
coverage for the Rust crate.

It is **not** production node code. It does not implement RandomX, block IDs,
difficulty adjustment, chain work, fork choice, persistent state, block
validation, or networking. A supplied digest is only a test input; no mock
proof-of-work implementation is suitable for a production node.

Run from the repository root:

```bash
python3 -m unittest discover -s tests/horen_consensus -v
```
