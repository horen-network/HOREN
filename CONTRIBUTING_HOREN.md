# Contributing to HOREN

HOREN is an experimental independent Layer 1 design. Do not imply features exist before implementation and verification.

Before changing code: read the normative spec, ADR, threat model, and release gate; inspect upstream source and open issues; record immutable revision/license/exact files for copied code; write consensus specs and vectors before consensus code; never implement novel cryptographic primitives without specialist review.

Engineering rules: consensus validation is deterministic and has no network calls, LLMs, local wall-clock dependencies, or mutable external services; value uses bounded integer arithmetic; validate lengths/canonical encodings/resource limits before expensive cryptography; separate consensus validity from mempool policy and wallet UX; add negative tests and fuzzing; preserve upstream notices.

Every PR states exact commands/results and commit SHA. Unresolved decisions remain unresolved. Consensus-affecting changes need a specification, test vectors, review, and activation plan.
