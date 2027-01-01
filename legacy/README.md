# Legacy Bitcoin Core-derived source tree

**This is not an HOREN node. Do not launch or package it as HOREN.**

The repository-root C++ project is retained temporarily as a provenance-preserving reference and regression baseline. Its Bitcoin Core copyright notices, component licenses, chain parameters, transaction rules, wallet formats and P2P implementation remain upstream-derived.

The independent HOREN implementation lives under `rust/`. New protocol logic belongs there and must not import Bitcoin consensus, chain identity, transaction serialization or address formats as normative HOREN rules.

The root CMake project still identifies itself as Bitcoin Core. A full physical relocation and build-system split is deferred until the Rust node can replace the legacy entry points without losing the audit baseline. Root C++ binaries are not HOREN.
