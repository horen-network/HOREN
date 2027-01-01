# Bitcoin Core source and license audit — Stage 1

**Audit date:** 2027-01-01. **Status:** expanded static inventory, not a byte-for-byte source audit, SBOM, legal opinion, clean build or security audit.

## Provenance and inherited identity

`UPSTREAM.md` records reconstructed Bitcoin Core revision `bc8779d0269c3da882cbc0da8910e1eac7d98080`, but the original importer did not record an immutable source revision. Prior tree comparison found 3,320 upstream entries, 3,387 HOREN entries, zero missing upstream paths and 67 additional HOREN paths. This is path completeness, not proof of identical file contents. Per-file hashes and local patch review remain open.

Direct inspection of root `CMakeLists.txt` confirms `CLIENT_NAME "Bitcoin Core"`, `project(BitcoinCore)`, Bitcoin Core homepage and bug-report URL. `src/CMakeLists.txt` still defines `bitcoin_consensus` and `bitcoin_common`; `src/chainparams.cpp` retains Bitcoin chain configuration. The root C++ tree is therefore a Bitcoin Core-derived legacy implementation, not an HOREN node.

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
