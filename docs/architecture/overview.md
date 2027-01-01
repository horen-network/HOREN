# HOREN architecture overview

Bitcoin Core is the node-engine starting point, not the HOREN protocol. Target decomposition:

```text
Wallet & owner policy -> transaction construction / privacy proofs
                                      |
P2P node -> mempool -> deterministic block/transaction validation
                                      |
                                consensus state
                         /          |          \
                    issuance     privacy       PRP state
                                             (disabled)
                                      |
                                  chain state
```

This is a target architecture, not a claim that HOREN-specific components exist in the imported node.

Consensus-critical logic includes block/transaction validity, genesis/network parameters, issuance/fees, privacy proof verification, nullifier/spend rules, and any state needed to prevent bypass of a compromised-key policy. It must be deterministic and independently reproducible. No LLM, API, remote coordinator, privileged operator, or local wall clock decides validity.

Wallet/client logic includes key management, transaction construction, owner-policy UX, step-up approvals, guardians, recovery, and hardware-wallet integration. A wallet-only limit cannot stop an attacker who has extracted the only valid signing key and uses another client.

External beacons are untrusted inputs with explicit failure assumptions. No external code is a runtime dependency until license/security review. Implementation order: requirements/threat model; consensus/state/transaction/privacy/monetary choices; unique network/genesis; privacy; key-compromise-resistant owner policy; PRP only after privacy-compatible eligibility and unbiased randomness are demonstrated.
