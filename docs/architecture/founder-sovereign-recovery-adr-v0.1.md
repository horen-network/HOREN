# HOREN Founder Sovereign Recovery — ADR Draft v0.1

**Status:** approved product direction; non-normative engineering design draft.  
**Scope:** recovery of the founder's Genesis allocation without custodians, guardians, hosted recovery services, or a central administrator.  
**Security boundary:** this document does not claim that wallet recovery is implemented or audited.

## 1. Product decisions

The founder has approved the following project-level decisions:

- The Founder Allocation is **10% of the protocol's eventual hard maximum supply**.
- The allocation is created once in Genesis and is **fully spendable from Genesis**. There is no vesting, cliff, timelock, or gradual unlock.
- The allocation is included inside the same hard supply cap; it is not minted on top of the cap.
- The founder must control the allocation without depending on another person, guardian, company, server, hosted account, or HOREN developer.
- A local wallet password is for encrypting the wallet file only. It is not the root of ownership and is not the recovery secret.

The maximum supply and atomic-unit amount are still unresolved. Therefore the exact number of founder units cannot yet be calculated or committed to Genesis.

## 2. Fundamental recovery limit

Cryptographic ownership requires evidence of the secret. If the founder loses every device, every backup share, the recovery mnemonic, and all remembered secret information, no protocol can distinguish the founder from an impostor. HOREN MUST NOT add a hidden administrator, identity-verification company, developer override, or backdoor to pretend otherwise.

The system can provide multiple independent ways to preserve the same secret. It cannot guarantee recovery after every possible copy of that secret has been destroyed or forgotten.

## 3. Proposed key hierarchy

The wallet should generate a uniformly random 256-bit root entropy value using the operating system's cryptographically secure random-number generator.

Candidate representation and derivation path:

1. Encode the 256-bit entropy as a standard 24-word BIP-39 mnemonic, with no optional BIP-39 passphrase in the initial profile. The mnemonic is a human-readable representation of the entropy, not a user-chosen password.
2. Split the exact same 256-bit entropy into a 2-of-3 SLIP-39 backup set. Any two distinct valid shares reconstruct the original entropy; one share alone must not.
3. Derive wallet root material from the recovered entropy using the standard BIP-39 seed derivation, then derive purpose-separated HOREN spending, viewing, and other wallet keys using a reviewed, domain-separated KDF. Exact HOREN derivation labels and curve/key formats must be fixed alongside the shielded wallet cryptographic specification, not improvised in this ADR.
4. Never store or transmit the root entropy, mnemonic, shares, or private derived keys in repository files, Genesis data, node configuration, logs, telemetry, crash reports, or hosted services.

The BIP-39 and SLIP-39 formats are candidate interoperability choices. Before implementation, pin the exact standard revisions, test vectors, wordlists, passphrase behavior, and compatible audited libraries. Do not write a custom mnemonic or Shamir implementation.

## 4. Owner-controlled 2-of-3 recovery

The initial recovery profile is **2-of-3 SLIP-39**:

- All three shares remain under the founder's exclusive physical control.
- Store them in three separate, durable locations under the founder's control. Do not give shares to guardians, friends, developers, exchanges, or service providers.
- Any two shares restore the exact same root entropy and therefore the same founder wallet keys.
- One lost or damaged share does not prevent recovery.
- One stolen share alone is insufficient. Two stolen shares are sufficient to compromise the wallet; physical separation and secrecy are essential.
- The shares must be created and tested offline. Never photograph them, paste them into a website, send them through messaging, or upload them to cloud storage.
- The founder may also memorize the 24-word mnemonic as an additional independent recovery route. Memorization is optional and must not replace tested physical backups.

No third party is needed to combine shares. No online account, phone number, email address, biometric identity provider, guardian vote, or HOREN server participates in recovery.

## 5. Password and recovery behavior

The wallet password MUST only encrypt the local wallet database/key cache using a reviewed password-based key derivation and authenticated encryption scheme selected during wallet implementation.

- Forgetting the wallet password must not destroy ownership: restore from the 24-word mnemonic or any two valid SLIP-39 shares, then set a new local password.
- Changing the wallet password must not change the root entropy, public recipient commitment, or ownership keys.
- Losing the device or wallet file must not affect ownership.
- Restoring the same root entropy must recreate the same wallet keys and recipient identity.
- A wrong mnemonic or wrong share set must fail wallet verification against the public wallet/recipient fingerprint before the user treats the restored wallet as correct. The implementation must not claim that a plausible-looking wallet or zero balance proves the recovery phrase was correct.

No mandatory extra passphrase is proposed: an additional secret that can be forgotten would create another single point of failure. If future research proposes one, its failure mode must be made explicit and it must be opt-in.

## 6. Founder allocation binding

The Genesis Founder Allocation must create a shielded output/ownership commitment controlled by the public keys derived from the founder root entropy.

- The allocation amount is exactly 10% of the eventual hard maximum supply, rounded only under an explicitly specified atomic-unit rule.
- The full allocation is spendable from the Genesis state; there is no vesting condition.
- The allocation is counted once in genesis issuance and in the hard-cap accounting.
- The public chain must not contain the founder's mnemonic, root entropy, SLIP-39 shares, private keys, or personal identity.
- Privacy-preserving verification of the Genesis allocation must be designed with the final shielded note, value-conservation proof, and state-tree format. Do not insert a public placeholder address or fake proof.
- No post-Genesis privileged mint, seizure, freeze, administrator recovery, or unilateral unlock operation may exist.

A lost wallet is recovered by reconstructing the same root entropy, not by asking validators to transfer the funds. If the root secret is compromised rather than merely lost, the founder must create a new wallet and use a normal valid shielded spend to move the allocation. Any future emergency key-rotation policy requires a separate threat model and consensus review.

## 7. Recovery procedure

A future HOREN wallet should support this offline-capable procedure:

1. Install a verified, reproducible HOREN wallet build on a clean device.
2. Select recovery from mnemonic or SLIP-39 shares.
3. Enter the mnemonic locally, or combine any two shares locally. The UI must warn users never to enter secrets into a website or support chat.
4. Reconstruct the original root entropy and derive the HOREN wallet keys.
5. Verify the derived public wallet fingerprint against the founder's separately recorded public fingerprint.
6. Set a new local wallet password.
7. Rescan the HOREN chain from Genesis (or from a safely verified scan checkpoint) to rebuild notes and balance. A hosted indexer may improve convenience but must never be required for key recovery or ownership.
8. Before spending, verify the restored wallet against independently validated chain data.

The wallet must work with a locally operated full node. Network access may be required to discover the latest balance, but no server is required to reconstruct the private keys.

## 8. Required security tests and drills

Before the Founder Allocation can be activated on any test network:

- Generate entropy only from the platform CSPRNG; reject weak or deterministic entropy sources.
- Verify BIP-39 and SLIP-39 published test vectors byte-for-byte.
- Verify that the mnemonic and every valid 2-of-3 share pair recover exactly the same 256-bit entropy.
- Verify that one share cannot reconstruct the secret; reject mixed share sets, duplicate shares, wrong identifiers, malformed checksums, and corrupted words.
- Verify password changes do not alter derived wallet keys.
- Verify password loss can be recovered using the mnemonic or two shares.
- Perform a full restore on a clean, offline device with no prior wallet file or network account.
- Verify a chain rescan rebuilds the exact wallet note set and balance from validated chain data.
- Verify secrets never appear in logs, telemetry, crash dumps, configuration, source control, or test output.
- Test backup rotation, loss of one share, theft of one share, theft of two shares, device loss, and accidental exposure.
- Commission independent wallet/cryptography review and a supervised recovery drill before any real-value use.

## 9. Threats and trade-offs

| Threat | Expected protection / remaining risk |
|---|---|
| Lost phone or computer | Recover from mnemonic or two shares |
| Forgotten local password | Recover from mnemonic or two shares |
| One damaged/lost share | Remaining two shares recover |
| One stolen share | Insufficient by itself; secrecy of remaining shares remains critical |
| Two stolen shares | Attacker can recover; physical separation is essential |
| All shares lost, mnemonic forgotten, no secret remembered | Irrecoverable by design |
| Malicious wallet website | No recovery secret may ever be entered into a website; use verified local software |
| Compromised root entropy | Move funds to a newly generated wallet using a valid spend; backups cannot make a compromised secret safe |
| HOREN servers or developers unavailable | Keys can still be reconstructed locally; chain synchronization requires access to validated chain data from a local node or peers |

## 10. Implementation boundaries

This ADR is a design target, not an implementation claim. HOREN currently has no production wallet, shielded proof system, authenticated note tree, wallet scanner, or audited key derivation implementation. The existing founder-allocation design document and Self-Defending Money design must be updated consistently before coding.

Do not implement consensus recovery hooks, guardian APIs, cloud recovery, password-only ownership, custom Shamir code, or a permissive proof-verifier stub as a shortcut. Wallet key recovery should first be implemented and tested off-chain; only cryptographic ownership commitments and spend proofs belong in consensus.

## 11. Research and provenance

The following open projects were reviewed as architecture and interoperability references. No source code was copied or imported for this ADR.

- **Bitcoin Core** — MIT. Deterministic HD wallet derivation and seed-based restoration show how a single root backup can reproduce wallet keychains. Reference: https://github.com/bitcoin/bitcoin and https://github.com/bitcoin/bitcoin/blob/master/doc/managing-wallets.md
- **Monero** — BSD-3-Clause for the Monero project. Its wallet documentation demonstrates deterministic mnemonic restoration and emphasizes that wallet password and seed are different concepts. Reference: https://github.com/monero-project/monero and https://www.getmonero.org/resources/user-guides/restore_account.html
- **Trezor Firmware / SLIP-39** — firmware is a multi-license monorepo (core/storage generally GPLv3; crypto mostly MIT, with file-specific notices). SLIP-39 provides threshold shares and a documented recovery flow. HOREN references the published standard and documentation only; no Trezor code is imported. References: https://github.com/trezor/trezor-firmware and https://docs.trezor.io/trezor-firmware/core/misc/slip0039.html
- **Argent Contracts** — GPL-3.0. Reviewed as an example of contract-based guardian/social recovery and delayed escape. HOREN deliberately does not adopt guardians because the founder requires recovery without depending on other people. No Argent source is imported. Reference: https://github.com/argentlabs/argent-contracts

Any future code reuse requires a separate immutable-revision, file-level, hash, license, security, and compatibility review.
