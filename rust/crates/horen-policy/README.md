# horen-policy

Deterministic prototype evaluator for owner-defined spending controls.

Implemented:
- per-transaction spending cap;
- genesis-aligned fixed-height periodic cap;
- step-up authorization requirement above an owner-defined threshold;
- policy-version and monotonic-height checks;
- proof-size bounds and no-partial-mutation behaviour;
- narrow cryptographic authorization trait.

Not implemented:
- production signature or proof verification;
- guardian threshold signatures or distributed key generation;
- recovery initiation/challenge/finalization;
- policy-update authorization and migration;
- integration into HOREN transaction consensus state;
- a trailing rolling-window cap or reorg-persistent storage.

The fixed-height epoch cap can permit boundary bursts. It is an experimental bounded-state choice, not a final security guarantee. Test mocks must never be linked into a node.
