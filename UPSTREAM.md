# Upstream source provenance

## Bitcoin Core

- Upstream: https://github.com/bitcoin/bitcoin
- Imported branch: `master`, as a source-tree snapshot without upstream Git history.
- Import commit: `fd36508db2c303c59394d68288f2cbb7acc5ef89e6f6002e774f6b6279160348`
- Tree verification commit: `be955ca8973487f69f5525cc1506997408f0af4a0aa444fe5e5742f126e0de87`
- Path-set comparison at import: 3,320/3,320 paths matched. This is not byte-for-byte verification of every blob.
- Preserve all upstream copyright notices and MIT terms in [COPYING](COPYING).

## Local workflow patch

The upstream `.github/workflows/ci.yml` is retained with its original Bitcoin Core copyright and MIT notice. HOREN narrows its triggers to source/build/test inputs so documentation-only protocol work does not queue the full multi-platform C++ build matrix. The dedicated `HOREN specification checks` workflow handles manifest, validator, and specification regression tests. Revisit the path filters when HOREN-specific C++ directories are added.

## Future third-party code policy

Before copying/adapting code, record the immutable upstream commit, exact files, license, modifications, security review, and rationale. Preserve copyright/license notices. Research targets only (not approved for code import): Monero https://github.com/monero-project/monero ; Zcash https://github.com/zcash/zcash ; Orchard https://github.com/zcash/orchard ; Halo 2 https://github.com/zcash/halo2 ; Elements https://github.com/ElementsProject/elements ; drand https://github.com/drand/drand .

Do not assume these projects' cryptography, consensus, code, or licenses are directly interoperable.
