# HOREN Security Policy

Security is a core project requirement. The project is experimental; there is no production network or real-funds service.

## Reporting a vulnerability

Please do not publish exploitable details, private keys, recovery material, or sensitive user data in public issues or pull requests.

Use GitHub's **Security** tab to submit a private vulnerability report if private vulnerability reporting is enabled for this repository. If that option is unavailable, contact the repository owner privately through their verified GitHub profile and request a secure reporting channel. Do not send secrets in a public issue.

A useful report includes:
- A concise description and affected commit, file, or component.
- Preconditions and impact.
- Reproduction steps or a proof of concept that does not expose real secrets or endanger users.
- Any suggested mitigation.

## Handling

Reports will be triaged by project maintainers. Please allow time for investigation and coordinated disclosure. Do not assume a report is accepted, fixed, or eligible for a reward until a maintainer confirms it.

## Scope

Security-sensitive areas include consensus and state transitions, transaction validation, cryptographic proof verification, key management and recovery, privacy leakage, peer-to-peer networking, build/release infrastructure, and supply-chain dependencies.
