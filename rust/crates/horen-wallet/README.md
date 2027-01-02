# horen-wallet

Initial HOREN wallet core using Orchard 0.17.0 and rust-bip39 2.2.2.

Implemented:
- 256-bit CSPRNG entropy and 24-word English BIP-39 wallet creation.
- Mnemonic restore with optional BIP-39 passphrase.
- Hardened Orchard ZIP-32 account derivation and external/internal IVKs.
- Raw Orchard receiver derivation (43 bytes) and public wallet fingerprint.
- Ironwood output trial decryption and note nullifier derivation.
- Branch-aware commitment journal with tip-only detach for reorg rollback.
- Strict versioned checkpoint encoding and password-encrypted checkpoint restore.
- Deterministic input selection and real Ironwood proof construction for shielded transactions.
- Encrypted BIP-39 backup format using Argon2id and XChaCha20-Poly1305.
- Orchard witness reconstruction from the canonical commitment sequence.
- Secret-key redaction in Debug output and Orchard zeroize-on-drop support.

Boundaries:
- Coin type 1 is provisional testnet-only. Mainnet coin type, address HRP and
  network identity are not fixed; this crate does not produce a misleading
  mainnet address string.
- No mnemonic, seed or spending key is written to disk. An audited encrypted
  keystore is required before persistence.
- Scanner callers must first validate the containing block through HOREN
  consensus. The commitment journal is in-memory, not crash-safe.
- Transaction construction, coin selection, fee policy and broadcast remain
  separate work.

Upstream provenance:
- Orchard 0.17.0, MIT OR Apache-2.0: ZIP-32 keys and Orchard primitives.
  https://github.com/zcash/orchard/tree/0.17.0
- rust-bip39 2.2.2, MIT OR Apache-2.0: BIP-39 encoding and recovery.
  https://github.com/rust-bitcoin/rust-bip39/tree/v2.2.2
- incrementalmerkletree 0.9.2, MIT OR Apache-2.0: witness construction,
  reused through horen-shielded.
- No upstream source files were copied.
