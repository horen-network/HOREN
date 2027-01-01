# HOREN engineering workstreams v1

**Purpose:** turn the stage-gated implementation plan into parallelizable work without making protocol decisions by accident.

## 1. Current baseline

The repository contains an imported upstream node codebase, HOREN-facing protocol design documents, a machine-readable manifest, schema validation, and CI checks. This is not yet an independently specified or working HOREN network. The imported code is a starting point for evaluation; its existing consensus, wallet, network and monetary assumptions are not automatically HOREN decisions.

## 2. Workstreams

| ID | Workstream | Deliverables | Depends on | Cannot claim completion until |
|---|---|---|---|---|
| WS-0 | Requirements and governance | Requirement IDs, scope, contribution controls, decision log | None | Owner-approved scope and review process |
| WS-1 | Source and license audit | Pinned upstream revisions, file-level provenance, dependency/license matrix | WS-0 | Every proposed reused component has exact revision and legal/security review |
| WS-2 | Threat model | Assets, adversaries, trust boundaries, attack trees, residual risks | WS-0 | Independent review challenges assumptions |
| WS-3 | State and transaction model | State machine, canonical wire format, value accounting, vectors | WS-2 | Normative spec and independent vectors |
| WS-4 | Consensus and finality | Candidate comparison, security budget, fork/reorg model, upgrade ADR | WS-2, WS-3 | Attack analysis and independent review |
| WS-5 | Privacy | End-to-end transaction construction, keys, proof verifier, network metadata plan | WS-2, WS-3 | Exact construction, audit, vectors and mobile performance evidence |
| WS-6 | Self-Defending Money | Non-bypassable policy and recovery state machine | WS-2, WS-3, WS-5 | Stolen-key and recovery abuse tests plus independent review |
| WS-7 | Monetary policy | Units, issuance, fees, supply, genesis allocation and accounting vectors | WS-3, WS-4 | Full supply proof and economic attack analysis |
| WS-8 | P2P and operations | Network identity, peer protocol, anti-eclipse, releases, monitoring, incident response | WS-4, WS-5 | Multi-node and operational drills |
| WS-9 | PRP | Eligibility, opt-in, randomness, privacy, payouts, bounded state | WS-3, WS-5, WS-7 | Separate economic/privacy/security review and explicit activation |
| WS-10 | Reference implementation | Consensus-critical implementation and deterministic test harness | WS-3 through WS-8 decisions | Independent implementation agreement on frozen vectors |
| WS-11 | Testnet readiness | Genesis ceremony, isolated network, monitoring, docs, incident/reset process | WS-10, all release gates | Separate explicit public-testnet authorization |

## 3. Critical path

The critical path is:

`requirements -> threat model -> state/transaction model -> consensus + privacy + monetary design -> Self-Defending Money -> reference implementation -> independent verification -> authorized testnet`

PRP is deliberately outside the critical path. It must not delay or weaken the core network and must not be activated merely because a randomness beacon is available.

## 4. Parallel work that is safe now

The following work can proceed without choosing protocol parameters:
- source provenance and license inventory;
- threat-model review and adversarial test catalogue;
- requirements traceability and test-vector templates;
- candidate research using immutable upstream references;
- build reproducibility and baseline build investigation;
- CI hardening for HOREN specification and documentation;
- architecture interface definitions and error taxonomy drafts.

The following work must wait:
- changing consensus validity rules;
- selecting proof systems or curve parameters;
- defining genesis, ticker, supply, premine, block interval, or fees;
- enabling transparent transaction fallback;
- enabling PRP or selecting payout fractions;
- public testnet/mainnet activation.

## 5. Work package acceptance format

Every implementation task must include:
1. Goal and requirement IDs.
2. Explicit in-scope and out-of-scope changes.
3. Relevant ADRs and exact upstream source references.
4. Threats and trust assumptions.
5. Test plan, including negative and boundary cases.
6. Build/test results with exact commands and environment.
7. License/provenance changes where code is reused.
8. Review evidence and known limitations.
9. Rollback plan for any state or protocol migration.

A task is not complete because files were added. It is complete only when the acceptance evidence exists.

## 6. Immediate next engineering sequence

1. Keep owner implementation on `main`. Audit stale branches and closed PR heads against current `main`; selectively port only verified, still-missing changes. Do not merge stale divergent branches wholesale or wait for PR/runner queues.
2. Complete source provenance for the imported tree and determine whether its full upstream CI is practical in this repository.
3. Run a baseline configure/build/test on a clean Linux runner; record failures as baseline blockers rather than silently modifying upstream code.
4. Resolve the remaining protocol decisions through explicit ADRs and executable test vectors; use the owner's standing authorization to make reasoned engineering choices, while keeping real-funds activation and mainnet launch gated.
5. Implement the chosen state/transaction reference model only after the owner has explicitly accepted its normative rules.
6. Do not start consensus modifications until the state model and security assumptions are approved.

## 7. Progress reporting

Progress reports must distinguish:
- **documented** — a written proposal exists;
- **specified** — normative rules and parameters are complete;
- **implemented** — code exists;
- **tested** — automated and adversarial tests pass;
- **reviewed** — independent specialist review is complete;
- **authorized** — the owner explicitly approved the relevant network or feature activation.

These statuses are not interchangeable. In particular, documented or implemented does not mean secure, audited, or launch-ready.
