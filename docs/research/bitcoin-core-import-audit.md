# Bitcoin Core import audit — Stage 1

**Audit date:** 2027-01-01  
**Scope:** source-tree presence, provenance, licensing indicators, inherited network identity, architecture boundaries, and build/test evidence.  
**Status:** partial static audit. This document is not a security audit, legal opinion, successful build report, or declaration that HOREN is already an independent network.

## 1. Source-tree completeness

The finalized HOREN tree was compared by path against Bitcoin Core upstream revision `bc8779d0269c3da882cbc0da8910e1eac7d98080`, reconstructed from upstream commit history. The original import did not preserve a machine-readable upstream revision, so the exact importer source revision remains an evidence gap.

| Measure | Result |
|---|---:|
| Upstream tree entries | 3,320 |
| HOREN tree entries at earlier audit snapshot | 3,387 |
| HOREN tree entries at latest 2027-01-01 recheck | 3,415 |
| Missing upstream paths in finalized HOREN tree | 0 |
| Additional HOREN paths at earlier snapshot | 67 (54 files, 13 directories) |
| Additional HOREN paths at latest recheck | 95 (73 files, 22 directories) |
| Same-path files with differing byte lengths | 4 |

The four differing files are `.github/workflows/ci.yml`, `CONTRIBUTING.md`, `README.md`, and `SECURITY.md`.

The initial import commit contained 3,299 entries and was missing 12 upstream blob files. Subsequent restoration brought the finalized path set to completeness. Therefore, it is inaccurate to say that the initial import itself was complete.

**Conclusion:** all 3,320 upstream paths are present in the latest HOREN tree. The 11 license/author files found by recursive tree inspection were compared against their raw upstream contents and all matched exactly. The four modified same-path files were reviewed at a high level. This still does not prove byte-for-byte identity for the remaining source tree. Full content-hash comparison, complete local patch review, and dependency provenance remain outstanding.

## 2. Licensing and attribution

The root project includes MIT terms and the imported source retains numerous upstream copyright notices. The repository also contains component-level license material, including Debian copyright metadata, macdeploy, crc32c, ctaes, libmultiprocess, LevelDB, minisketch, and secp256k1 notices.

**Required before distribution:**
- produce a complete file-level license inventory and dependency SBOM;
- inspect vendored and generated code separately;
- verify license compatibility and notice obligations for each component;
- preserve all upstream attribution and license texts;
- record local modifications without implying that upstream authors endorse HOREN.

The present inventory is partial and must not be treated as legal clearance.

## 3. Inherited Bitcoin identity and network parameters

Static inspection confirms that the imported node remains Bitcoin Core-derived and retains Bitcoin Mainnet defaults in its source:

- CMake metadata identifies the client and project as Bitcoin Core;
- bug-report and source-code URLs point to Bitcoin repositories;
- the main chain parameters include Bitcoin's genesis block/hash, message-start bytes, default P2P port, DNS/fixed seeds, Base58 prefixes, and Bech32 HRP;
- the base chain configuration retains Bitcoin RPC ports and Bitcoin chain names;
- inherited validation, transaction, wallet, and P2P code implements Bitcoin rules unless explicitly changed elsewhere.

Consequently, the current code must not be described or launched as an independent HOREN network. Rebranding alone would not change this fact.

## 4. Component disposition — preliminary

| Component | Preliminary disposition | Reason / gate |
|---|---|---|
| CMake/build infrastructure | Retain and adapt | General build machinery; rename targets and packaging only after a controlled branding plan. |
| Generic storage/database and node lifecycle | Candidate to retain | Must be reviewed for assumptions coupled to Bitcoin chainstate and serialization. |
| P2P transport framework | Candidate to retain and adapt | Replace network identity, message protocol, peer discovery, seeds, and DoS policy; validate privacy metadata leakage. |
| Bitcoin consensus and chain parameters | Do not inherit as HOREN consensus | Must be replaced or explicitly specified and reimplemented; no consensus selection has yet been approved. |
| Bitcoin transaction/script rules and UTXO semantics | Research candidate, not approved | HOREN's transaction model and privacy design remain undecided. |
| Bitcoin wallet and address formats | Do not expose as HOREN wallet | Key management, private transaction construction, recovery, and address encodings need a HOREN-specific design. |
| RPC and command-line surface | Adapt | Remove misleading Bitcoin-specific identity and expose only specified HOREN operations. |
| Upstream tests | Retain as regression baseline where applicable | Passing upstream tests would establish Bitcoin-derived baseline behaviour, not HOREN protocol correctness. |

This table is a preliminary engineering disposition, not approval to delete or rewrite code before interface and protocol decisions are recorded.

## 5. Independence blockers

A separate HOREN network requires normative, testable decisions and implementation for at least:

1. network identity and genesis construction;
2. consensus and fork-choice/finality rules;
3. transaction/state model, serialization, authorization, and replay protection;
4. monetary issuance, fee, and supply rules;
5. privacy protocol, proof system, parameters, wallet scanning, and metadata threat model;
6. P2P message/versioning, peer discovery, network separation, and DoS controls;
7. wallet key lifecycle, backups, recovery, and Self-Defending Money policy;
8. upgrade/activation rules, reproducible test vectors, and independent implementations;
9. PRP eligibility, randomness, conservation, opt-in, and activation rules (must remain disabled until specified and reviewed).

Do not choose cryptographic primitives, proof parameters, consensus, genesis values, supply, or PRP economics by arbitrary defaults. Record each as an owner-approved Architecture Decision Record before implementation.

## 6. Build and test evidence

No clean C++ configure/build or CTest run was completed during this audit. The attempted source checkout was blocked by DNS/network resolution in the execution environment. GitHub Actions runs observed during the audit were queued; they are not passing evidence.

Required validation on a clean supported runner:

```sh
cmake -B build
cmake --build build --parallel
ctest --test-dir build --output-on-failure
build/test/functional/test_runner.py
```

Also run applicable lint, fuzz targets, sanitizer builds, reproducibility checks, and HOREN-specific negative/boundary tests. Record exact compiler, dependency versions, commands, exit codes, and logs. Do not label the project buildable until these complete.

## 7. Immediate safe engineering sequence

1. Pin and independently verify the upstream snapshot; calculate cryptographic hashes for every comparable file and review all local diffs.
2. Complete the license/SBOM inventory.
3. Establish a reproducible Bitcoin-derived baseline build and test report.
4. Freeze owner-approved ADRs for consensus, state/transactions, privacy, monetary policy, and network identity.
5. Implement HOREN-specific components behind explicit interfaces and separate test networks; do not let an inherited Bitcoin mainnet configuration masquerade as HOREN.
6. Add differential, property-based, fuzz, multi-node, reorg, replay, and adversarial tests before considering testnet activation.

**Release gate:** until these items are implemented and tested, HOREN remains an experimental source-code project, not an independently operating cryptocurrency network.
