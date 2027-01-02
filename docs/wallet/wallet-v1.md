# HOREN wallet core v1 — implementation boundary

## Key hierarchy

- Generate 256 bits of operating-system CSPRNG entropy.
- Encode as a 24-word English BIP-39 mnemonic.
- Derive the 64-byte BIP-39 seed with the optional BIP-39 passphrase.
- Derive an Orchard ZIP-32 spending key for the hardened account.
- Derive the full viewing key, external/internal incoming viewing keys and
  external/internal receiver scopes.
- Spending material is held in zeroizing wrappers where supported by the
  pinned Orchard dependency; Debug output redacts secrets.

**Important:** ZIP-32 coin type 1 is explicitly provisional and testnet-only.
HOREN's registered mainnet coin type and address HRP have not been fixed.
The wallet exposes raw 43-byte Orchard receivers, not a stable bech32m address.

## Recovery and local encryption

- Mnemonic restore validates BIP-39 checksum and reproduces the same ZIP-32
  wallet/account.
- Encrypted mnemonic backups use Argon2id (64 MiB, 3 iterations, 1 lane) and
  XChaCha20-Poly1305. KDF parameters, salt and nonce are versioned and
  authenticated as associated data.
- Encrypted wallet-data blobs use a separate format magic and the same KDF/AEAD
  parameters. Wrong passwords and modified ciphertext fail closed.
- SLIP-39 2-of-3 shares are not implemented. Do not invent a custom Shamir
  implementation or claim SLIP-39 compatibility.

## Scanning and witnesses

- The caller must pass blocks only after HOREN consensus validation.
- The scanner trial-decrypts canonical Ironwood bundles with both external and
  internal incoming viewing keys.
- For a block, it independently derives the ordered output-commitment sequence
  and requires exact equality with the canonical block commitment list before
  mutating the wallet journal.
- Discovered notes are mapped to global Orchard commitment positions.
- The branch journal supports sequential attach, tip-only detach, reorg replay,
  witness reconstruction and strict checkpoint restoration.
- Checkpoints include Genesis identity, canonical tip, ordered commitments and
  per-block rollback metadata. Encrypted checkpoint restore rejects a different
  Genesis identity and malformed/noncanonical lengths.

The checkpoint currently stores the commitment journal, not a complete durable
note database. Notes can be reconstructed by rescanning validated blocks.
Checkpoint size is capped at 64 MiB and the journal at one million blocks;
this is a testnet foundation, not a long-term mainnet storage design.

## Transaction construction and fees

- Candidate notes are checked against the canonical commitment at their tree
  position before use.
- Input selection is deterministic largest-first with canonical position as
  tie-breaker.
- The builder creates real Orchard spends, recipient outputs, internal change,
  spend authorizing signatures and an Ironwood proof.
- Generated public nullifiers are checked to include every selected real note;
  padded Orchard actions are retained in the canonical envelope.
- FeePolicy estimates a conservative byte/action fee. The node mempool checks
  the actual encoded transaction size and may reject an estimate that is too
  low. The node is authoritative for relay policy.
- Submit the canonical transaction envelope to the node's local RPC
  `POST /v1/transactions`.

## Still missing

- Mainnet coin type and HRP.
- Independent SLIP-39 restore tests against upstream reference vectors and a\n  cross-implementation interoperability drill.
- Durable note database, atomic filesystem writer, scanning cursor and
  encrypted note/witness record storage.
- Wallet-side automated historical scanner tied directly to ChainStore.
- Transaction lifecycle tracking, replacement/conflict policy and confirmed
  spend accounting.
- Independent wallet audit and full restart/reorg integration tests.

The wallet must not be advertised as mainnet-ready until these gates pass.
