# Bitcoin Core source and license audit — Stage 1

**Audit date:** 2027-01-01. **Status:** expanded static inventory, not a byte-for-byte source audit, SBOM, legal opinion, clean build or security audit.

## Provenance and inherited identity

`UPSTREAM.md` records reconstructed Bitcoin Core revision `bc8779d0269c3da882cbc0da8910e1eac7d98080`, but the original importer did not record an immutable source revision. The latest recursive-tree comparison found 3,320 upstream entries, 3,415 HOREN entries, zero missing upstream paths and 95 additional HOREN entries (73 files, 22 directories). Four same-path files differ and have been inspected. The 11 license/author files discovered in the upstream tree match the upstream raw contents exactly. This is path completeness and notice preservation, not a whole-tree content-hash or complete legal audit.

Direct inspection of root `CMakeLists.txt` confirms `CLIENT_NAME "Bitcoin Core"`, `project(BitcoinCore)`, Bitcoin Core homepage and bug-report URL. `src/CMakeLists.txt` still defines `bitcoin_consensus` and `bitcoin_common`; `src/chainparams.cpp` retains Bitcoin chain configuration. The root C++ tree is therefore a Bitcoin Core-derived legacy implementation, not an HOREN node.


## Reproducible tree and notice recheck — 2027-01-01

Compared the recursive GitHub trees for upstream commit `bc8779d0269c3da882cbc0da8910e1eac7d98080` and HOREN `main` at `e902a00f4da7f9dfc9d4cd9cb7a27398493e03344fe91d89d8330c8ff18bb8f7`:

| Measure | Result |
|---|---:|
| Upstream entries | 3,320 |
| HOREN entries | 3,415 |
| Upstream paths missing from HOREN | 0 |
| Additional HOREN entries | 95 (73 files, 22 directories) |
| Same-path modified files | 4 |

The four modified same-path files were inspected: `.github/workflows/ci.yml`, `CONTRIBUTING.md`, `README.md`, and `SECURITY.md`. The CI workflow has HOREN path filters; README and SECURITY are HOREN project documentation. CONTRIBUTING was rewritten for HOREN and its internal main-only maintainer workflow is now aligned with repository governance. The original upstream contribution guide is not preserved verbatim; this is a deliberate documentation replacement, not a source-code modification.

The contents returned from the raw upstream and HOREN paths were compared for all 11 license/author files listed by the recursive tree: `COPYING`, `contrib/debian/copyright`, `contrib/macdeploy/LICENSE`, `src/crc32c/AUTHORS`, `src/crc32c/LICENSE`, `src/crypto/ctaes/COPYING`, `src/ipc/libmultiprocess/COPYING`, `src/leveldb/AUTHORS`, `src/leveldb/LICENSE`, `src/minisketch/LICENSE`, and `src/secp256k1/COPYING`. All 11 returned text contents matched exactly. This confirms preservation of these notices, not completeness of the full license audit.

Git object IDs cannot be compared directly across these repositories because upstream and HOREN use different Git object hash formats. No whole-tree SHA-256 content comparison has yet been performed. The importer source revision is still not proven; the upstream commit above is the reconstructed comparison target.

## License-bearing files inspected

| Path | Observed notice | Disposition |
|---|---|---|
| `COPYING` | MIT; Bitcoin Core Developers and Bitcoin Developers | Retain; does not replace component notices. |
| `src/crc32c/LICENSE` | BSD 3-clause | Retain copyright, conditions and disclaimer. |
| `src/crypto/ctaes/COPYING` | MIT; Pieter Wuille | Retain. |
| `src/ipc/libmultiprocess/COPYING` | MIT; Bitcoin Core Developers / Bitcoin Developers | Retain. |
| `src/leveldb/LICENSE` | BSD 3-clause | Retain. |
| `src/minisketch/LICENSE` | MIT; Pieter Wuille, Greg Maxwell, Gleb Naumenko | Retain. |
| `src/secp256k1/COPYING` | MIT; Pieter Wuille | Retain. |
| `contrib/macdeploy/LICENSE` | GNU GPL v3 license text | Map covered scripts and packaging scope before distribution. |
| `contrib/debian/copyright` | Expat/MIT and GPL-2+ entries in Debian metadata | No top-level `debian/` directory currently exists; packaging scope still needs review. |

Current tree counts: crc32c 42 paths; ctaes 6; libmultiprocess 107; LevelDB 166; minisketch 72; secp256k1 216. These are directory path counts, not a complete component inventory. Univalue, generated code, UI assets/fonts, scripts and transitive dependencies remain to be mapped.

## Required licensing work

1. Generate SPDX or CycloneDX SBOMs for both C++ and Rust dependency graphs.
2. Map every vendored file, generated file, asset, font, script and transitive dependency to its license.
3. Review binary redistribution, source-offer and notice obligations with qualified counsel.
4. Preserve all existing upstream copyright and license files. No legal clearance is claimed here.

## Migration boundary

The root C++ tree remains a quarantined historical/reference implementation and regression baseline. It must not be packaged or launched as HOREN. New protocol logic belongs under `rust/` and must not use Bitcoin chain parameters, transaction serialization, address formats or consensus state as normative HOREN behaviour.

A physical move of 3,000+ legacy paths is deferred to avoid a large, risky tree rewrite before the Rust replacement has adequate tests. Build/release entry points must be split in a separately reviewed migration. Root CMake remains explicitly legacy.

## Remaining Stage 1 gates

- Verify the exact importer revision or permanently mark it unknown.
- SHA-256 compare all upstream-matching files and review local patches.
- Complete file-level and transitive dependency license mapping.
- Complete clean C++ build, tests, sanitizers and fuzzing on a supported runner.
- Record exact commands, toolchain versions, logs and exit codes.

**Stage 1 is partially complete.** This audit does not authorize binary release, public monetary testnet or mainnet.
