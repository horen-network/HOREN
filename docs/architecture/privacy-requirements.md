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

## Selected implementation foundation and remaining boundaries

HOREN selects the Ironwood V3 Action construction exposed by zcash/orchard v0.17.0 as the initial shielded-note cryptographic foundation (ADR 0010). This provides mature note commitments, nullifiers, encrypted notes, value commitments, Action proofs, and an output-only coinbase builder. It does not provide HOREN's transaction format, network domain separation, full-node state management, Self-Defending Money, or PRP. HOREN must use its own note commitment tree and nullifier set and bind its network/genesis identity into the transaction authorization digest.

Monero remains a comparison source for network privacy and metadata resistance; Elements remains a comparison source for confidential value commitments. Neither is selected as the shielded transaction engine. The HOREN integration must enforce the upstream note-value and signed value-balance ranges with checked conversions, and it must never use the historical insecure pre-NU6.2 circuit. Independent review is required because upstream security evidence does not automatically cover HOREN's modifications or composition.
