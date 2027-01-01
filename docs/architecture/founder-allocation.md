# Founder Allocation architecture

**Status:** design proposal only. This document does not select or authorize any monetary parameter, genesis allocation, recipient key, or mainnet launch.

## 1. Purpose and invariants

Founder Allocation is a one-time allocation of HOREN coins to the founder. It is part of the coin issuance rules, not company equity, an application balance, an exchange entry, or an administrator-controlled account.

The implementation MUST preserve these invariants:

1. Allocation can be created only by the network's reproducible genesis transition.
2. The allocation amount is included in the same supply accounting as every other genesis and issuance component.
3. No post-genesis privileged mint, edit, seizure, or unilateral unlock operation exists.
4. Vesting is enforced by consensus-valid transaction proofs, not by wallet UI or RPC policy.
5. Every node independently derives the same allocation and unlock validity from the same chain history.
6. Reorganizations restore allocation-related state and maturity exactly as they restore all other consensus state.
7. The founder's secret spending and viewing material never appears in source control, genesis files, CI logs, node configuration, or public release artifacts.

## 2. Genesis descriptor

The eventual genesis specification should contain a versioned, canonical Founder Allocation descriptor. Its conceptual fields are:

| Field | Meaning | Decision |
|---|---|---|
| Descriptor version | Canonical encoding and rule version | Not selected |
| Allocation amount | Atomic-unit amount created at genesis | Not selected |
| Recipient commitment | Commitment to the designated shielded recipient policy | Not generated |
| Vesting policy commitment | Commitment to the gradual-unlock policy | Not selected |
| Issuance accounting tag | Links the allocation to the genesis supply audit | To be specified |

These are conceptual fields, not a frozen wire format. The genesis encoding and its commitment must be designed together with HOREN's final transaction, note, and state-tree formats. Do not add a placeholder amount, percentage, ticker, or public founder address to the live consensus profile.

The genesis builder must reject missing, duplicated, non-canonical, or internally inconsistent descriptors. Every node must verify the same genesis hash and total initial supply.

## 3. Shielded ownership

The preferred target is one or more shielded notes controlled by the founder's public spending-key material. The chain should expose commitments and nullifiers rather than a named founder account or a public balance.

The wallet holds the secret spending key, viewing material, and recovery material. Nodes and the repository never hold these secrets. The wallet must be able to reconstruct the founder's spendable and locked balance from the chain without relying on a hosted service.

This is a target design, not a currently implemented feature. HOREN does not yet have the production note commitment tree, note encryption, wallet scanning, value-conservation proof, or audited shielded circuit required to realize it.

## 4. Consensus-enforced gradual vesting

Vesting must be represented as a spend condition committed to by the original allocation. A transaction spending a locked note must prove, inside the production proof system, that the amount being spent is mature under the committed schedule.

The proof system must prevent:
- spending before maturity;
- splitting or re-wrapping locked value into notes with weaker restrictions;
- creating change that loses the original lock condition;
- replaying the same allocation or maturity proof;
- using a different wallet implementation to bypass the restriction.

Maturity should be derived from deterministic chain context (for example, branch-specific block height), never a local machine clock. The exact schedule family, start point, duration, cadence, and tranche rules remain undecided.

A wallet may display estimated future unlocks, but this display is informational only. Consensus validation is authoritative.

## 5. Reorganizations and state recovery

The allocation descriptor is immutable genesis data. Any derived vesting state must be reproducible from genesis and the candidate branch's note/state history.

A reorganization must:
- detach all maturity and spend effects from the old branch;
- restore the allocation's pre-spend note state;
- apply the new branch's effects in ancestor-to-tip order;
- recalculate maturity against the new branch context;
- leave no stale cached spendable balance.

Wallet caches are disposable and must be rebuildable from canonical chain data.

## 6. Key safety

The founder should use a dedicated HOREN wallet identity and fresh recipient keys. Private keys, seed phrases, recovery shares, and viewing secrets must be backed up offline under a separately reviewed recovery procedure.

Founder Allocation must integrate with Self-Defending Money without creating a founder-only network administrator role. Any recovery mechanism must be cryptographically bound to the same policy commitment and must not silently weaken vesting.

## 7. Supply accounting

The genesis supply audit must account for Founder Allocation exactly once. The audit must reconcile:
- all genesis-created value;
- subsequent block issuance;
- transaction fees and any fee disposition;
- burns, if the protocol eventually defines them;
- any separately approved redistribution mechanism.

Founder Allocation is not an additional supply bucket outside the monetary model. Its size must be calculated only after the total issuance and security-budget model is evaluated. No amount or percentage is approved by this document.

## 8. Required verification before activation

Before any testnet activation with non-zero founder allocation, implement deterministic vectors for:
- genesis descriptor encoding and hash reproduction;
- exact one-time issuance and total-supply reconciliation;
- locked spend rejection before maturity;
- valid spend at each maturity boundary;
- split, merge, change, and re-wrapping attempts;
- branch reorganization across a maturity boundary;
- wallet rescan and recovery;
- malformed and adversarial proof rejection.

Before mainnet, require independent cryptographic, consensus, wallet, and economic review. Founder Allocation must remain absent or explicitly zero in any network configuration until the owner separately approves the economic parameters and genesis.

## 9. Current implementation status

The current HOREN repository has only a prototype transaction envelope and an in-memory nullifier/output-commitment state. It does not yet have the shielded proof system, authenticated note tree, wallet, reproducible genesis, issuance rules, or consensus vesting enforcement. Therefore this document is an architecture target, not a claim that Founder Allocation is implemented or safe to use.
