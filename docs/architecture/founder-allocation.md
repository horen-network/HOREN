# Founder Allocation architecture

**Status:** approved project-level economic direction; implementation and consensus activation remain pending.

## 1. Approved founder allocation

The founder has approved the following design:

- Founder Allocation: **10% of HOREN's eventual hard maximum supply**.
- Creation: exactly once in the reproducible Genesis transition.
- Availability: **fully spendable from Genesis**.
- Vesting: **none**. No cliff, timelock, gradual unlock, or vesting schedule applies.
- Supply accounting: the allocation is included inside the same hard maximum supply. It is not minted on top of the cap.
- Custody: the founder alone controls the private spending and recovery material. No developer, validator, company, guardian, or hosted service can seize or authorize access to the allocation.

The maximum supply and atomic-unit amount are not yet fixed. The exact allocation amount therefore cannot be calculated or placed into the final Genesis descriptor yet. The 10% decision must be represented explicitly in the public economic specification; it must not be hidden or described as a different percentage.

## 2. Purpose and invariants

Founder Allocation is a one-time allocation of HOREN coins to the founder. It is part of the coin issuance rules, not company equity, an application balance, an exchange entry, or an administrator-controlled account.

The implementation MUST preserve these invariants:

1. Allocation can be created only by the network's reproducible genesis transition.
2. Allocation equals exactly 10% of the approved hard maximum supply under a specified atomic-unit rounding rule.
3. The allocation amount is included in the same supply accounting as every other genesis and issuance component.
4. The full allocation is spendable from Genesis; no vesting or maturity rule is attached to it.
5. No post-genesis privileged mint, edit, seizure, freeze, administrator recovery, or unilateral unlock operation exists.
6. Every node independently derives the same Genesis allocation and total initial supply from the same approved network profile.
7. Reorganizations restore allocation-related state exactly as they restore all other consensus state.
8. The founder's secret spending and viewing material never appears in source control, genesis files, CI logs, node configuration, or public release artifacts.

## 3. Genesis descriptor

The eventual genesis specification should contain a versioned, canonical Founder Allocation descriptor. Its conceptual fields are:

| Field | Meaning | Decision |
|---|---|---|
| Descriptor version | Canonical encoding and rule version | Not selected |
| Allocation ratio | Fraction of the hard maximum supply | **10% approved** |
| Allocation amount | Atomic-unit amount created at genesis | Derived after supply cap and rounding rule are fixed |
| Recipient commitment | Commitment to the designated shielded recipient policy | Not generated |
| Spend condition | Whether the allocation is immediately spendable | **Immediately spendable; no vesting** |
| Issuance accounting tag | Links the allocation to the genesis supply audit | To be specified |

These are conceptual fields, not a frozen wire format. The genesis encoding and its commitment must be designed together with HOREN's final transaction, note, and state-tree formats. Do not add a placeholder amount, ticker, or public founder address to the live consensus profile.

The genesis builder must reject missing, duplicated, non-canonical, or internally inconsistent descriptors. Every node must verify the same genesis hash and total initial supply.

## 4. Shielded ownership

The preferred target is one or more shielded notes controlled by the founder's public spending-key material. The chain should expose commitments and nullifiers rather than a named founder account or a public balance.

The wallet holds the secret spending key, viewing material, and recovery material. Nodes and the repository never hold these secrets. The wallet must be able to reconstruct the founder's spendable balance from the chain without relying on a hosted service.

This is a target design, not a currently implemented feature. HOREN does not yet have the production note commitment tree, note encryption, wallet scanning, value-conservation proof, or audited shielded circuit required to realize it.

## 5. Founder key recovery

The approved product direction is owner-controlled recovery without external custodians, guardians, hosted recovery services, or a central administrator.

The current design target is documented in [Founder Sovereign Recovery ADR Draft v0.1](founder-sovereign-recovery-adr-v0.1.md):

- a cryptographically random 256-bit root entropy value;
- a standard 24-word BIP-39 mnemonic as a human-readable recovery route;
- a 2-of-3 SLIP-39 share set as a redundant physical recovery route;
- all recovery shares remain under the founder's exclusive physical control;
- the wallet password encrypts only the local wallet file and is not the root of ownership;
- restoring the root entropy recreates the same wallet keys and allocation control.

The exact HOREN key derivation, curve formats, wallet fingerprint, and audited library choices must be fixed with the production shielded-wallet specification. Do not implement custom mnemonic or Shamir cryptography.

A hard limit remains: if the founder loses all recovery shares, forgets the mnemonic, and has no other copy of the root secret, access is cryptographically irrecoverable. HOREN must not pretend otherwise by adding a hidden administrator or identity-based backdoor.

## 6. Reorganizations and state recovery

The allocation descriptor is immutable genesis data. Any derived allocation state must be reproducible from genesis and the candidate branch's note/state history.

A reorganization must:
- detach all spend effects from the old branch;
- restore the allocation's pre-spend note state;
- apply the new branch's effects in ancestor-to-tip order;
- leave no stale cached spendable balance.

Wallet caches are disposable and must be rebuildable from canonical chain data.

## 7. Supply accounting

The genesis supply audit must account for Founder Allocation exactly once. The audit must reconcile:
- all genesis-created value, including the 10% Founder Allocation;
- subsequent block issuance;
- transaction fees and any fee disposition;
- burns, if the protocol eventually defines them;
- any separately approved redistribution mechanism.

Founder Allocation is not an additional supply bucket outside the monetary model. The exact amount must be derived from the approved hard cap and atomic-unit rounding rule. No post-genesis special issuance is permitted.

## 8. Required verification before activation

Before any testnet activation with non-zero founder allocation, implement deterministic vectors for:
- genesis descriptor encoding and hash reproduction;
- exact 10% calculation under the final hard cap and rounding rule;
- exact one-time issuance and total-supply reconciliation;
- immediate spend validity from Genesis (no vesting boundary);
- rejection of duplicate or over-cap allocation;
- branch reorganization and wallet rescan;
- mnemonic and SLIP-39 published test-vector compatibility;
- restoration from every valid 2-of-3 share pair;
- rejection of one-share, mixed-set, duplicate, and corrupted-share recovery attempts;
- password reset without changing the root keys;
- full offline wallet restoration and chain rescan;
- malformed and adversarial proof rejection.

Before mainnet, require independent cryptographic, consensus, wallet, and economic review. Founder Allocation must remain absent or explicitly zero in any network configuration until the reproducible Genesis and production shielded proof system are ready.

## 9. Current implementation status

The current HOREN repository has only a prototype transaction envelope and an in-memory nullifier/output-commitment state. It does not yet have the production shielded proof system, authenticated note tree, wallet, wallet scanner, audited key derivation, reproducible genesis, or production issuance rules. The recovery ADR is a design target, not a claim that Founder Allocation or recovery is implemented or safe to use.
