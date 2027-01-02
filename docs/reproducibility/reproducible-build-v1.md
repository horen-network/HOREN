# Reproducible Rust builds — v1

The Rust workspace is pinned to rustc/cargo 1.95.0 by rust-toolchain.toml.
The verification script is scripts/verify-reproducible-build.sh.

A reproducible build is NOT YET ESTABLISHED: rust/Cargo.lock is currently
missing. The script intentionally fails closed rather than resolving floating
transitive dependencies and calling the result reproducible.

Once a Rust 1.95.0 environment is connected:
1. Run cargo generate-lockfile in rust/.
2. Review every resolved package, license, source and checksum.
3. Commit rust/Cargo.lock to main.
4. Run scripts/verify-reproducible-build.sh on a clean checkout.
5. Repeat on a second independent machine with the same target triple and
   compare SHA-256 hashes of release executables.
6. Investigate any mismatch; do not weaken the comparison or claim
   reproducibility from a single machine.

SOURCE_DATE_EPOCH, disabled incremental compilation, one release codegen unit
and fat LTO reduce common sources of nondeterminism. They do not prove that
native RandomX/CMake dependencies, linker versions, CPU features or build
scripts are reproducible. Record OS, target triple, linker, C compiler, CMake,
Rust versions and environment for both builds.

No GitHub Actions workflow is used as a development shell. The verification
script is intended for a real Rust-capable local or cloud terminal.
