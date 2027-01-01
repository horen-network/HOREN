# Self-Defending Money

Required: owner-defined per-transaction and periodic limits; step-up authorization for unusual/high-value transfers; delay/cancellation where appropriate; compromised-key containment; recovery without a central administrator.

Wallet-side limits are not a protocol security boundary. If an attacker obtains the only valid signing key, local checks can be bypassed with another client. The final design must enforce the strongest policy through consensus state or non-bypassable cryptographic authorization.

Threshold authorization, guardian keys, timelocks, policy commitments, and recovery scripts are research candidates, not decisions.

Threat cases: stolen seed, malware, lost device, compromised/colluding/unavailable guardians, hostile policy update, attacker recovery attempt, and approval-related privacy leakage.

Invariants: no central administrator can arbitrarily recover/freeze funds; recovery is not weaker than spending; a stolen single key does not defeat the strongest policy; policy updates are authenticated and protected; recovery leaks minimal metadata. Require state-machine review, adversarial tests, recovery drills, interoperability tests, and independent audit.


## Prototype implementation status

`rust/crates/horen-policy` contains a deterministic policy evaluator for per-transaction limits, genesis-aligned periodic limits and step-up authorization. It is not yet integrated into transaction consensus state and contains no production cryptography. The periodic cap uses fixed-height epochs rather than a trailing window; transfers around epoch boundaries can consume separate period allowances. This limitation is documented and must be revisited before testnet.
