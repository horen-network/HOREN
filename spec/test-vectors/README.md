# HOREN consensus test vectors

No HOREN consensus vectors are published yet because consensus, transaction encoding, cryptographic construction, and network parameters are not frozen.

Each future vector must include vector ID, spec revision, network and activation version, exact input bytes and pre-state, expected accept/reject and stable error category, expected post-state/root, supply delta, nullifier/commitment effects, and rule rationale.

For each valid vector include nearby invalid mutations: wrong network, non-canonical encoding, amount boundary, overflow, duplicate spend, invalid proof, stale authorization, replay, and activation-boundary mismatch. Never fabricate hashes or call placeholders normative.
