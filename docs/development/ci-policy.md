# CI workflow policy

HOREN has two validation lanes:

- `HOREN specification checks`: fast Python-only checks for the machine-readable manifest and its safety invariants. It runs when `spec/**`, `tools/horen_spec/**`, or `tests/horen_spec/**` change.
- `CI`: the imported Bitcoin Core build/test matrix. It runs when C++ source, upstream tests, build/dependency configuration, or build scripts change.

This path separation prevents documentation/specification-only pull requests from queueing a large multi-platform C++ build matrix. It does not reduce validation for source or build changes. The upstream build matrix is not triggered solely by edits to its own workflow file; those edits require explicit maintainer review and a separate workflow-syntax check before merge.

When HOREN C++ implementation begins, add every new consensus-critical source and test directory to the CI path filters. A green specification workflow does not validate C++ compilation or protocol correctness.
