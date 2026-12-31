# HOREN

HOREN is an independent Layer 1 cryptocurrency and peer-to-peer network in protocol design. This repository contains the Bitcoin Core-derived node foundation plus HOREN's protocol manifest, architecture, threat model, decision records, and validation tooling.

> **Experimental protocol-design stage. Not a public HOREN testnet or mainnet. Do not use real funds.**

## Defining requirements

- **Privacy by Default:** transaction privacy is the normal protocol path, not an optional wallet mode. The cryptographic construction requires research and independent review.
- **Self-Defending Money:** owner-defined limits, step-up authorization, unusual-transfer safeguards, compromised-key containment, and recovery without a central administrator. Wallet-only checks are insufficient against a stolen signing key.
- **Particle Redistribution Protocol (PRP):** proposed voluntary monthly redistribution to eligible registered holders. It remains disabled until opt-in, private eligibility, Sybil resistance, unbiased randomness, and economic bounds are specified and audited.

## Independent protocol requirement

HOREN must define its own genesis, network parameters, consensus, issuance, fees, addresses, transaction rules, privacy system, and wallet authorization semantics. Bitcoin Core is a node-engine starting point—not the finished HOREN protocol. Existing Bitcoin defaults must never silently become HOREN consensus decisions.

## Repository map

- `src/`, `test/`, `doc/`, `depends/`: imported Bitcoin Core node/build/test foundation.
- `spec/protocol.json` and `spec/protocol.schema.json`: machine-readable draft manifest and structural contract; unsettled values deliberately null.
- `spec/test-vectors/`: requirements for future language-neutral consensus vectors.
- `docs/architecture/`, `docs/security/`, `docs/adr/`, `docs/research/`, `docs/specification/`: architecture, threat model, decisions, research, and requirement traceability.
- `tools/horen_spec/` and `tests/horen_spec/`: fail-closed manifest guardrails and regression tests.

## Validate

Python 3.10+, no third-party dependencies:

```bash
python3 -m unittest discover -s tests/horen_spec -v
python3 tools/horen_spec/validate.py spec/protocol.json
```

Passing confirms only manifest consistency and safety gates—not node implementation, cryptographic soundness, or launch readiness.

## Upstream and licensing

The initial node source was imported from official `bitcoin/bitcoin`. Bitcoin Core is MIT-licensed. Preserve upstream notices and [COPYING](COPYING). See [UPSTREAM.md](UPSTREAM.md) before importing other code.

## Engineering rules

- Consensus-critical logic is deterministic, bounded, and independently testable.
- No LLM, API, remote service, or privileged operator decides consensus validity.
- Do not invent cryptographic primitives or introduce hidden premine/supply/admin defaults.
- Every protocol change needs specification, threat analysis, negative tests, and review.
- Mainnet and real-value use remain blocked until release gates pass.

Read the [architecture overview](docs/architecture/overview.md), [consensus evaluation](docs/architecture/consensus-evaluation.md), [privacy requirements](docs/architecture/privacy-requirements.md), [threat model](docs/security/threat-model.md), [PRP abuse cases](docs/security/prp-abuse-cases.md), [implementation plan](docs/development/implementation-plan.md), [CI policy](docs/development/ci-policy.md), and [protocol manifest](spec/protocol.json).
