# Privacy-by-default: requirements and threat boundaries

Privacy is multidimensional. A transaction proof can hide ledger fields while the network, wallet, recipient, or user behaviour still leaks information.

## Protected dimensions

| Dimension | Desired property | Example leakage to test |
|---|---|---|
| Sender | Observers cannot reliably identify which prior spendable output was consumed | Timing, decoy selection, proof structure, repeated patterns |
| Recipient | Public ledger does not reveal the destination identity or link outputs to one public address | Address reuse, metadata, payment identifiers |
| Amount | Public observers cannot read transferred value or infer it from exposed commitments | Range, fee, denomination, change, timing correlations |
| Transaction graph | Unrelated payments cannot be trivially clustered | Wallet fingerprinting, input/output patterns, change heuristics |
| Network origin | Propagation does not trivially reveal the originating IP | First-hop observation, remote-node use, peer topology |
| Wallet metadata | View keys, backups, logs, notifications, and recovery flows do not expose more than intended | Remote scanning service, cloud backup, analytics, crash logs |

## Threat model boundaries

Document separately what is protected against a passive chain observer, a global network observer, a malicious peer, a compromised remote node, a recipient, a wallet malware operator, and a party holding a disclosed view key. Do not collapse these into a single claim of anonymity.

## Design requirements

- Private transaction format is the default and is validated by consensus.
- No silent transparent fallback. If a safe private transaction cannot be constructed, fail closed and explain why.
- Proof verification has strict CPU, memory, and size limits to resist DoS.
- Wallet scanning must have a documented trust model; remote services must not receive unrestricted spending secrets.
- View-key disclosure is scoped, revocable where technically possible, and explained to users.
- P2P propagation and wallet RPC are analysed as separate metadata channels.
- Wallet backups, telemetry, crash reports, notifications, and recovery flows are included in privacy review.
- Privacy degradation during upgrades is an explicit consensus and migration decision.

## Candidate comparison is not a selection

Monero's technical documentation separates sender, recipient, amount, and IP privacy; Zcash specifies shielded transaction components and proof verification; Elements describes confidential amounts/assets. These are distinct approaches with different guarantees. HOREN must compare exact versions, assumptions, audits, performance, and composition risks before selecting any.
