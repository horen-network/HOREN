# HOREN consensus test vectors

The repository contains an **experimental header v1 fixture** at
`consensus-header-v1.json`. It verifies the 170-byte encoding and the
unsigned big-endian inclusive target comparison across the Rust and Python
reference implementations. Its network ID and field values are test data,
not launch parameters or normative chain constants.

A small **experimental shielded coinbase encoding fixture** is provided at
`coinbase-v1.json`. A canonical parameterized genesis descriptor fixture is
provided at `genesis-descriptor-v1.json`. Both are byte-level codec fixtures
only; they do not define approved network parameters, a proof system, a
subsidy, or a valid block reward.

No complete HOREN consensus vectors are published yet. The block hash,
RandomX seed schedule, difficulty algorithm, chain work, fork choice,
transaction rules, cryptographic construction, issuance schedule and network
parameters are not frozen.

Each future normative vector must include vector ID, spec revision, network
and activation version, exact input bytes and pre-state, expected
accept/reject and stable error category, expected post-state/root, supply
delta, nullifier/commitment effects, and rule rationale. For each valid
vector include nearby invalid mutations: wrong network, non-canonical
encoding, amount boundary, overflow, duplicate spend, invalid proof, stale
authorization, replay, and activation-boundary mismatch. Never fabricate
hashes or call placeholders normative.
