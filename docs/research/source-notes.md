# Research source notes

This is a first-pass reading list, not an audit or an endorsement of any implementation. Source versions must be pinned again when an actual design decision is made.

## Bitcoin Core
- Developer guide: https://developer.bitcoin.org/devguide/block_chain.html
- Developer notes: https://github.com/bitcoin/bitcoin/blob/master/doc/developer-notes.md
- The developer guide explicitly warns that educational documentation is not a consensus specification. HOREN must use executable behaviour, normative rules, and test vectors rather than treating a guide as sufficient authority.

## Monero
- Technical specifications: https://docs.getmonero.org/technical-specs/
- Upgrade history: https://docs.getmonero.org/development/hardforks/
- Monero demonstrates that sender, recipient, amount, and network-layer privacy are distinct layers. Its documentation also describes limits of network privacy; HOREN must not claim that transaction cryptography hides IP metadata.

## Zcash Orchard / Halo 2
- Protocol specification: https://zips.z.cash/protocol/protocol.pdf
- NU6.2 security mitigation and corrected Orchard circuit: https://zips.z.cash/zip-0257
- The documented Orchard circuit correction and verifying-key change are a practical warning: even deployed, reviewed proof systems can require emergency protocol changes. HOREN must track exact circuit/library versions and upgrade boundaries.

## Elements
- Confidential Transactions: https://elementsproject.org/features/confidential-transactions
- Confidential amounts/assets do not, by themselves, establish sender and recipient unlinkability or permissionless consensus. Evaluate only the exact guarantees each mechanism provides.

## drand
- Project: https://github.com/drand/drand
- Treat a beacon as an external distributed system with threshold, operator, liveness, withholding, and timing assumptions—not as an unbiased magical random oracle.

## Required next research pass

For each candidate, inspect current source code, release tags, license, security advisories, audit scope, benchmarks, and integration APIs. Record exact immutable commits before copying or depending on code. A passing upstream test suite is not an audit of HOREN's composition.
