# Contributing to HOREN

Thank you for taking the time to improve HOREN. Ideas, design feedback, tests, documentation, and code proposals are welcome.

## Project status

HOREN is in protocol-design and engineering-foundation work. Do not describe planned features as implemented. Consensus, monetary policy, cryptographic privacy, recovery enforcement, and PRP remain subject to explicit design and review gates.

## Propose an idea or change

1. Search existing issues and pull requests for related work.
2. Open a pull request from a branch or fork. Use the pull-request template and explain the problem, proposed change, alternatives, risks, and verification.
3. Keep unrelated changes separate and make the diff as small as practical.
4. Respond to review feedback and update the proposal when requested.

All changes to `main` go through pull requests. Only project maintainers can merge. A pull request is a proposal, not permission to change the project's direction or protocol rules.

## Security-critical changes

- Read the relevant specification, Architecture Decision Records, threat model, and release gates first.
- Do not select consensus, genesis, issuance, cryptographic primitives, or PRP economics by implication or convenience.
- Consensus changes require a normative specification, canonical test vectors, negative cases, and an explicit activation/migration plan before implementation.
- Do not invent cryptographic primitives. Use reviewed constructions and require independent specialist review.
- Keep consensus validity deterministic: no LLM decisions, network calls, mutable remote services, or local wall-clock dependencies.
- Use bounded integer arithmetic and reject malformed or non-canonical encodings before expensive operations.
- Separate consensus rules from mempool policy, wallet behaviour, and user-interface decisions.
- Preserve third-party copyright and license notices. Record exact upstream revisions, files, modifications, and license compatibility for imported code.

## Testing and pull-request quality

Every pull request should include:
- A clear summary and motivation.
- Exact files and behaviour changed.
- Security, privacy, compatibility, and migration impact.
- Tests added or updated, with exact commands and honest results.
- Known limitations and unresolved questions.

Do not report a test as passing unless it was actually run on the proposed commit. Do not merge while required checks are pending or failing.

See [repository governance](docs/development/repository-governance.md) and [UPSTREAM.md](UPSTREAM.md).
