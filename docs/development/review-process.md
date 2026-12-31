# HOREN engineering review process

## Change classes

- Documentation-only: no protocol or executable behaviour change; still check accuracy and provenance.
- Non-consensus implementation: wallet UX, build tooling, observability, or developer tooling; review security and compatibility.
- Consensus-affecting: changes block/transaction validity, state, fees, issuance, proof verification, chain selection, or activation; requires normative spec, ADR, vectors, and explicit activation analysis.
- Cryptographic: new or changed proof/signature/key logic; requires specialist review in addition to consensus review.
- Economic: issuance, fee, PRP, incentives, or distribution changes; requires integer invariants and independent economic attack analysis.

## Mandatory review checklist

1. Is the requirement ID and ADR linked?
2. Are all affected trust assumptions stated?
3. Does the change add a privileged key, operator, API, or hidden override?
4. Are malformed and adversarial inputs bounded before expensive work?
5. Are positive, negative, boundary, and cross-version vectors included?
6. Is deterministic behaviour independent of local time and external services?
7. Does it leak new metadata or weaken default privacy?
8. Does it change supply, fee, or authorization semantics?
9. Are migration, rollback, and reorg behaviour specified?
10. Are tests independently reproducible from the recorded commit?

Consensus, cryptographic, and economic changes must not be self-approved by the author alone.
