# HOREN consensus test vectors

The repository contains one **experimental header v1 fixture** at
`consensus-header-v1.json`. It verifies the 170-byte encoding and the
unsigned big-endian inclusive target comparison across the Rust and Python
reference implementations. Its network ID and field values are test data,
not launch parameters or normative chain constants.

No complete HOREN consensus vectors are published yet. The block hash,
RandomX seed schedule, difficulty algorithm, chain work, fork choice,
transaction rules, cryptographic construction, issuance and network
parameters are not frozen.

Each future normative vector must include vector ID, spec revision, network
and activation version, exact input bytes and pre-state, expected
accept/reject and stable error category, expected post-state/root, supply
delta, nullifier/commitment effects, and rule rationale. For each valid
vector include nearby invalid mutations: wrong network, non-canonical
encoding, amount boundary, overflow, duplicate spend, invalid proof, stale
authorization, replay, and activation-boundary mismatch. Never fabricate
hashes or call placeholders normative.
