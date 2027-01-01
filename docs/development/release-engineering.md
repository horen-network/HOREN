# HOREN release engineering and supply-chain policy

No HOREN release binaries or public network are currently authorized.

## Source provenance

- Pin exact upstream commit hashes, not moving branch names.
- Record licenses and preserve notices for every imported or adapted component.
- Keep dependency inventory and software bill of materials (SBOM).
- Review build scripts and third-party actions as code, including pinned versions and permissions.
- Never store signing keys, wallet secrets, seed phrases, or production credentials in the repository or CI logs.

## Build and artifact integrity

- Build from a clean, pinned source revision in a documented environment.
- Publish compiler/toolchain versions and dependency hashes.
- Work toward reproducible builds with independent rebuild comparison.
- Sign release artifacts and publish verification instructions.
- Retain test reports, SBOM, source commit, and build provenance with every release.

## Release channels

1. Developer builds: local engineering only.
2. Private integration network: controlled testing with valueless tokens.
3. Public testnet: only after network isolation, consensus, wallet, privacy, and security checks pass.
4. Mainnet: blocked until independent protocol, cryptographic, economic, operational, and legal review is complete.

Never label a private regtest instance a public testnet. Never imply that testnet success demonstrates mainnet security.
